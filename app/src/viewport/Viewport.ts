/**
 * The viewport: shows display meshes and reports clicks and the pointer. It is the only
 * module of the UI that uses three.js; the rest of the UI hands it plain data and gets
 * IDs and project coordinates back, so the engine that draws can be exchanged (see
 * "Viewport als abgeschlossene Komponente" in
 * Documentation/software-architektur/rendering-export.md). It does not know
 * `BackendClient`.
 *
 * In M1 it is a floor plan: an orthographic view from above onto the meshes, looking
 * down along Z. The middle mouse button moves the view, and so does the primary button while
 * Space is held; the wheel zooms about the pointer, also with Ctrl, as the browser reports a
 * pinch on the trackpad.
 * It draws components highlighted when told their IDs, e.g. those of the selection, whose
 * logic it does not know; of a highlighted wall it also shows the reference line (the axis)
 * with its end points as handles. A drag with the primary button it reports as a rectangle and,
 * once released, with the components the rectangle touches. Over the scene it shows the
 * preview of a tool: lines, rectangles, closed outlines and the outlines of components at an
 * offset.
 */

import {
  Box3,
  BufferGeometry,
  Color,
  DoubleSide,
  EdgesGeometry,
  Float32BufferAttribute,
  Group,
  Line,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  Object3D,
  OrthographicCamera,
  Points,
  PointsMaterial,
  Raycaster,
  Scene,
  Triangle,
  Uint32BufferAttribute,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";

import {
  WALL_ENDS,
  axisLength,
  axisPoint,
  facesAcrossAxis,
  leftOfAxis,
  type PlanWall,
  type WallEnd,
} from "../plan/WallPlan";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";

/** A point in project coordinates, in metres. In the floor plan x points right, y up. */
export interface ProjectPoint {
  readonly x: number;
  readonly y: number;
}

/**
 * The display mesh of one component, as the backend sends it: number sequences in project
 * coordinates (metres, Z up) with the ID of the component. A `SceneMesh` of
 * `BackendClient` is one.
 */
export interface ViewportMesh {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** Vertex positions as consecutive x, y, z. */
  readonly positions: readonly number[];
  /** Unit normal per vertex as consecutive x, y, z. */
  readonly normals: readonly number[];
  /** Every three indices into the vertices form one triangle. */
  readonly indices: readonly number[];
}

/**
 * A wall in plan, for its hotspots: the axis, which is its reference line, the thickness and
 * on which side of the body the axis lies, looking from its start to its end point (see
 * `PlanWall`). A `SceneWall` of `BackendClient` is one.
 */
export interface ViewportWall extends PlanWall {
  /** ID of the wall (a Project Entity ID). */
  readonly entityId: string;
}

/**
 * What the viewport shows: display meshes, e.g. those of one Storey, and the walls among
 * them in plan, whose hotspots a click reports, as far as they have a mesh; without `walls`,
 * a click reports bodies only.
 */
export interface ViewportScene {
  readonly meshes: readonly ViewportMesh[];
  readonly walls?: readonly ViewportWall[];
}

/**
 * A place of a component that a click can hit, by `kind`: its body (`"body"`, the display
 * mesh, its long edges included, beside every mesh also within {@link EDGE_PIXELS} outside
 * a long edge of a wall that is not its reference line); an end point of the axis of a wall (`"endpoint"`, `end`
 * `"start"` or `"end"`); the reference line of a wall between its ends (`"referenceLine"`,
 * with `point`, the click projected onto the line).
 */
export type ViewportHotspot =
  | { readonly kind: "body"; readonly entityId: string }
  | { readonly kind: "endpoint"; readonly entityId: string; readonly end: WallEnd }
  | { readonly kind: "referenceLine"; readonly entityId: string; readonly point: ProjectPoint };

/** A line of the preview, e.g. the axis of the wall the wall tool would create. */
export interface PreviewLine {
  readonly kind: "line";
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
}

/** A rectangle of the preview from two opposite corners, e.g. the one a drag spans. */
export interface PreviewRectangle {
  readonly kind: "rectangle";
  readonly corners: readonly [ProjectPoint, ProjectPoint];
}

/**
 * A closed outline of the preview through `points`, back to the first, e.g. the plan of a
 * wall with a new end („Ecke verschieben“).
 */
export interface PreviewPolygon {
  readonly kind: "polygon";
  readonly points: readonly ProjectPoint[];
}

/**
 * The outlines of shown components, moved by `offset` in the plan, e.g. where the
 * components being moved would go. An ID the scene does not show has no outline.
 */
export interface PreviewOutlines {
  readonly kind: "outlines";
  /** The IDs of the components whose outlines it shows. */
  readonly entityIds: readonly string[];
  /** How far the outlines lie from their components, in metres along x and y. */
  readonly offset: ProjectPoint;
}

/**
 * One shape of the preview, which shows over the scene what a tool is doing; `kind` says
 * which shape it is.
 */
export type PreviewShape = PreviewLine | PreviewRectangle | PreviewPolygon | PreviewOutlines;

/** The pointer over the viewport in project coordinates: moved, or clicked. */
export interface ViewportPointer {
  /** `"click"`: a click with the primary button. */
  readonly kind: "move" | "click";
  readonly point: ProjectPoint;
  /** Whether Shift was held. */
  readonly shift: boolean;
  /**
   * The scale of the view at that moment, in px per metre, e.g. for a tool that snaps to
   * points within a radius on the screen.
   */
  readonly pixelsPerMetre: number;
}

/**
 * A drag with the primary button: the pointer moved more than 4 px while the button was
 * down, which is no click. Its rectangle in the plan spans from where the button went down
 * to the pointer.
 */
export interface ViewportDrag {
  /**
   * `"move"` while the button is down; `"end"` once it is released; `"cancel"` when the
   * browser takes the pointer away before.
   */
  readonly kind: "move" | "end" | "cancel";
  /** The two corners in project coordinates: where the button went down, and the pointer. */
  readonly corners: readonly [ProjectPoint, ProjectPoint];
  /** Whether Shift was held. */
  readonly shift: boolean;
  /**
   * With `"end"`, the IDs of the components whose display mesh the rectangle touches in the
   * plan, in the order of the scene; otherwise none.
   */
  readonly entityIds: readonly string[];
}

export interface ViewportOptions {
  /**
   * `"webgl"` draws with three.js on WebGL 2. `"none"` switches the renderer off: the
   * viewport builds its scene, picks and converts coordinates just the same, but draws
   * nothing, e.g. in jsdom, which has no WebGL. Without it, the viewport draws where the
   * browser has WebGL 2.
   */
  readonly renderer?: "webgl" | "none";
  /**
   * A click with the primary button: the ID of the component whose body it hits (the first
   * body among the hotspots), `null` beside every component, the click as `onPointer` got it
   * just before, and the hotspots under the pointer. These are, in this order, the end points
   * of the axes of walls within {@link HOTSPOT_PIXELS} on the screen, the nearest first, the
   * reference lines between their ends within {@link REFERENCE_LINE_PIXELS}, the nearest
   * first, and then the bodies under the pointer, the topmost first, or, beside every display
   * mesh, those of the walls with a long edge within {@link EDGE_PIXELS}, the nearest first;
   * none beside all of them.
   */
  readonly onPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /**
   * A right click: built like `onPick`, with the component and the hotspots under the
   * pointer, but no `onPick` and no `onPointer`, e.g. for a context menu. The browser's
   * own menu does not open.
   */
  readonly onContextPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /**
   * The pointer moved or clicked; not while the middle button moves the view. During a
   * drag it moves, but there is no click.
   */
  readonly onPointer?: (pointer: ViewportPointer) => void;
  /** A drag with the primary button, each move after `onPointer`. */
  readonly onDrag?: (drag: ViewportDrag) => void;
  /**
   * The scale of the view, in px per metre: once when the viewport is created and after
   * every change, e.g. by zooming; moving the view keeps it.
   */
  readonly onScale?: (pixelsPerMetre: number) => void;
}

/**
 * The reference line of a highlighted wall, which the viewport shows over it: its axis, the
 * two end points drawn as handles that a click can grab.
 */
export interface ViewportReferenceLine {
  /** ID of the wall. */
  readonly entityId: string;
  /** Start and end point of the axis, in project coordinates (metres). */
  readonly ends: readonly [ProjectPoint, ProjectPoint];
}

/** What a viewport shows, as plain data, e.g. for tests, which run without WebGL. */
export interface ViewportContent {
  /** The IDs of the shown components, one object per ID, in the order of the scene. */
  readonly objectIds: readonly string[];
  /** The IDs of the pale underlay (see {@link Viewport.setUnderlay}), in its order. */
  readonly underlayIds: readonly string[];
  /**
   * The shapes of the preview as last set, in their order; none without a preview. Outlines
   * name only the IDs of shown components, in the order of the scene.
   */
  readonly preview: readonly PreviewShape[];
  /** The IDs of the shown components that are drawn highlighted, in the order of the scene. */
  readonly highlightedIds: readonly string[];
  /**
   * The reference lines with their handles, one per highlighted wall of the scene that has
   * a display mesh, in the order of its walls.
   */
  readonly referenceLines: readonly ViewportReferenceLine[];
  /**
   * The spacing of the grid behind the scene, in metres: the smallest power of ten that is
   * at least {@link GRID_PIXELS} on the screen.
   */
  readonly gridSpacing: number;
}

/** Size of the handles at the end points of a reference line, in px on the screen. */
const HANDLE_PIXELS = 7;
/** A press of the primary button that moves farther than this, in px, is a drag. */
const DRAG_PIXELS = 4;
/** A click as close as this to an end point of an axis, in px on the screen, hits it. */
export const HOTSPOT_PIXELS = 6;
/**
 * A click as close as this to the reference line of a wall, in px on the screen, between its
 * ends, hits the line: a narrow strip around the line shown, so that beside it is the body.
 */
export const REFERENCE_LINE_PIXELS = 3;
/**
 * A click beside every display mesh as close as this to a long edge of a wall, in px on the
 * screen, hits its body: the edge drawn belongs to it. The long edge that is the reference
 * line has the strip of {@link REFERENCE_LINE_PIXELS} instead.
 */
export const EDGE_PIXELS = 3;
/** The lines of the grid lie at least this far apart, in px on the screen. */
export const GRID_PIXELS = 8;
/** The scale before anyone zooms: 50 px per metre, so 800 px show 16 m. */
const DEFAULT_PIXELS_PER_METRE = 50;
/** Zoom limits: 0.5 px per metre (800 px show 1.6 km) up to 20 px per millimetre. */
const MIN_PIXELS_PER_METRE = 0.5;
const MAX_PIXELS_PER_METRE = 20_000;
/** Zoom per pixel the wheel turns: one notch of 100 px zooms by about 16 %. */
const ZOOM_PER_WHEEL_PIXEL = 0.0015;
/** Pixels per line, for a wheel that counts in lines. */
const WHEEL_LINE_PIXELS = 16;
/** The share of width or height the scene fills after {@link Viewport.showAll}. */
const SHOW_ALL_FILL = 0.8;
/** How opaque the underlay is: pale beside the scene. */
const UNDERLAY_OPACITY = 0.3;
/** The camera looks down from this height; it sees from 5 km below to 5 km above zero. */
const CAMERA_HEIGHT = 5_000;

/** The viewports that have not been disposed, by the element they fill. */
const live = new Map<Element, Viewport>();

/**
 * What the viewport in `element` (or `element` itself) shows; `undefined` if there is no
 * viewport in it. For tests, which see neither WebGL nor the picture.
 */
export function viewportContent(element: Element): ViewportContent | undefined {
  for (const [host, viewport] of live) {
    if (element.contains(host)) {
      return viewport.content();
    }
  }
  return undefined;
}

/**
 * A viewport filling the element `host`: it puts a `<canvas>` into it and listens to the
 * pointer there. Before anyone moves the view, the project origin lies in the middle at
 * 50 px per metre. Throw it away with {@link dispose}.
 */
export class Viewport {
  readonly #host: HTMLElement;
  readonly #options: ViewportOptions;
  readonly #canvas: HTMLCanvasElement;
  readonly #renderer: WebGLRenderer | null;
  readonly #scene = new Scene();
  readonly #camera = new OrthographicCamera();
  readonly #raycaster = new Raycaster();
  /** One group per component, named by its ID. */
  readonly #objects = new Group();
  /** The filled meshes of all components, which a click can hit. */
  #fills: Mesh[] = [];
  /** The walls of the scene in plan, whose end points a click can hit. */
  #walls: readonly ViewportWall[] = [];
  readonly #fillMaterial: MeshBasicMaterial;
  readonly #outlineMaterial: LineBasicMaterial;
  readonly #highlightFillMaterial: MeshBasicMaterial;
  readonly #highlightOutlineMaterial: LineBasicMaterial;
  /** The IDs to draw highlighted, also in a later scene. */
  #highlighted: ReadonlySet<string> = new Set();
  /** One line per shape of the preview, for outlines a group of them. */
  readonly #previewShapes = new Group();
  readonly #previewMaterial: LineBasicMaterial;
  #preview: readonly PreviewShape[] = [];
  /** The reference lines of the highlighted walls and their handles. */
  readonly #referenceShapes = new Group();
  readonly #handleMaterial: PointsMaterial;
  /** The pale underlay, one group per component; nothing in it can be hit. */
  readonly #underlay = new Group();
  readonly #underlayFillMaterial: MeshBasicMaterial;
  readonly #underlayOutlineMaterial: LineBasicMaterial;
  /** The grid behind the scene, redrawn whenever the view changes. */
  readonly #grid: LineSegments<BufferGeometry, LineBasicMaterial>;
  /** The scale last reported to {@link ViewportOptions.onScale}. */
  #reportedScale: number | null = null;

  /** What the view shows: the project point in its middle and the scale. */
  #centre: ProjectPoint = { x: 0, y: 0 };
  #pixelsPerMetre = DEFAULT_PIXELS_PER_METRE;
  #width = 0;
  #height = 0;
  /** {@link showAll} waits for the element to get a size. */
  #showAllPending = false;
  /** Whether Space is held: then the primary button moves the view. */
  #spaceHeld = false;
  /** While a button moves the view: its pointer and where it was last. */
  #pan: { pointerId: number; x: number; y: number } | null = null;
  /**
   * While the primary button is down: its pointer, where it went down (in px and in project
   * coordinates), where the pointer was last, and whether it has become a drag.
   */
  #press: {
    pointerId: number;
    x: number;
    y: number;
    start: ProjectPoint;
    end: ProjectPoint;
    dragging: boolean;
  } | null = null;
  /** After a drag, the click the browser sends on release is none. */
  #swallowClick = false;

  readonly #listening = new AbortController();
  readonly #resizeObserver: ResizeObserver | null;
  #frame = 0;

  constructor(host: HTMLElement, options: ViewportOptions = {}) {
    this.#host = host;
    this.#options = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.className = "viewport-canvas";
    host.append(this.#canvas);
    this.#renderer = createRenderer(this.#canvas, options.renderer);

    // Colours of the template, from the CSS variables of the page.
    const colour = (variable: string, fallback: string) => {
      const value = getComputedStyle(host).getPropertyValue(variable).trim();
      return new Color(value === "" ? fallback : value);
    };
    this.#renderer?.setClearColor(colour("--panel", "#ffffff"));
    this.#fillMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      side: DoubleSide,
    });
    // Lines lie in the planes of the faces; without the depth test they stay visible.
    this.#outlineMaterial = new LineBasicMaterial({
      color: colour("--text", "#1d1d1f"),
      depthTest: false,
    });
    this.#highlightFillMaterial = new MeshBasicMaterial({
      color: colour("--accent-dim", "#8ab8f0"),
      side: DoubleSide,
    });
    this.#highlightOutlineMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      depthTest: false,
    });
    this.#previewMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      depthTest: false,
    });
    // Squares of the same size at every zoom.
    this.#handleMaterial = new PointsMaterial({
      color: colour("--accent", "#0a84ff"),
      size: HANDLE_PIXELS,
      sizeAttenuation: false,
      depthTest: false,
    });
    // Pale and under everything else: transparent, without writing depth.
    this.#underlayFillMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      side: DoubleSide,
      transparent: true,
      opacity: UNDERLAY_OPACITY,
      depthWrite: false,
    });
    this.#underlayOutlineMaterial = new LineBasicMaterial({
      color: colour("--dim", "#86868b"),
      transparent: true,
      opacity: UNDERLAY_OPACITY,
      depthWrite: false,
    });
    this.#underlay.renderOrder = -1;
    // Behind the scene: drawn first, without the depth test and without writing depth, so
    // the components cover it and nothing below z = 0 (underlay, walls) is hidden by it.
    this.#grid = new LineSegments(
      new BufferGeometry(),
      new LineBasicMaterial({ color: colour("--line", "#e3e3e9"), depthTest: false, depthWrite: false }),
    );
    this.#grid.renderOrder = -1;
    this.#grid.frustumCulled = false;
    this.#scene.add(
      this.#grid,
      this.#underlay,
      this.#objects,
      this.#referenceShapes,
      this.#previewShapes,
    );

    this.#listen();
    this.#resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#resize());
    this.#resizeObserver?.observe(host);
    this.#resize();
    this.#reportScale();
    live.set(host, this);
  }

  /**
   * Shows `scene` instead of the previous one: one object per component ID. What the view
   * shows and which IDs are highlighted stay as they are.
   */
  setScene(scene: ViewportScene): void {
    this.#clearObjects();
    this.#walls = structuredClone(scene.walls ?? []);
    const byId = new Map<string, Group>();
    for (const mesh of scene.meshes) {
      const geometry = new BufferGeometry();
      geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
      geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
      geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
      const fill = new Mesh(geometry, this.#fillMaterial);
      const outline = new LineSegments(new EdgesGeometry(geometry), this.#outlineMaterial);
      outline.renderOrder = 1;

      let object = byId.get(mesh.entityId);
      if (object === undefined) {
        object = new Group();
        object.name = mesh.entityId;
        byId.set(mesh.entityId, object);
        this.#objects.add(object);
      }
      object.add(fill, outline);
      this.#fills.push(fill);
    }
    this.#applyHighlight();
    this.#drawReferenceLines();
    // Outlines in the preview follow the new scene.
    this.#drawPreview();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Draws the components with the IDs `ids` highlighted, the others as usual; it holds
   * for later scenes too. An ID the scene does not show highlights nothing.
   */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = new Set(ids);
    this.#applyHighlight();
    this.#drawReferenceLines();
    this.#requestRender();
  }

  /**
   * Shows `shapes` as the preview, over the scene, instead of the previous one; `[]`: none.
   * Outlines follow later scenes.
   */
  setPreview(shapes: readonly PreviewShape[]): void {
    this.#preview = structuredClone(shapes);
    this.#drawPreview();
    this.#requestRender();
  }

  /**
   * Shows `meshes` pale under the scene, e.g. those of the Storey below, instead of the
   * previous ones; `[]`: none. A click, a drag or a hotspot never finds them, and a new scene
   * keeps them.
   */
  setUnderlay(meshes: readonly ViewportMesh[]): void {
    clearGroups(this.#underlay);
    for (const [entityId, geometries] of geometriesById(meshes)) {
      const object = new Group();
      object.name = entityId;
      for (const geometry of geometries) {
        const fill = new Mesh(geometry, this.#underlayFillMaterial);
        const outline = new LineSegments(
          new EdgesGeometry(geometry),
          this.#underlayOutlineMaterial,
        );
        fill.renderOrder = outline.renderOrder = -1;
        object.add(fill, outline);
      }
      this.#underlay.add(object);
    }
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Moves and zooms the view so that it shows the whole scene, in the middle. An empty
   * scene leaves the view as it is; before the element has a size, it waits for one.
   */
  showAll(): void {
    const box = new Box3().setFromObject(this.#objects);
    this.#showAllPending = false;
    if (box.isEmpty()) {
      return;
    }
    if (this.#width === 0 || this.#height === 0) {
      this.#showAllPending = true;
      return;
    }
    const size = box.getSize(new Vector3());
    const centre = box.getCenter(new Vector3());
    this.#centre = { x: centre.x, y: centre.y };
    this.#pixelsPerMetre = clampScale(
      SHOW_ALL_FILL * Math.min(this.#width / size.x, this.#height / size.y),
    );
    this.#updateCamera();
  }

  /** What the viewport shows, as plain data. */
  content(): ViewportContent {
    return {
      objectIds: this.#objects.children.map((object) => object.name),
      underlayIds: this.#underlay.children.map((object) => object.name),
      preview: this.#preview.map((shape) =>
        shape.kind === "outlines"
          ? { ...shape, entityIds: this.#shownOf(shape.entityIds).map((object) => object.name) }
          : shape,
      ),
      highlightedIds: this.#objects.children
        .map((object) => object.name)
        .filter((id) => this.#highlighted.has(id)),
      referenceLines: this.#referenceLines(),
      gridSpacing: gridSpacing(this.#pixelsPerMetre),
    };
  }

  /** Stops listening, frees the resources of three.js and removes the canvas. */
  dispose(): void {
    live.delete(this.#host);
    this.#listening.abort();
    this.#resizeObserver?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#clearObjects();
    this.#fillMaterial.dispose();
    this.#outlineMaterial.dispose();
    this.#highlightFillMaterial.dispose();
    this.#highlightOutlineMaterial.dispose();
    this.#clearPreview();
    this.#previewMaterial.dispose();
    this.#clearReferenceLines();
    this.#handleMaterial.dispose();
    clearGroups(this.#underlay);
    this.#underlayFillMaterial.dispose();
    this.#underlayOutlineMaterial.dispose();
    this.#grid.geometry.dispose();
    this.#grid.material.dispose();
    this.#renderer?.dispose();
    this.#canvas.remove();
  }

  #listen(): void {
    const host = this.#host;
    const options = { signal: this.#listening.signal };
    host.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button === 0 && this.#spaceHeld) {
          // Moves the view; the click the browser sends on release is none.
          this.#swallowClick = true;
          this.#startPan(event);
          return;
        }
        if (event.button === 0) {
          this.#swallowClick = false;
          const start = this.#toProject(event);
          this.#press =
            start === null
              ? null
              : {
                  pointerId: event.pointerId,
                  x: event.clientX,
                  y: event.clientY,
                  start,
                  end: start,
                  dragging: false,
                };
        }
        if (event.button === 1) {
          event.preventDefault();
          this.#startPan(event);
        }
      },
      options,
    );
    // Without this, a middle click starts the browser's autoscroll on Windows.
    host.addEventListener(
      "mousedown",
      (event) => {
        if (event.button === 1) {
          event.preventDefault();
        }
      },
      options,
    );
    host.addEventListener(
      "pointermove",
      (event) => {
        const pan = this.#pan;
        if (pan !== null && pan.pointerId === event.pointerId) {
          // The plan moves with the pointer.
          this.#centre = {
            x: this.#centre.x - (event.clientX - pan.x) / this.#pixelsPerMetre,
            y: this.#centre.y + (event.clientY - pan.y) / this.#pixelsPerMetre,
          };
          this.#pan = { ...pan, x: event.clientX, y: event.clientY };
          this.#updateCamera();
          return;
        }
        const point = this.#toProject(event);
        if (point !== null) {
          this.#options.onPointer?.({
            kind: "move",
            point,
            shift: event.shiftKey,
            pixelsPerMetre: this.#pixelsPerMetre,
          });
          this.#followPress(event, point);
        }
      },
      options,
    );
    const endPan = (event: PointerEvent) => {
      if (this.#pan?.pointerId === event.pointerId) {
        this.#pan = null;
        this.#showCursor();
      }
    };
    host.addEventListener(
      "pointerup",
      (event) => {
        endPan(event);
        this.#endPress(event, "end");
      },
      options,
    );
    host.addEventListener(
      "pointercancel",
      (event) => {
        endPan(event);
        this.#endPress(event, "cancel");
      },
      options,
    );
    host.addEventListener(
      "click",
      (event) => {
        if (this.#swallowClick) {
          this.#swallowClick = false;
          return;
        }
        const point = event.button === 0 ? this.#toProject(event) : null;
        if (point !== null) {
          const pointer: ViewportPointer = {
            kind: "click",
            point,
            shift: event.shiftKey,
            pixelsPerMetre: this.#pixelsPerMetre,
          };
          this.#options.onPointer?.(pointer);
          const hit = this.#hitAt(event, point);
          this.#options.onPick?.(hit.entityId, pointer, hit.hotspots);
        }
      },
      options,
    );
    // Space, not typed into an input field or a dialog, makes the primary button move the view.
    const followSpace = (event: KeyboardEvent) => {
      if (event.key !== " " || leavesKeysAlone(event.target)) {
        return;
      }
      this.#spaceHeld = event.type === "keydown";
      this.#showCursor();
    };
    window.addEventListener("keydown", followSpace, options);
    window.addEventListener("keyup", followSpace, options);
    window.addEventListener(
      "blur",
      () => {
        this.#spaceHeld = false;
        this.#showCursor();
      },
      options,
    );
    host.addEventListener(
      "contextmenu",
      (event) => {
        event.preventDefault();
        const point = this.#toProject(event);
        if (point !== null) {
          const hit = this.#hitAt(event, point);
          this.#options.onContextPick?.(
            hit.entityId,
            { kind: "click", point, shift: event.shiftKey, pixelsPerMetre: this.#pixelsPerMetre },
            hit.hotspots,
          );
        }
      },
      options,
    );
    host.addEventListener(
      "wheel",
      (event) => {
        event.preventDefault();
        const pixels =
          event.deltaMode === WheelEvent.DOM_DELTA_LINE
            ? event.deltaY * WHEEL_LINE_PIXELS
            : event.deltaMode === WheelEvent.DOM_DELTA_PAGE
              ? event.deltaY * this.#height
              : event.deltaY;
        this.#zoomAt(event, Math.exp(-pixels * ZOOM_PER_WHEEL_PIXEL));
      },
      { ...options, passive: false },
    );
  }

  /** Starts moving the view with the pointer of `event`. */
  #startPan(event: PointerEvent): void {
    this.#showAllPending = false;
    this.#pan = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
    // Keeps the pointer while the view moves, also beyond the element.
    this.#host.setPointerCapture?.(event.pointerId);
    this.#showCursor();
  }

  /** The pointer: a closed hand while the view moves, an open one while Space is held. */
  #showCursor(): void {
    this.#canvas.style.cursor = this.#pan !== null ? "grabbing" : this.#spaceHeld ? "grab" : "";
  }

  /**
   * Follows the press of the primary button to the pointer of `event` at `point`: once it
   * has moved more than {@link DRAG_PIXELS}, it is a drag, reported with every move.
   */
  #followPress(event: PointerEvent, point: ProjectPoint): void {
    const press = this.#press;
    if (press === null || press.pointerId !== event.pointerId) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      // Released where the viewport did not see it.
      this.#endPress(event, "end");
      return;
    }
    press.end = point;
    if (!press.dragging) {
      if (Math.hypot(event.clientX - press.x, event.clientY - press.y) <= DRAG_PIXELS) {
        return;
      }
      press.dragging = true;
      // Keeps the pointer while the rectangle grows, also beyond the element.
      this.#host.setPointerCapture?.(event.pointerId);
    }
    this.#options.onDrag?.({
      kind: "move",
      corners: [press.start, point],
      shift: event.shiftKey,
      entityIds: [],
    });
  }

  /**
   * Ends the press of the primary button by the pointer of `event`. A drag reports how it
   * ended, once released with the components its rectangle touches; the click the browser
   * sends after the release is none.
   */
  #endPress(event: PointerEvent, kind: "end" | "cancel"): void {
    const press = this.#press;
    if (press === null || press.pointerId !== event.pointerId) {
      return;
    }
    this.#press = null;
    if (!press.dragging) {
      return;
    }
    this.#swallowClick = kind === "end";
    const corners = [press.start, this.#toProject(event) ?? press.end] as const;
    this.#options.onDrag?.({
      kind,
      corners,
      shift: event.shiftKey,
      entityIds: kind === "end" ? this.#touched(corners) : [],
    });
  }

  /** Zooms by `factor` (above 1: closer) so that the point under the pointer stays. */
  #zoomAt(event: MouseEvent, factor: number): void {
    const point = this.#toProject(event);
    if (point === null) {
      return;
    }
    this.#showAllPending = false;
    this.#pixelsPerMetre = clampScale(this.#pixelsPerMetre * factor);
    const { x, y } = this.#offset(event);
    this.#centre = {
      x: point.x - (x - this.#width / 2) / this.#pixelsPerMetre,
      y: point.y + (y - this.#height / 2) / this.#pixelsPerMetre,
    };
    this.#updateCamera();
  }

  /** Where the pointer of `event` is in the element, in px from its top left corner. */
  #offset(event: MouseEvent): { x: number; y: number } {
    const box = this.#host.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  /** The pointer of `event` as normalised device coordinates of the camera. */
  #deviceCoordinates(event: MouseEvent): Vector2 | null {
    if (this.#width === 0 || this.#height === 0) {
      return null;
    }
    const { x, y } = this.#offset(event);
    return new Vector2((x / this.#width) * 2 - 1, 1 - (y / this.#height) * 2);
  }

  /** The project point under the pointer of `event`, through the camera that draws. */
  #toProject(event: MouseEvent): ProjectPoint | null {
    const device = this.#deviceCoordinates(event);
    if (device === null) {
      return null;
    }
    const point = new Vector3(device.x, device.y, 0).unproject(this.#camera);
    return { x: point.x, y: point.y };
  }

  /**
   * What a click at `point` (from `event`) hits: the topmost component, or none, and every
   * hotspot there: end points, reference lines and the bodies, a display mesh under the
   * pointer or else a long edge beside it.
   */
  #hitAt(
    event: MouseEvent,
    point: ProjectPoint,
  ): { entityId: string | null; hotspots: ViewportHotspot[] } {
    const meshes = this.#pick(event);
    const bodies = meshes.length > 0 ? meshes : this.#besideEdges(point);
    return {
      entityId: bodies[0] ?? null,
      hotspots: [
        ...this.#endpoints(point),
        ...this.#referenceLinesAt(point),
        ...bodies.map((entityId): ViewportHotspot => ({ kind: "body", entityId })),
      ],
    };
  }

  /**
   * The IDs of the components under the pointer of `event`, looking down from the camera,
   * the topmost first.
   */
  #pick(event: MouseEvent): string[] {
    const device = this.#deviceCoordinates(event);
    if (device === null) {
      return [];
    }
    this.#raycaster.setFromCamera(device, this.#camera);
    const ids = this.#raycaster
      .intersectObjects(this.#fills, false)
      .map((hit) => hit.object.parent?.name)
      .filter((id) => id !== undefined);
    return [...new Set(ids)];
  }

  /**
   * The end points of the axes of the walls within {@link HOTSPOT_PIXELS} of `point` on the
   * screen, the nearest first.
   */
  #endpoints(point: ProjectPoint): ViewportHotspot[] {
    const radius = HOTSPOT_PIXELS / this.#pixelsPerMetre;
    const endpoints: [number, ViewportHotspot][] = [];
    for (const wall of this.#shownWalls()) {
      for (const end of WALL_ENDS) {
        const [x, y] = axisPoint(wall.axis, end);
        const distance = Math.hypot(point.x - x, point.y - y);
        if (distance <= radius) {
          endpoints.push([distance, { kind: "endpoint", entityId: wall.entityId, end }]);
        }
      }
    }
    return endpoints.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
  }

  /**
   * The reference lines of the walls within {@link REFERENCE_LINE_PIXELS} of `point` on the
   * screen, strictly between the ends of their axes, the nearest first, each with `point`
   * projected onto it.
   */
  #referenceLinesAt(point: ProjectPoint): ViewportHotspot[] {
    const strip = REFERENCE_LINE_PIXELS / this.#pixelsPerMetre;
    const lines: [number, ViewportHotspot][] = [];
    for (const wall of this.#shownWalls()) {
      const { along, across, length } = alongAndAcross(wall, point);
      if (along > 0 && along < length && Math.abs(across) <= strip) {
        const [[startX, startY], [endX, endY]] = wall.axis;
        const share = along / length;
        lines.push([
          Math.abs(across),
          {
            kind: "referenceLine",
            entityId: wall.entityId,
            point: { x: startX + share * (endX - startX), y: startY + share * (endY - startY) },
          },
        ]);
      }
    }
    return lines.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
  }

  /**
   * The IDs of the walls with a long edge within {@link EDGE_PIXELS} of `point` on the
   * screen, outside their body and between the ends of their axis, the nearest first; the
   * side of a long edge that is the reference line is left out. For a click beside every
   * display mesh: the edge drawn belongs to the body.
   */
  #besideEdges(point: ProjectPoint): string[] {
    const strip = EDGE_PIXELS / this.#pixelsPerMetre;
    const walls: [number, string][] = [];
    for (const wall of this.#shownWalls()) {
      const { along, across, length } = alongAndAcross(wall, point);
      const [right, left] = facesAcrossAxis(wall.referenceSide, wall.thickness);
      // How far outside the right and the left long face; the face it lies outside of.
      const [outsideRight, outsideLeft] = [right - across, across - left];
      const outside = Math.max(outsideRight, outsideLeft);
      const face = outsideRight > outsideLeft ? right : left;
      // A face at 0 is the reference line, which has its own strip.
      if (along >= 0 && along <= length && outside <= strip && face !== 0) {
        walls.push([outside, wall.entityId]);
      }
    }
    return walls.sort(([a], [b]) => a - b).map(([, entityId]) => entityId);
  }

  /** The walls of the scene that have a display mesh; one without shows nothing to hit. */
  #shownWalls(): ViewportWall[] {
    const shown = new Set(this.#objects.children.map((object) => object.name));
    return this.#walls.filter((wall) => shown.has(wall.entityId));
  }

  /**
   * The IDs of the components whose display mesh the rectangle `corners` touches in the
   * plan, in the order of the scene: a triangle of the mesh, seen from above, overlaps it
   * or meets its edge.
   */
  #touched(corners: readonly [ProjectPoint, ProjectPoint]): string[] {
    const [a, b] = corners;
    // Seen from above, the rectangle is a column through everything the camera sees.
    const column = new Box3(
      new Vector3(Math.min(a.x, b.x), Math.min(a.y, b.y), -CAMERA_HEIGHT),
      new Vector3(Math.max(a.x, b.x), Math.max(a.y, b.y), CAMERA_HEIGHT),
    );
    return this.#objects.children
      .filter((object) =>
        object.children.some((part) => part instanceof Mesh && meets(part.geometry, column)),
      )
      .map((object) => object.name);
  }

  #resize(): void {
    const width = this.#host.clientWidth;
    const height = this.#host.clientHeight;
    if (width === this.#width && height === this.#height) {
      return;
    }
    this.#width = width;
    this.#height = height;
    this.#renderer?.setSize(width, height, false);
    if (this.#showAllPending) {
      this.showAll();
    } else {
      this.#updateCamera();
    }
  }

  /** Points the camera at what the view shows: straight down, x right, y up. */
  #updateCamera(): void {
    const camera = this.#camera;
    const halfWidth = this.#width / 2 / this.#pixelsPerMetre;
    const halfHeight = this.#height / 2 / this.#pixelsPerMetre;
    camera.left = -halfWidth;
    camera.right = halfWidth;
    camera.top = halfHeight;
    camera.bottom = -halfHeight;
    camera.near = 1;
    camera.far = 2 * CAMERA_HEIGHT;
    camera.position.set(this.#centre.x, this.#centre.y, CAMERA_HEIGHT);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    this.#drawGrid();
    this.#reportScale();
    this.#requestRender();
  }

  /** Reports the scale to {@link ViewportOptions.onScale} if it changed since last time. */
  #reportScale(): void {
    if (this.#reportedScale !== this.#pixelsPerMetre) {
      this.#reportedScale = this.#pixelsPerMetre;
      this.#options.onScale?.(this.#pixelsPerMetre);
    }
  }

  /** Draws the lines of the grid across what the camera sees. */
  #drawGrid(): void {
    const spacing = gridSpacing(this.#pixelsPerMetre);
    const camera = this.#camera;
    const [left, right] = [this.#centre.x + camera.left, this.#centre.x + camera.right];
    const [bottom, top] = [this.#centre.y + camera.bottom, this.#centre.y + camera.top];
    const points: Vector3[] = [];
    for (let i = Math.ceil(left / spacing); i * spacing <= right; i++) {
      points.push(new Vector3(i * spacing, bottom, 0), new Vector3(i * spacing, top, 0));
    }
    for (let i = Math.ceil(bottom / spacing); i * spacing <= top; i++) {
      points.push(new Vector3(left, i * spacing, 0), new Vector3(right, i * spacing, 0));
    }
    this.#grid.geometry.dispose();
    this.#grid.geometry = new BufferGeometry().setFromPoints(points);
  }

  /** Draws once at the next frame, if there is a renderer. */
  #requestRender(): void {
    const renderer = this.#renderer;
    if (renderer === null || this.#frame !== 0) {
      return;
    }
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      renderer.render(this.#scene, this.#camera);
    });
  }

  /** Gives every component the materials for highlighted or not. */
  #applyHighlight(): void {
    for (const object of this.#objects.children) {
      const highlighted = this.#highlighted.has(object.name);
      for (const part of object.children) {
        if (part instanceof Mesh) {
          part.material = highlighted ? this.#highlightFillMaterial : this.#fillMaterial;
        } else if (part instanceof LineSegments) {
          part.material = highlighted ? this.#highlightOutlineMaterial : this.#outlineMaterial;
        }
      }
    }
  }

  #clearObjects(): void {
    for (const object of this.#objects.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
        }
      }
    }
    this.#objects.clear();
    this.#fills = [];
  }

  /** Draws the shapes of {@link setPreview} with the components of the scene. */
  #drawPreview(): void {
    this.#clearPreview();
    for (const shape of this.#preview) {
      if (shape.kind === "outlines") {
        // The outlines of the components themselves, moved; they keep their geometry.
        const outlines = new Group();
        outlines.position.set(shape.offset.x, shape.offset.y, 0);
        for (const object of this.#shownOf(shape.entityIds)) {
          for (const part of object.children) {
            if (part instanceof LineSegments) {
              outlines.add(overScene(new LineSegments(part.geometry, this.#previewMaterial)));
            }
          }
        }
        this.#previewShapes.add(outlines);
        continue;
      }
      const geometry = new BufferGeometry().setFromPoints(
        previewPoints(shape).map((point) => new Vector3(point.x, point.y, 0)),
      );
      this.#previewShapes.add(overScene(new Line(geometry, this.#previewMaterial)));
    }
  }

  /** The reference lines of the highlighted walls that have a display mesh. */
  #referenceLines(): ViewportReferenceLine[] {
    return this.#shownWalls()
      .filter((wall) => this.#highlighted.has(wall.entityId))
      .map((wall) => {
        const [start, end] = wall.axis.map(([x, y]) => ({ x, y }));
        return { entityId: wall.entityId, ends: [start, end] };
      });
  }

  /** Draws the reference lines of the highlighted walls, with their handles, over the scene. */
  #drawReferenceLines(): void {
    this.#clearReferenceLines();
    for (const { ends } of this.#referenceLines()) {
      const geometry = new BufferGeometry().setFromPoints(
        ends.map((point) => new Vector3(point.x, point.y, 0)),
      );
      this.#referenceShapes.add(
        overScene(new Line(geometry, this.#previewMaterial)),
        overScene(new Points(geometry, this.#handleMaterial)),
      );
    }
  }

  #clearReferenceLines(): void {
    // Line and handles share their geometry.
    for (const shape of this.#referenceShapes.children) {
      if (shape instanceof Line) {
        shape.geometry.dispose();
      }
    }
    this.#referenceShapes.clear();
  }

  /** The objects of the shown components among `ids`, in the order of the scene. */
  #shownOf(ids: readonly string[]): Object3D[] {
    return this.#objects.children.filter((object) => ids.includes(object.name));
  }

  /** Removes the preview; the geometry of moved outlines belongs to the scene. */
  #clearPreview(): void {
    for (const shape of this.#previewShapes.children) {
      if (shape instanceof Line) {
        shape.geometry.dispose();
      }
    }
    this.#previewShapes.clear();
  }
}

/**
 * Where `point` lies from `wall` in plan: how far along its axis from its start (`along`),
 * how far across it towards its left (`across`, as `facesAcrossAxis` measures), and the
 * length of the axis. For an axis of length zero, `along` is 0.
 */
function alongAndAcross(
  wall: PlanWall,
  point: ProjectPoint,
): { along: number; across: number; length: number } {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const length = axisLength(wall.axis);
  const left = leftOfAxis(wall.axis);
  const [dx, dy] = [point.x - startX, point.y - startY];
  const along = length === 0 ? 0 : (dx * (endX - startX) + dy * (endY - startY)) / length;
  return { along, across: dx * left.x + dy * left.y, length };
}

/** The geometry of each mesh of `meshes`, by the ID of its component, in their order. */
function geometriesById(meshes: readonly ViewportMesh[]): Map<string, BufferGeometry[]> {
  const byId = new Map<string, BufferGeometry[]>();
  for (const mesh of meshes) {
    const geometry = new BufferGeometry();
    geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
    geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
    geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
    byId.set(mesh.entityId, [...(byId.get(mesh.entityId) ?? []), geometry]);
  }
  return byId;
}

/** Frees the geometry of the components in `parent`, one group each, and removes them. */
function clearGroups(parent: Group): void {
  for (const object of parent.children) {
    for (const part of object.children) {
      if (part instanceof Mesh || part instanceof LineSegments) {
        part.geometry.dispose();
      }
    }
  }
  parent.clear();
}

/** `shape` drawn over the scene, wherever it lies, like the preview. */
function overScene<T extends Line | Points>(shape: T): T {
  shape.frustumCulled = false;
  shape.renderOrder = 2;
  return shape;
}

/** The points of `shape` in the plan, in the order a line through them draws it. */
function previewPoints(shape: PreviewLine | PreviewRectangle | PreviewPolygon): ProjectPoint[] {
  switch (shape.kind) {
    case "line":
      return [shape.start, shape.end];
    case "polygon":
      return shape.points.length === 0 ? [] : [...shape.points, shape.points[0]];
    case "rectangle": {
      const [a, b] = shape.corners;
      return [a, { x: b.x, y: a.y }, b, { x: a.x, y: b.y }, a];
    }
  }
}

/** The renderer `choice` asks for; without a choice WebGL 2 where the browser has it. */
function createRenderer(
  canvas: HTMLCanvasElement,
  choice: ViewportOptions["renderer"],
): WebGLRenderer | null {
  const renderer = choice ?? (typeof WebGL2RenderingContext === "undefined" ? "none" : "webgl");
  if (renderer === "none") {
    return null;
  }
  try {
    const webgl = new WebGLRenderer({ canvas, antialias: true });
    webgl.setPixelRatio(window.devicePixelRatio);
    return webgl;
  } catch (error) {
    // Without a picture the viewport still reports clicks and the pointer.
    console.error("The viewport cannot draw: WebGL 2 is not available.", error);
    return null;
  }
}

/** Whether a triangle of `geometry`, whose triangles its index lists, meets `box`. */
function meets(geometry: BufferGeometry, box: Box3): boolean {
  const position = geometry.getAttribute("position");
  const index = geometry.getIndex();
  if (index === null) {
    return false;
  }
  const triangle = new Triangle();
  for (let i = 0; i + 2 < index.count; i += 3) {
    const [a, b, c] = [index.getX(i), index.getX(i + 1), index.getX(i + 2)];
    if (box.intersectsTriangle(triangle.setFromAttributeAndIndices(position, a, b, c))) {
      return true;
    }
  }
  return false;
}

/**
 * The spacing of the grid at `pixelsPerMetre`: the smallest 10ⁿ m that is at least
 * {@link GRID_PIXELS} on the screen.
 */
function gridSpacing(pixelsPerMetre: number): number {
  // Rounded first, so that e.g. exactly 8 px for 0.1 m give 0.1 m despite floating point.
  const exponent = Math.ceil(Number(Math.log10(GRID_PIXELS / pixelsPerMetre).toFixed(9)));
  return 10 ** exponent;
}

function clampScale(pixelsPerMetre: number): number {
  return Math.min(MAX_PIXELS_PER_METRE, Math.max(MIN_PIXELS_PER_METRE, pixelsPerMetre));
}
