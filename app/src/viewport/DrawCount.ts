import {
  type BufferGeometry,
  type Camera,
  DoubleSide,
  Frustum,
  Line,
  type Material,
  Matrix4,
  Mesh,
  type Object3D,
  Points,
  type Scene,
  type WebGLRenderer,
} from "three";

/**
 * What a part of the floor plan belongs to. Only `storey`, the cut of the scene itself, counts
 * as „Draw Calls je Geschoss“ (performance.md, section 7.3).
 */
export type DrawSource =
  | "storey"
  | "grid"
  | "underlay"
  | "overlays"
  | "proposed"
  | "marks"
  | "comparison"
  | "referenceLines"
  | "preview";

/** The parts of one source or role. */
export interface DrawTally {
  /** The things of three.js that are visible, wherever the view is. */
  readonly parts: number;
  /** The draw calls they take: one that is transparent and two-sided is drawn twice. */
  readonly calls: number;
  /** The geometries built since the last {@link DrawCount.reset}, those thrown away since too. */
  readonly built: number;
}

/** What {@link DrawCount.read} gives, as plain data. */
export interface DrawCounts {
  readonly sources: Readonly<Record<DrawSource, DrawTally>>;
  /** The parts of the source `storey` by their role in the plan (`PlanRole`). */
  readonly roles: Readonly<Partial<Record<string, DrawTally>>>;
  /** The draw calls of all sources for the view as it is: the renderer leaves out the rest. */
  readonly callsInView: number;
  /** The draw calls of the last frame as the renderer counted them; `null` without WebGL. */
  readonly rendererCalls: number | null;
}

declare global {
  interface Window {
    /** `viewportDrawCount` in the desktop app started with `FORMWERK_PROFILE=1`. */
    __FORMWERK_DRAW_COUNT__?: (element: Element) => DrawCount | undefined;
  }
}

/** A thing of three.js that is drawn; a group draws nothing itself. */
type Part = Mesh | Line | Points;

/**
 * Counts what a floor plan draws and which geometry it builds (#658), for tests and measuring. It
 * looks at the scene of three.js itself, so it needs no WebGL, and nothing that draws has to
 * report to it. A viewport has one only once somebody asks for it: until then it costs nothing.
 *
 * A geometry is built if it was not in the scene before: one whose numbers are written over in
 * place is not seen.
 */
export class DrawCount {
  readonly #scene: Scene;
  readonly #camera: Camera;
  readonly #renderer: WebGLRenderer | null;
  readonly #groups: Readonly<Record<DrawSource, Object3D>>;
  #seen = new WeakSet<BufferGeometry>();
  /** How many geometries were built, by source and, for the storey, by role. */
  readonly #built = new Map<string, number>();

  /** Counts in `scene`, whose `groups` hold the parts of each source. */
  constructor(
    scene: Scene,
    camera: Camera,
    renderer: WebGLRenderer | null,
    groups: Readonly<Record<DrawSource, Object3D>>,
  ) {
    this.#scene = scene;
    this.#camera = camera;
    this.#renderer = renderer;
    this.#groups = groups;
  }

  /** Counts as built from now on only what is new; before the first call, that is everything. */
  reset(): void {
    this.look();
    this.#built.clear();
  }

  /** Notes the geometries that are new; the viewport calls it after everything it draws. */
  look(): void {
    for (const source of this.#sources()) {
      this.#groups[source].traverse((object) => {
        if (isPart(object) && !this.#seen.has(object.geometry)) {
          this.#seen.add(object.geometry);
          for (const name of namesOf(source, object)) {
            this.#built.set(name, (this.#built.get(name) ?? 0) + 1);
          }
        }
      });
    }
  }

  read(): DrawCounts {
    this.look();
    const tallies = new Map<string, { parts: number; calls: number }>();
    const frustum = new Frustum().setFromProjectionMatrix(
      new Matrix4().multiplyMatrices(this.#camera.projectionMatrix, this.#camera.matrixWorldInverse),
    );
    let callsInView = 0;
    this.#scene.updateMatrixWorld();
    for (const source of this.#sources()) {
      this.#groups[source].traverseVisible((object) => {
        if (!isPart(object)) {
          return;
        }
        const calls = callsOf(object);
        for (const name of namesOf(source, object)) {
          const { parts, calls: before } = tallies.get(name) ?? { parts: 0, calls: 0 };
          tallies.set(name, { parts: parts + 1, calls: before + calls });
        }
        if (!object.frustumCulled || frustum.intersectsObject(object)) {
          callsInView += calls;
        }
      });
    }
    const tallyOf = (name: string): DrawTally => ({
      ...(tallies.get(name) ?? { parts: 0, calls: 0 }),
      built: this.#built.get(name) ?? 0,
    });
    const roles = new Set(
      [...tallies.keys(), ...this.#built.keys()].flatMap((name) =>
        name.startsWith(ROLE) ? [name.slice(ROLE.length)] : [],
      ),
    );
    return {
      sources: Object.fromEntries(
        this.#sources().map((source) => [source, tallyOf(source)]),
      ) as Record<DrawSource, DrawTally>,
      roles: Object.fromEntries([...roles].map((role) => [role, tallyOf(ROLE + role)])),
      callsInView,
      rendererCalls: this.#renderer?.info.render.calls ?? null,
    };
  }

  #sources(): DrawSource[] {
    return Object.keys(this.#groups) as DrawSource[];
  }
}

/** Before a role among the names counted under, beside the sources. */
const ROLE = "role ";

/** What `part` of `source` is counted under. */
function namesOf(source: DrawSource, part: Part): string[] {
  const role: unknown = part.userData.role;
  return source === "storey" && typeof role === "string" ? [source, ROLE + role] : [source];
}

function isPart(object: Object3D): object is Part {
  return object instanceof Mesh || object instanceof Line || object instanceof Points;
}

/** How often three.js draws `part` in a frame, see `renderObject` of its `WebGLRenderer`. */
function callsOf({ material }: Part): number {
  return [material]
    .flat()
    .filter(({ visible }: Material) => visible)
    .reduce(
      (calls, { transparent, side, forceSinglePass }: Material) =>
        calls + (transparent && side === DoubleSide && !forceSinglePass ? 2 : 1),
      0,
    );
}
