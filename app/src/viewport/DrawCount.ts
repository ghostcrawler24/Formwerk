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
} from "three";

import type { RangeWrites } from "./plan2d";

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
  /** The ranges of buffers written over in place since the last {@link DrawCount.reset}. */
  readonly written: number;
  /** Those of which only the look was written, e.g. the colour, not where the lines lie. */
  readonly painted: number;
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
 * looks at the scene of three.js itself, so it needs no WebGL. A viewport has one only once
 * somebody asks for it: until then it costs nothing.
 *
 * A geometry is built if it was not in the scene before. One whose numbers are written over in
 * place looks the same: a mesh drawn from such a buffer counts its {@link RangeWrites} itself, in
 * `userData.writes`.
 */
export class DrawCount {
  readonly #scene: Scene;
  readonly #camera: Camera;
  readonly #rendererCalls: () => number | null;
  readonly #groups: Readonly<Record<DrawSource, readonly Object3D[]>>;
  #seen = new WeakSet<BufferGeometry>();
  /** How many geometries were built, by source and, for the storey, by role. */
  readonly #built = new Map<string, number>();
  /** What was written before the last {@link reset}. */
  #writtenBefore = new WeakMap<Object3D, RangeWrites>();

  /**
   * Counts in `scene`, whose `groups` hold the parts of each source; `rendererCalls` gives
   * {@link DrawCounts.rendererCalls}.
   */
  constructor(
    scene: Scene,
    camera: Camera,
    rendererCalls: () => number | null,
    groups: Readonly<Record<DrawSource, readonly Object3D[]>>,
  ) {
    this.#scene = scene;
    this.#camera = camera;
    this.#rendererCalls = rendererCalls;
    this.#groups = groups;
  }

  /** Counts as built from now on only what is new; before the first call, that is everything. */
  reset(): void {
    this.look();
    this.#built.clear();
    this.#writtenBefore = new WeakMap();
    for (const source of this.#sources()) {
      this.#traverse(source, (part) => {
        this.#writtenBefore.set(part, { ...writesOf(part) });
      });
    }
  }

  /** Notes the geometries that are new; the viewport calls it after everything it draws. */
  look(): void {
    for (const source of this.#sources()) {
      this.#traverse(source, (part) => {
        const { geometry } = part;
        // One without positions, of a mesh without anything to draw yet, is none.
        if (geometry.hasAttribute("position") && !this.#seen.has(geometry)) {
          this.#seen.add(geometry);
          for (const name of namesOf(source, part)) {
            this.#built.set(name, (this.#built.get(name) ?? 0) + 1);
          }
        }
      });
    }
  }

  read(): DrawCounts {
    this.look();
    const tallies = new Map<string, { parts: number; calls: number }>();
    const writes = new Map<string, RangeWrites>();
    const frustum = new Frustum().setFromProjectionMatrix(
      new Matrix4().multiplyMatrices(this.#camera.projectionMatrix, this.#camera.matrixWorldInverse),
    );
    let callsInView = 0;
    this.#scene.updateMatrixWorld();
    for (const source of this.#sources()) {
      this.#traverse(source, (part) => {
        const { written, painted } = writesOf(part);
        const before = this.#writtenBefore.get(part) ?? NO_WRITES;
        for (const name of namesOf(source, part)) {
          const sum = writes.get(name) ?? NO_WRITES;
          writes.set(name, {
            written: sum.written + written - before.written,
            painted: sum.painted + painted - before.painted,
          });
        }
      });
      const count = (object: Object3D) => {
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
      };
      this.#groups[source].forEach((group) => group.traverseVisible(count));
    }
    const tallyOf = (name: string): DrawTally => ({
      ...(tallies.get(name) ?? { parts: 0, calls: 0 }),
      built: this.#built.get(name) ?? 0,
      ...(writes.get(name) ?? NO_WRITES),
    });
    const roles = new Set(
      [...tallies.keys(), ...this.#built.keys(), ...writes.keys()].flatMap((name) =>
        name.startsWith(ROLE) ? [name.slice(ROLE.length)] : [],
      ),
    );
    return {
      sources: Object.fromEntries(
        this.#sources().map((source) => [source, tallyOf(source)]),
      ) as Record<DrawSource, DrawTally>,
      roles: Object.fromEntries([...roles].map((role) => [role, tallyOf(ROLE + role)])),
      callsInView,
      rendererCalls: this.#rendererCalls(),
    };
  }

  /** Calls `look` for all parts of `source`, those not drawn too. */
  #traverse(source: DrawSource, look: (part: Part) => void): void {
    for (const group of this.#groups[source]) {
      group.traverse((object) => {
        if (isPart(object)) {
          look(object);
        }
      });
    }
  }

  #sources(): DrawSource[] {
    return Object.keys(this.#groups) as DrawSource[];
  }
}

/** Before a role among the names counted under, beside the sources. */
const ROLE = "role ";

const NO_WRITES: RangeWrites = { written: 0, painted: 0 };

/** The ranges written over in the buffer of `part` so far. */
function writesOf(part: Part): RangeWrites {
  return (part.userData.writes as RangeWrites | undefined) ?? NO_WRITES;
}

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
