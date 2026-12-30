/**
 * The viewport: shows display meshes and reports clicks and the pointer. It is the only
 * module of the UI that uses three.js; the rest of the UI hands it plain data and gets
 * IDs and project coordinates back, so the engine that draws can be exchanged (see
 * "Viewport als abgeschlossene Komponente" in
 * Documentation/software-architektur/rendering-export.md). It does not know
 * `BackendClient`.
 *
 * It is a floor plan: an orthographic view from above, looking down along Z. A scene with
 * the floor plan's cut (`outlines`, since M3) shows its cut areas with their hatch patterns
 * and pens and its outlines; a scene without shows the meshes from above. The middle mouse
 * button moves the view, and so does the primary button while Space is held; the wheel
 * zooms about the pointer, also with Ctrl, as the browser reports a pinch on the trackpad.
 * It draws components highlighted when told their IDs, e.g. those of the selection, whose
 * logic it does not know; of a highlighted wall it also shows the reference line (the axis)
 * with its end points as handles. A drag with the primary button it reports as a rectangle and,
 * once released, with the components the rectangle touches. Over the scene it shows the
 * preview of a tool: lines, rectangles, closed outlines, the outlines of components at an
 * offset, snap markers with their hint text, guide lines with theirs, dimension lines
 * with their text, labels at the pointer and temporary grey areas.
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
  LineDashedMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  Object3D,
  OrthographicCamera,
  Points,
  PointsMaterial,
  Scene,
  Uint32BufferAttribute,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";

import { StairLayoutError, stairEdges, stairLayout } from "../plan/StairLayout";
import { axisArc, referenceLinePoints } from "../plan/WallPlan";
import { measured, PROFILE_MEASURES } from "../profile";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import {
  dashLength,
  DEFAULT_PAPER_SCALE,
  dashSegments,
  edges,
  gridSegments,
  hatchLength,
  hatchSegments,
  penWidth,
  polylineSegments,
  type PlanSegment,
} from "./PlanGeometry";
import {
  GESTURES_AT_REST,
  gestureStep,
  type GestureInput,
  type GesturePointer,
  type GestureState,
} from "./Gestures";
import { hitInRectangle, hitTest, type Hit, type HitBody, type HitStair } from "./HitTest";
import { PointerLayer } from "./PointerLayer";
import {
  AREA_OPACITY,
  drawPreviewShape,
  isScreenBound,
  overScene,
  shapeOf,
  type PreviewContext,
} from "./PreviewDrawers";
import { ComparisonShapes, type ViewportComparison } from "./Comparison";
import { MarkShapes, type ViewportMarks } from "./Marks";
import { ProposedShapes, type ViewportProposal } from "./Proposed";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportCamera,
  ViewportContent,
  ViewportGrid,
  ViewportGridLine,
  ViewportLine,
  ViewportAppearance,
  ViewportLineWeight,
  ViewportOptions,
  ViewportPlanArea,
  ViewportPlanLine,
  ViewportPointer,
  ViewportPointerStyle,
  ViewportPointerTool,
  ViewportReferenceLine,
  ViewportOverlay,
  ViewportRegion,
  ViewportScene,
  ViewportSlab,
  ViewportStair,
  ViewportWall,
} from "./ViewportTypes";

/** The Hatch Pattern the scene brings along for a dot of a symbol, no hatch of a cut area. */
const SOLID_FILL = "builtin:solid";

/** Size of the handles at the end points of a reference line, in px on the screen. */
const HANDLE_PIXELS = 7;
/** Diameter of the ring around a kept point, in px on the screen: around a snap marker. */
const KEPT_POINT_PIXELS = 18;
/** The dashes of a dashed preview outline and the gaps between them, in px on the screen. */
export const DASH_PIXELS = 6;
export const GAP_PIXELS = 4;
/** The scale before anyone zooms: 50 px per metre, so 800 px show 16 m. */
const DEFAULT_PIXELS_PER_METRE = 50;
/** Zoom limits: 0.5 px per metre (800 px show 1.6 km) up to 20 px per millimetre. */
const MIN_PIXELS_PER_METRE = 0.5;
const MAX_PIXELS_PER_METRE = 20_000;
/** The share of width or height the scene fills after {@link Viewport.showAll}. */
const SHOW_ALL_FILL = 0.8;
/** How long after the last zoom the floor plan is drawn anew, in ms. */
const ZOOM_REDRAW_MILLISECONDS = 150;
/** How opaque the fills of the underlay are: pale beside the scene. */
const UNDERLAY_OPACITY = 0.3;
/** How opaque the lines of the underlay are: thin, so a little stronger than its fills. */
const UNDERLAY_LINE_OPACITY = 0.5;
/** The underlay is drawn after the grid (−2, −1) and before the scene (0 and up). */
const UNDERLAY_ORDER = -0.5;
/** The overlaid branches (#392) are drawn over the underlay, still before the scene. */
const OVERLAY_ORDER = -0.4;
/**
 * Added to the render order of the tint and the lines of a highlighted component in the plan:
 * they are drawn after every part of the others (0 to 0.75), also of an original its pasted
 * copy lies exactly on (#426), and still before the preview (2).
 */
const HIGHLIGHTED_ORDER = 1;
/** How opaque the lines of an overlaid branch are: thin lines like a tracing. */
const OVERLAY_LINE_OPACITY = 0.85;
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
 * The three.js scene of the viewport in `element` (or `element` itself); `undefined` if there
 * is no viewport in it. For tests of what WebGL draws over what, which `viewportContent`
 * cannot tell: the preview lies in the group named `"preview"`, the reference lines in
 * `"referenceLines"`, a component in the group named by its ID.
 */
export function viewportScene(element: Element): Scene | undefined {
  for (const [host, viewport] of live) {
    if (element.contains(host)) {
      return viewport.scene;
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
  /** One group per component, named by its ID. */
  readonly #objects = new Group();
  /** The bodies of all components, which a click or a drag can hit, in the order drawn. */
  #bodies: HitBody[] = [];
  /** The walls of the scene in plan, whose end points a click can hit. */
  #walls: readonly ViewportWall[] = [];
  /** The slabs of the scene in plan, whose points, edges (#309) and slope arrows (#314) a click can hit. */
  #slabs: readonly ViewportSlab[] = [];
  /** The stairs of the scene in plan, whose Walking Line and edges (#610) a click can hit. */
  #stairs: readonly RememberedStair[] = [];
  readonly #fillMaterial: MeshBasicMaterial;
  readonly #outlineMaterial: LineBasicMaterial;
  readonly #highlightFillMaterial: MeshBasicMaterial;
  readonly #highlightOutlineMaterial: LineBasicMaterial;
  /** The IDs to draw highlighted, also in a later scene. */
  #highlighted: ReadonlySet<string> = new Set();
  /** The IDs of the components under the pointer as last reported to `onHover`. */
  #hovered: readonly string[] = [];
  /** One line per shape of the preview, for outlines a group of them. */
  readonly #previewShapes = new Group();
  readonly #previewMaterial: LineBasicMaterial;
  /** The fill of a temporary area of the preview, pale grey. */
  readonly #areaMaterial: MeshBasicMaterial;
  /** Guide lines: the colour of the preview, paler, so the line being drawn stands out. */
  readonly #guideMaterial: LineBasicMaterial;
  /** Dashed preview rectangles: the colour of the preview, dashes as long at every zoom. */
  readonly #dashedPreviewMaterial: LineDashedMaterial;
  #preview: readonly PreviewShape[] = [];
  /**
   * The hint texts of the snap markers and the texts of the dimension lines of the preview,
   * as elements over the canvas.
   */
  #labels: HTMLElement[] = [];
  /** The kept points of the track, and their rings as elements over the canvas (#573). */
  #keptPoints: readonly ProjectPoint[] = [];
  #keptRings: HTMLElement[] = [];
  /** The reference lines of the highlighted walls and their handles. */
  readonly #referenceShapes = new Group();
  readonly #handleMaterial: PointsMaterial;
  /** The floor plan's cut of the scene; `null` for a scene that shows its meshes. */
  #plan:
    | (Required<
        Omit<
          ViewportScene,
          "meshes" | "walls" | "slabs" | "stairs" | "lines" | "appearances"
        >
      > & {
        readonly lines: readonly ViewportLine[] | null;
        readonly appearances: readonly ViewportAppearance[];
      })
    | null = null;
  /** The scale the plan was last drawn at. */
  #planScale = 0;
  /** What the plan draws, as plain data. */
  #planContent: ViewportContent["plan"] = null;
  /** How the plan draws its lines, see {@link setLineWeight}. */
  #lineWeight: ViewportLineWeight = "pen";
  /** The paper scale of the plan, 1:n, see {@link setPaperScale}. */
  #paperScale = DEFAULT_PAPER_SCALE;
  /** The construction grid, see {@link setGrid}; `null`: none. */
  #grid: ViewportGrid | null = null;
  /** The lines of the grid, under everything else. */
  readonly #gridShapes = new Group();
  readonly #gridMajorMaterial: LineBasicMaterial;
  readonly #gridMinorMaterial: LineBasicMaterial;
  /** What the grid draws, as plain data. */
  #gridContent: ViewportContent["grid"] = null;
  /**
   * The pale underlay, see {@link setUnderlay}: one group per component, between the grid
   * and the scene; nothing in it can be hit.
   */
  readonly #underlay = new Group();
  /**
   * The overlaid branches, see {@link setOverlays}: one group per branch, in it one group per
   * component, between the underlay and the scene.
   */
  readonly #overlays = new Group();
  readonly #underlayFillMaterial: MeshBasicMaterial;
  readonly #underlayLineMaterial: LineBasicMaterial;
  /** The preview of an open AI Change Set (#223), see {@link setProposed}. */
  readonly #proposed: ProposedShapes;
  /** The marks of the floor plan of a merge (#368), see {@link setMarks}. */
  readonly #marks: MarkShapes;
  /** The Compare Mode (#386), see {@link setComparison}; `null`: off. */
  #comparison: ViewportComparison | null = null;
  /** What the Compare Mode draws from its base, over the scene. */
  readonly #comparisonShapes = new ComparisonShapes();
  /** The area a click hits in the plan: invisible, or tinted when highlighted. */
  readonly #pickMaterial: MeshBasicMaterial;
  readonly #highlightPickMaterial: MeshBasicMaterial;
  /** Outlines of highlighted components in the plan. */
  readonly #highlightLineMaterial: MeshBasicMaterial;
  /** Colour of a pen the scene does not have. */
  readonly #penFallbackColour: string;

  /** What the view shows: the project point in its middle and the scale. */
  #centre: ProjectPoint = { x: 0, y: 0 };
  #pixelsPerMetre = DEFAULT_PIXELS_PER_METRE;
  /** The scale last reported to {@link ViewportOptions.onScale}. */
  #reportedScale: number | null = null;
  /** The view last reported to {@link ViewportOptions.onView} or set by {@link setView}. */
  #reportedView: ViewportCamera | null = null;
  #width = 0;
  #height = 0;
  /**
   * The project point of the last click that was not the second of a double click, for the
   * second one (`detail` 2) and the double click after it; `null` before the first click.
   */
  #firstClick: ProjectPoint | null = null;
  /** Whether the last click was the second of a double click, see {@link #firstClick}. */
  #secondClick = false;
  /** {@link showAll} waits for the element to get a size. */
  #showAllPending = false;
  /**
   * The region the view shows (#584), which it keeps at every size of the element; `null` once
   * it has moved otherwise.
   */
  #region: ViewportRegion | null = null;
  /** The pointer the view draws itself, on its layer over the canvas. */
  readonly #pointer: PointerLayer;
  /**
   * What the gestures know: Space, the pointer over the view, the button moving the view, the
   * press of the primary button and the click after it, see {@link gestureStep}.
   */
  #gestures: GestureState = GESTURES_AT_REST;

  readonly #listening = new AbortController();
  readonly #resizeObserver: ResizeObserver | null;
  #frame = 0;
  /** Whether the camera follows a zoom only at the next frame, see {@link #zoomed}. */
  #cameraPending = false;
  /** The timer that draws the plan anew after zooming, see {@link #zoomed}; 0: none. */
  #planRedraw = 0;

  constructor(host: HTMLElement, options: ViewportOptions = {}) {
    this.#host = host;
    this.#options = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.className = "viewport-canvas";
    host.append(this.#canvas);
    this.#pointer = new PointerLayer(host, this.#canvas, (point) => this.#toScreen(point));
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
    // The preview, the reference lines and their handles are transparent, though fully
    // opaque to the eye: WebGL draws all opaque objects first and the transparent ones after,
    // `renderOrder` sorts only within each list. The floor plan is transparent, so in the
    // opaque list the fill of a wall would cover them (#401).
    this.#previewMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      transparent: true,
      depthTest: false,
    });
    this.#areaMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      transparent: true,
      opacity: AREA_OPACITY,
      depthTest: false,
      depthWrite: false,
      side: DoubleSide,
    });
    this.#dashedPreviewMaterial = new LineDashedMaterial({
      color: colour("--accent", "#0a84ff"),
      transparent: true,
      depthTest: false,
    });
    this.#guideMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      transparent: true,
      opacity: 0.45,
      depthTest: false,
    });
    this.#pickMaterial = planMaterial("#000000", 0);
    this.#highlightPickMaterial = planMaterial(colour("--accent-dim", "#8ab8f0").getStyle(), 0.4);
    this.#highlightLineMaterial = planMaterial(colour("--accent", "#0a84ff").getStyle(), 1);
    this.#penFallbackColour = `#${colour("--text", "#1d1d1f").getHexString()}`;
    // Squares of the same size at every zoom.
    this.#handleMaterial = new PointsMaterial({
      color: colour("--accent", "#0a84ff"),
      size: HANDLE_PIXELS,
      sizeAttenuation: false,
      transparent: true,
      depthTest: false,
    });
    // The grid in the colour of borders, its minor lines paler; it neither hides nor is hit.
    const gridMaterial = (opacity: number) =>
      new LineBasicMaterial({
        color: colour("--border", "#d2d2d7"),
        transparent: true,
        opacity,
        depthTest: false,
        depthWrite: false,
      });
    this.#gridMajorMaterial = gridMaterial(1);
    this.#gridMinorMaterial = gridMaterial(0.45);
    // The underlay pale in `--dim`, without writing depth: the components cover it, and
    // the meshes of a scene without a floor plan, which lie higher, hide it.
    this.#underlayFillMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      side: DoubleSide,
      transparent: true,
      opacity: UNDERLAY_OPACITY,
      depthWrite: false,
    });
    this.#underlayLineMaterial = new LineBasicMaterial({
      color: colour("--dim", "#86868b"),
      transparent: true,
      opacity: UNDERLAY_LINE_OPACITY,
      depthWrite: false,
    });
    this.#proposed = new ProposedShapes(
      colour("--accent", "#0a84ff").getStyle(),
      colour("--dim", "#86868b").getStyle(),
    );
    this.#marks = new MarkShapes();
    this.#previewShapes.name = "preview";
    this.#referenceShapes.name = "referenceLines";
    this.#scene.add(
      this.#gridShapes,
      this.#underlay,
      this.#overlays,
      this.#objects,
      this.#proposed.group,
      this.#marks.group,
      this.#comparisonShapes.group,
      this.#referenceShapes,
      this.#previewShapes,
    );

    this.#listen();
    this.#resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#resize());
    this.#resizeObserver?.observe(host);
    // The view it starts with is no change: a viewport mounted later, e.g. the result of a
    // merge or a view back from full screen (#378), must not move the views coupled to it.
    this.#reportedView = this.#view();
    this.#resize();
    this.#reportScale();
    live.set(host, this);
  }

  /**
   * Shows `scene` instead of the previous one: one object per component ID. What the view
   * shows and which IDs are highlighted stay as they are.
   */
  setScene(scene: ViewportScene): void {
    measured(PROFILE_MEASURES.setScenePlan, () => this.#showScene(scene));
  }

  #showScene(scene: ViewportScene): void {
    this.#walls = structuredClone(scene.walls ?? []);
    this.#slabs = structuredClone(scene.slabs ?? []);
    const before = new Map(this.#stairs.map((stair) => [stair.entityId, stair]));
    this.#stairs = (scene.stairs ?? []).map((stair) => hitStair(stair, before.get(stair.entityId)));
    if (scene.outlines !== undefined) {
      this.#plan = structuredClone({
        cutPolygons: scene.cutPolygons ?? [],
        outlines: scene.outlines,
        hatchPatterns: scene.hatchPatterns ?? [],
        pens: scene.pens ?? [],
        lines: scene.lines ?? null,
        lineTypes: scene.lineTypes ?? [],
        appearances: scene.appearances ?? [],
      });
      this.#drawPlan();
      return;
    }
    this.#plan = null;
    this.#planContent = null;
    this.#clearObjects();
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
      this.#bodies.push({
        kind: "mesh",
        entityId: mesh.entityId,
        positions: mesh.positions,
        indices: mesh.indices,
      });
    }
    this.#applyHighlight();
    this.#drawReferenceLines();
    // Outlines in the preview follow the new scene.
    this.#drawPreview();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Shows `underlay` pale under the scene, e.g. the scene of the Storey below
   * („Durchscheinen“), instead of the previous one; `null`: none. Like {@link setScene} it
   * draws the floor plan's cut where it has `outlines`: each outline as a thin pale line,
   * without fills, hatches and pens; otherwise its meshes, pale filled and outlined. A
   * click, a drag, a hotspot or a highlight never finds it, and a new scene keeps it.
   */
  setUnderlay(underlay: Pick<ViewportScene, "meshes" | "outlines"> | null): void {
    this.#clearUnderlay();
    const byId = new Map<string, Group>();
    const objectOf = (entityId: string): Group => {
      let object = byId.get(entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        byId.set(entityId, object);
        this.#underlay.add(object);
      }
      return object;
    };
    if (underlay?.outlines !== undefined) {
      for (const outline of underlay.outlines) {
        const line = new LineSegments(
          new BufferGeometry().setFromPoints(
            edges(outline.points).flatMap((segment) =>
              segment.map(([x, y]) => new Vector3(x, y, 0)),
            ),
          ),
          this.#underlayLineMaterial,
        );
        line.renderOrder = UNDERLAY_ORDER;
        objectOf(outline.entityId).add(line);
      }
    } else {
      for (const mesh of underlay?.meshes ?? []) {
        const geometry = new BufferGeometry();
        geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
        geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
        geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
        const fill = new Mesh(geometry, this.#underlayFillMaterial);
        const line = new LineSegments(new EdgesGeometry(geometry), this.#underlayLineMaterial);
        fill.renderOrder = line.renderOrder = UNDERLAY_ORDER;
        objectOf(mesh.entityId).add(fill, line);
      }
    }
    this.#underlay.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Shows `overlays` as thin lines in the colour of each over the underlay and under the scene
   * (#392), instead of the previous ones; none: none. Like {@link setUnderlay} it draws the cut
   * of the floor plan where it has `outlines`, otherwise the edges of its meshes, never fills.
   * A click, a drag, a hotspot or a highlight never finds them, and a new scene keeps them.
   */
  setOverlays(overlays: readonly ViewportOverlay[]): void {
    this.#clearOverlays();
    for (const overlay of overlays) {
      const group = new Group();
      group.name = overlay.id;
      group.userData = { colour: overlay.colour };
      const material = new LineBasicMaterial({
        color: this.#cssColour(overlay.colour),
        transparent: true,
        opacity: OVERLAY_LINE_OPACITY,
        depthTest: false,
        depthWrite: false,
      });
      const byId = new Map<string, Group>();
      const objectOf = (entityId: string): Group => {
        let object = byId.get(entityId);
        if (object === undefined) {
          object = new Group();
          object.name = entityId;
          byId.set(entityId, object);
          group.add(object);
        }
        return object;
      };
      if (overlay.outlines !== undefined) {
        for (const outline of overlay.outlines) {
          const line = new LineSegments(
            new BufferGeometry().setFromPoints(
              edges(outline.points).flatMap((segment) =>
                segment.map(([x, y]) => new Vector3(x, y, 0)),
              ),
            ),
            material,
          );
          line.renderOrder = OVERLAY_ORDER;
          objectOf(outline.entityId).add(line);
        }
      } else {
        for (const mesh of overlay.meshes ?? []) {
          const geometry = new BufferGeometry();
          geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
          geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
          geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
          const line = new LineSegments(new EdgesGeometry(geometry), material);
          line.renderOrder = OVERLAY_ORDER;
          objectOf(mesh.entityId).add(line);
          geometry.dispose();
        }
      }
      group.userData.material = material;
      this.#overlays.add(group);
    }
    this.#overlays.updateMatrixWorld();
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
   * Shows `proposal`, the preview of an open AI Change Set (#223), over the scene instead of
   * the previous one; `null`: none. Its outlines (or meshes without) are drawn in the colour
   * of the highlight, deleted components dashed and pale; a click never finds them, and a
   * new scene keeps them.
   */
  setProposed(proposal: ViewportProposal | null): void {
    this.#proposed.set(proposal);
    this.#requestRender();
  }

  /**
   * Shows `marks`, those of the floor plan of a merge (#368), over the scene instead of the
   * previous ones; `null`: none. Each component in the colour of the diff palette for what was
   * done to it, deleted ones dashed, each in that of unchanged once confirmed; a click never
   * finds them, and a new scene keeps them.
   */
  setMarks(marks: ViewportMarks | null): void {
    this.#marks.set(marks);
    this.#requestRender();
  }

  /**
   * Draws the floor plan in the Compare Mode `comparison` (#386), `null`: as usual. The lines
   * and the hatches of each component in the colours of the comparison instead of its pens
   * (widths and Line Types stay): unchanged ones in `unchanged`, added ones and the new state
   * of changed ones in `added`; over the scene, what was deleted and the old state of what was
   * changed as the base has it, in `deleted`, which a click never finds. It holds for later
   * scenes too.
   */
  setComparison(comparison: ViewportComparison | null): void {
    if (comparison === null && this.#comparison === null) {
      return;
    }
    this.#comparison = comparison === null ? null : structuredClone(comparison);
    this.#comparisonShapes.set(comparison);
    this.#drawPlan();
    this.#requestRender();
  }

  /**
   * Moves and zooms the view to `view`, e.g. that of a coupled view (#368); it is not
   * reported to {@link ViewportOptions.onView}.
   */
  setView(view: ViewportCamera): void {
    this.#leaveShown();
    const before = this.#pixelsPerMetre;
    this.#centre = { x: view.centre.x, y: view.centre.y };
    this.#pixelsPerMetre = clampScale(view.pixelsPerMetre);
    this.#reportedView = this.#view();
    if (this.#pixelsPerMetre === before) {
      this.#updateCamera();
    } else {
      this.#zoomed();
    }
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
   * Shows a ring around each of `points`, the kept points of the track, the same size on the
   * screen at every zoom, instead of the previous ones; `[]`: none. They are not part of the
   * preview, as they belong to no tool.
   */
  setKeptPoints(points: readonly ProjectPoint[]): void {
    this.#keptPoints = structuredClone(points);
    this.#drawKeptPoints();
  }

  /**
   * Draws the lines of the floor plan's cut, outlines, view lines and the lines of hatches,
   * in the width of their pens (`"pen"`, the default) or all 1 px wide (`"thin"`);
   * backgrounds and solid fills stay. It holds for later scenes too and changes nothing but
   * the picture.
   */
  setLineWeight(lineWeight: ViewportLineWeight): void {
    if (lineWeight === this.#lineWeight) {
      return;
    }
    this.#lineWeight = lineWeight;
    this.#drawPlan();
  }

  /**
   * Draws the floor plan at the paper scale (Papiermaßstab) 1:`paperScale`, 1:100 at the
   * start: pen widths and the lengths of hatch patterns and Line Types bound to paper are
   * millimetres on paper at this scale, the same in the model at every zoom (#193). The zoom
   * never changes it. It holds for later scenes too and changes nothing but the picture.
   */
  setPaperScale(paperScale: number): void {
    if (paperScale === this.#paperScale) {
      return;
    }
    this.#paperScale = paperScale;
    this.#drawPlan();
  }

  /**
   * Draws the construction grid `grid` under everything else, `null`: none. It draws only
   * the visible area, anew whenever the view moves or zooms, and only lines at least a few
   * pixels apart: zoomed out, first the minor lines go, then the major ones. It holds for
   * later scenes too and changes nothing but the picture; a click never hits it.
   */
  setGrid(grid: ViewportGrid | null): void {
    const same =
      grid === null || this.#grid === null
        ? grid === this.#grid
        : grid.major === this.#grid.major &&
          grid.minor === this.#grid.minor &&
          grid.angle === this.#grid.angle;
    if (same) {
      return;
    }
    this.#grid = grid === null ? null : { major: grid.major, minor: grid.minor, angle: grid.angle };
    this.#drawGrid();
    this.#requestRender();
  }

  /**
   * Moves and zooms the view so that it shows the whole scene, in the middle. An empty
   * scene leaves the view as it is; before the element has a size, it waits for one.
   */
  showAll(): void {
    // The bodies of the components, without the width of the pens in the plan.
    const box = bodiesBox(this.#objects.children);
    this.#showAllPending = false;
    if (box.isEmpty()) {
      return;
    }
    this.#region = null;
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
    // No zoom of the user: the plan is drawn at this scale at once.
    this.#cancelPlanRedraw();
    this.#updateCamera();
  }

  /**
   * Moves and zooms the view so that it shows `region` (#584), as wide as the element. It stays
   * so when the element gets another size, or its first one, until the view moves otherwise, e.g.
   * by the wheel. Like every other move it is reported to {@link ViewportOptions.onView}.
   */
  showRegion(region: ViewportRegion): void {
    this.#leaveShown();
    this.#region = { centre: { x: region.centre.x, y: region.centre.y }, width: region.width };
    if (this.#fitRegion()) {
      // No zoom of the user: the plan is drawn at this scale at once.
      this.#cancelPlanRedraw();
      this.#updateCamera();
    }
  }

  /**
   * The region the view shows now (#584): the one of {@link showRegion} as it was given while the
   * view has not moved since; `null` before the element has a size.
   */
  region(): ViewportRegion | null {
    if (this.#width === 0 || this.#height === 0) {
      return null;
    }
    return (
      this.#region ?? { centre: { ...this.#centre }, width: this.#width / this.#pixelsPerMetre }
    );
  }

  /** Moves and zooms the view to its region; `false` without one or before there is a size. */
  #fitRegion(): boolean {
    if (this.#region === null || this.#width === 0 || this.#height === 0) {
      return false;
    }
    this.#centre = { ...this.#region.centre };
    this.#pixelsPerMetre = clampScale(this.#width / this.#region.width);
    return true;
  }

  /** The view goes elsewhere: it neither waits to show all nor keeps its region. */
  #leaveShown(): void {
    this.#showAllPending = false;
    this.#region = null;
  }

  /**
   * Moves the view so that `point` is in its middle, the scale staying (#347), e.g. to show
   * a component a panel names.
   */
  centerOn(point: ProjectPoint): void {
    if (this.#width > 0 && this.#height > 0) {
      this.#region = null;
    }
    this.#centre = { x: point.x, y: point.y };
    this.#updateCamera();
  }

  /**
   * Brings the components `entityIds` into view (#522), also those only the proposal has
   * (see {@link setProposed}): their middle in the middle of the view, which zooms out as far
   * as it takes to show all of them and never in. `places` are points of them to show too,
   * e.g. for one that draws nothing (#347). With nothing of them to show, or before the
   * element has a size, the view stays as it is.
   */
  reveal(entityIds: readonly string[], places: readonly ProjectPoint[] = []): void {
    const wanted = new Set(entityIds);
    const box = bodiesBox(
      [...this.#objects.children, ...this.#proposed.group.children].filter((object) =>
        wanted.has(object.name),
      ),
    );
    for (const { x, y } of places) {
      box.expandByPoint(new Vector3(x, y, 0));
    }
    if (box.isEmpty() || this.#width === 0 || this.#height === 0) {
      return;
    }
    const size = box.getSize(new Vector3());
    const centre = box.getCenter(new Vector3());
    this.#leaveShown();
    this.#pixelsPerMetre = clampScale(
      Math.min(
        this.#pixelsPerMetre,
        SHOW_ALL_FILL * Math.min(this.#width / size.x, this.#height / size.y),
      ),
    );
    // No zoom of the user: the plan is drawn at this scale at once.
    this.#cancelPlanRedraw();
    this.centerOn({ x: centre.x, y: centre.y });
  }

  /** The three.js scene it draws, for tests; see {@link viewportScene}. */
  get scene(): Scene {
    return this.#scene;
  }

  /** What the viewport shows, as plain data. */
  content(): ViewportContent {
    return {
      pixelsPerMetre: this.#pixelsPerMetre,
      centre: this.#centre,
      objectIds: this.#objects.children.map((object) => object.name),
      underlayIds: this.#underlay.children.map((object) => object.name),
      overlays: this.#overlays.children.map((group) => ({
        id: group.name,
        colour: group.userData.colour as string,
        entityIds: group.children.map((object) => object.name),
      })),
      preview: this.#preview.map((shape) =>
        shape.kind === "outlines"
          ? { ...shape, entityIds: this.#shownOf(shape.entityIds).map((object) => object.name) }
          : shape,
      ),
      highlightedIds: this.#objects.children
        .map((object) => object.name)
        .filter((id) => this.#highlighted.has(id)),
      keptPoints: this.#keptPoints,
      proposed: this.#proposed.content(),
      marks: this.#marks.content(),
      comparison: this.#comparisonShapes.content(),
      referenceLines: this.#referenceLines(),
      slabHandles: this.#slabHandles(),
      stairHandles: this.#stairHandles(),
      plan: this.#planContent,
      grid: this.#gridContent,
      pointer: this.#pointer.shape(),
    };
  }

  /**
   * Chooses the pointer drawn over the view (#198): a `crosshair` through the point or an
   * `arrow`; the system pointer is hidden over it. Holds for later scenes too.
   */
  setPointerStyle(style: ViewportPointerStyle): void {
    this.#pointer.setStyle(style);
  }

  /**
   * Shows the Pipette or Spritze instead of the chosen pointer while a click would use it
   * (#199); `null`: the chosen pointer again. The hand of moving the view goes before.
   */
  setPointerTool(tool: ViewportPointerTool | null): void {
    this.#pointer.setTool(tool);
  }

  /**
   * Names the point the pointer sits on, e.g. the point a tool snapped to (#198); `null`:
   * the pointer itself.
   */
  setPointerSnap(point: ProjectPoint | null): void {
    this.#pointer.setSnap(point);
  }

  /** Stops listening, frees the resources of three.js and removes the canvas. */
  dispose(): void {
    live.delete(this.#host);
    this.#listening.abort();
    this.#resizeObserver?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#cancelPlanRedraw();
    this.#clearObjects();
    this.#fillMaterial.dispose();
    this.#outlineMaterial.dispose();
    this.#highlightFillMaterial.dispose();
    this.#highlightOutlineMaterial.dispose();
    this.#clearPreview();
    this.setKeptPoints([]);
    this.#previewMaterial.dispose();
    this.#areaMaterial.dispose();
    this.#guideMaterial.dispose();
    this.#dashedPreviewMaterial.dispose();
    this.#clearGrid();
    this.#gridMajorMaterial.dispose();
    this.#gridMinorMaterial.dispose();
    this.#clearUnderlay();
    this.#clearOverlays();
    this.#underlayFillMaterial.dispose();
    this.#underlayLineMaterial.dispose();
    this.#proposed.dispose();
    this.#marks.dispose();
    this.#comparisonShapes.dispose();
    this.#clearReferenceLines();
    this.#handleMaterial.dispose();
    this.#pickMaterial.dispose();
    this.#highlightPickMaterial.dispose();
    this.#highlightLineMaterial.dispose();
    this.#renderer?.dispose();
    this.#canvas.remove();
    this.#pointer.dispose();
  }

  /**
   * The DOM side of the gestures: turns the events of the pointer, the keys and the wheel
   * into inputs of {@link gestureStep} and does what they intend, see {@link #follow}.
   */
  #listen(): void {
    const host = this.#host;
    const options = { signal: this.#listening.signal };
    const keys = (event: MouseEvent | KeyboardEvent) => ({
      shift: event.shiftKey,
      alt: event.altKey,
      ctrl: event.ctrlKey,
    });
    host.addEventListener(
      "pointerdown",
      (event) =>
        this.#follow(event, {
          kind: "down",
          pointerId: event.pointerId,
          button: event.button,
          x: event.clientX,
          y: event.clientY,
          point: this.#toProject(event),
        }),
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
      (event) =>
        this.#follow(event, {
          kind: "move",
          pointerId: event.pointerId,
          buttons: event.buttons,
          x: event.clientX,
          y: event.clientY,
          point: this.#toProject(event),
          ...keys(event),
        }),
      options,
    );
    const release = (event: PointerEvent) =>
      this.#follow(event, {
        kind: event.type === "pointercancel" ? "cancel" : "up",
        pointerId: event.pointerId,
        point: this.#toProject(event),
        shift: event.shiftKey,
      });
    host.addEventListener("pointerup", release, options);
    host.addEventListener("pointercancel", release, options);
    // The second click of a double click is at the same place on the screen as the first, but
    // the view may have moved between them, e.g. as the infobox comes with the selection of the
    // first (#430): it and the double click take the point of the first, which the user aimed at.
    host.addEventListener(
      "click",
      (event) => {
        const point = this.#toProject(event);
        const second = event.detail === 2 && this.#firstClick !== null;
        this.#secondClick = second;
        if (!second) {
          this.#firstClick = point;
        }
        this.#follow(event, {
          kind: "click",
          button: event.button,
          point: second ? this.#firstClick : point,
          ...keys(event),
        });
      },
      options,
    );
    host.addEventListener(
      "contextmenu",
      (event) => {
        event.preventDefault();
        this.#follow(event, { kind: "contextMenu", point: this.#toProject(event), ...keys(event) });
      },
      options,
    );
    host.addEventListener(
      "dblclick",
      (event) => {
        const point = this.#secondClick ? this.#firstClick : this.#toProject(event);
        this.#secondClick = false;
        this.#follow(event, { kind: "doubleClick", button: event.button, point });
      },
      options,
    );
    host.addEventListener(
      "pointerleave",
      (event) => this.#follow(event, { kind: "leave" }),
      options,
    );
    // Space and the modifiers, wherever the focus is; the gestures know what counts.
    const followKey = (event: KeyboardEvent) =>
      this.#follow(event, {
        kind: "key",
        key: event.key,
        down: event.type === "keydown",
        inField: leavesKeysAlone(event.target),
        ...keys(event),
      });
    window.addEventListener("keydown", followKey, options);
    window.addEventListener("keyup", followKey, options);
    window.addEventListener("blur", (event) => this.#follow(event, { kind: "blur" }), options);
    host.addEventListener(
      "wheel",
      (event) => {
        event.preventDefault();
        this.#follow(event, {
          kind: "wheel",
          delta: event.deltaY,
          unit:
            event.deltaMode === WheelEvent.DOM_DELTA_LINE
              ? "line"
              : event.deltaMode === WheelEvent.DOM_DELTA_PAGE
                ? "page"
                : "pixel",
          viewHeight: this.#height,
        });
      },
      { ...options, passive: false },
    );
  }

  /**
   * Feeds `input`, from `event`, to the gestures and does what they intend, in their order:
   * reports the pointer, picks and drags (with what the hit test finds), moves and zooms the
   * view and shows the pointer.
   */
  #follow(event: Event, input: GestureInput): void {
    const { state, intents } = gestureStep(this.#gestures, input);
    this.#gestures = state;
    // The same pointer goes to `onPointer` and `onPick`, with the scale of the moment.
    const pointers = new Map<GesturePointer, ViewportPointer>();
    const pointerOf = (pointer: GesturePointer): ViewportPointer => {
      const known = pointers.get(pointer);
      if (known !== undefined) {
        return known;
      }
      const full = { ...pointer, pixelsPerMetre: this.#pixelsPerMetre };
      pointers.set(pointer, full);
      return full;
    };
    for (const intent of intents) {
      switch (intent.kind) {
        case "pointerAt":
          this.#pointer.move(intent.point);
          break;
        case "pointerLeft":
          this.#pointer.leave();
          this.#options.onLeave?.();
          break;
        case "pointer":
          this.#options.onPointer?.(pointerOf(intent.pointer));
          break;
        case "hover":
          if (intent.point === null) {
            this.#hover([]);
          } else if (this.#options.onHover !== undefined) {
            this.#hover(this.#hitAt(intent.point).entityIds);
          }
          break;
        case "pick": {
          const hit = this.#hitAt(intent.pointer.point);
          this.#options.onPick?.(
            hit.entityId,
            pointerOf(intent.pointer),
            hit.hotspots,
            hit.entityIds,
          );
          break;
        }
        case "contextPick": {
          const hit = this.#hitAt(intent.pointer.point);
          this.#options.onContextPick?.(
            hit.entityId,
            pointerOf(intent.pointer),
            hit.hotspots,
            hit.entityIds,
          );
          break;
        }
        case "doublePick":
          this.#options.onDoublePick?.(this.#hitAt(intent.point).entityId);
          break;
        case "drag":
          // Once released, with the components its rectangle touches and those it contains.
          this.#options.onDrag?.({
            kind: intent.drag,
            corners: intent.corners,
            shift: intent.shift,
            ...(intent.drag === "end"
              ? this.#inRectangle(intent.corners)
              : { entityIds: [], containedEntityIds: [] }),
          });
          break;
        case "capture":
          this.#host.setPointerCapture?.(intent.pointerId);
          break;
        case "panStart":
          this.#leaveShown();
          this.#host.setPointerCapture?.(intent.pointerId);
          break;
        case "pan":
          // The plan moves with the pointer.
          this.#centre = {
            x: this.#centre.x - intent.dx / this.#pixelsPerMetre,
            y: this.#centre.y + intent.dy / this.#pixelsPerMetre,
          };
          this.#updateCamera();
          break;
        case "zoom":
          // Only the wheel zooms.
          this.#zoomAt(event as WheelEvent, intent.factor);
          break;
        case "hand":
          this.#pointer.setHand(intent.hand);
          break;
        case "preventDefault":
          event.preventDefault();
          break;
      }
    }
  }

  /** Where the project point `point` lies in the element, in px from its top left corner. */
  #toScreen(point: ProjectPoint): { x: number; y: number } {
    if (this.#cameraPending) {
      return {
        x: this.#width / 2 + (point.x - this.#centre.x) * this.#pixelsPerMetre,
        y: this.#height / 2 - (point.y - this.#centre.y) * this.#pixelsPerMetre,
      };
    }
    const device = new Vector3(point.x, point.y, 0).project(this.#camera);
    return { x: ((device.x + 1) / 2) * this.#width, y: ((1 - device.y) / 2) * this.#height };
  }

  /** Zooms by `factor` (above 1: closer) so that the point under the pointer stays. */
  #zoomAt(event: MouseEvent, factor: number): void {
    const point = this.#toProject(event);
    if (point === null) {
      return;
    }
    this.#leaveShown();
    this.#pixelsPerMetre = clampScale(this.#pixelsPerMetre * factor);
    const { x, y } = this.#offset(event);
    this.#centre = {
      x: point.x - (x - this.#width / 2) / this.#pixelsPerMetre,
      y: point.y + (y - this.#height / 2) / this.#pixelsPerMetre,
    };
    this.#zoomed();
  }

  /**
   * After the scale changed by zooming: it is reported and asked for at once, the camera
   * follows at the next frame, and the floor plan is drawn anew once, after the last zoom.
   * Until then its lines are as wide as at the scale before.
   */
  #zoomed(): void {
    this.#reportScale();
    this.#cancelPlanRedraw();
    if (this.#plan !== null) {
      this.#planRedraw = window.setTimeout(() => {
        this.#planRedraw = 0;
        if (this.#planScale !== this.#pixelsPerMetre) {
          this.#drawPlan();
        }
      }, ZOOM_REDRAW_MILLISECONDS);
    }
    this.#cameraPending = true;
    this.#requestFrame();
  }

  #cancelPlanRedraw(): void {
    window.clearTimeout(this.#planRedraw);
    this.#planRedraw = 0;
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

  /**
   * The project point under the pointer of `event`, through the camera that draws; while it
   * has not followed a zoom yet, from the view as it is now.
   */
  #toProject(event: MouseEvent): ProjectPoint | null {
    const device = this.#deviceCoordinates(event);
    if (device === null) {
      return null;
    }
    if (this.#cameraPending) {
      return {
        x: this.#centre.x + (device.x * this.#width) / 2 / this.#pixelsPerMetre,
        y: this.#centre.y + (device.y * this.#height) / 2 / this.#pixelsPerMetre,
      };
    }
    const point = new Vector3(device.x, device.y, 0).unproject(this.#camera);
    return { x: point.x, y: point.y };
  }

  /**
   * What a click at `point` hits: the topmost component, or none, every hotspot there and all
   * components there, see {@link hitTest}; of the walls, slabs and stairs only those
   * with a display mesh.
   */
  #hitAt(point: ProjectPoint): Hit {
    const shapes = {
      walls: this.#shownWalls(),
      slabs: this.#shownSlabs(),
      stairs: this.#shownStairs(),
      bodies: this.#bodies,
    };
    return hitTest(shapes, point, this.#pixelsPerMetre);
  }

  /** The slabs of the scene that are shown; one without shows nothing to hit. */
  #shownSlabs(): ViewportSlab[] {
    const shown = new Set(this.#objects.children.map((object) => object.name));
    return this.#slabs.filter((slab) => shown.has(slab.entityId));
  }

  /** The stairs of the scene that are shown; one without shows nothing to hit. */
  #shownStairs(): HitStair[] {
    const shown = new Set(this.#objects.children.map((object) => object.name));
    return this.#stairs.filter((stair) => shown.has(stair.entityId));
  }

  /** Reports `entityIds` to {@link ViewportOptions.onHover} if they are other than before. */
  #hover(entityIds: readonly string[]): void {
    const before = this.#hovered;
    if (before.length === entityIds.length && before.every((id, i) => id === entityIds[i])) {
      return;
    }
    this.#hovered = entityIds;
    this.#options.onHover?.(entityIds);
  }

  /** The walls of the scene that have a display mesh; one without shows nothing to hit. */
  #shownWalls(): ViewportWall[] {
    const shown = new Set(this.#objects.children.map((object) => object.name));
    return this.#walls.filter((wall) => shown.has(wall.entityId));
  }

  /**
   * The IDs of the components whose display mesh the rectangle `corners` touches in the plan
   * and of those it contains completely, see {@link hitInRectangle}, in the order of the scene.
   */
  #inRectangle(corners: readonly [ProjectPoint, ProjectPoint]): {
    entityIds: string[];
    containedEntityIds: string[];
  } {
    const { entityIds, containedEntityIds } = hitInRectangle(this.#bodies, corners);
    // The bodies come in the order drawn, the components in that of their objects: in the
    // floor plan those with cut polygons before the others.
    const inScene = (ids: readonly string[]) =>
      this.#objects.children.map((object) => object.name).filter((id) => ids.includes(id));
    return { entityIds: inScene(entityIds), containedEntityIds: inScene(containedEntityIds) };
  }

  #resize(): void {
    const width = this.#host.clientWidth;
    const height = this.#host.clientHeight;
    if (width === this.#width && height === this.#height) {
      return;
    }
    const before = this.#pixelsPerMetre;
    this.#width = width;
    this.#height = height;
    this.#renderer?.setSize(width, height, false);
    if (this.#showAllPending) {
      this.showAll();
    } else if (this.#fitRegion() && this.#pixelsPerMetre !== before) {
      // As after a zoom, the plan is drawn anew once, after the last size, e.g. while the edge of
      // a panel is dragged.
      this.#zoomed();
      this.#updateCamera();
    } else {
      this.#updateCamera();
    }
  }

  /** Points the camera at what the view shows: straight down, x right, y up. */
  #updateCamera(): void {
    this.#cameraPending = false;
    const camera = this.#camera;
    // The dashes are measured along the line in metres: so many px at this zoom.
    this.#dashedPreviewMaterial.dashSize = DASH_PIXELS / this.#pixelsPerMetre;
    this.#dashedPreviewMaterial.gapSize = GAP_PIXELS / this.#pixelsPerMetre;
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
    // The grid covers the visible area only, so it follows every move.
    this.#drawGrid();
    if (this.#plan !== null && this.#planRedraw === 0 && this.#planScale !== this.#pixelsPerMetre) {
      this.#drawPlan();
    } else if (this.#preview.some((shape) => isScreenBound(shape.kind))) {
      this.#drawPreview();
    }
    this.#drawKeptPoints();
    this.#pointer.draw();
    this.#reportScale();
    this.#reportView();
    this.#requestRender();
  }

  /** What the view shows now. */
  #view(): ViewportCamera {
    return { centre: { ...this.#centre }, pixelsPerMetre: this.#pixelsPerMetre };
  }

  /** Reports the view to {@link ViewportOptions.onView} if it changed since last time. */
  #reportView(): void {
    const before = this.#reportedView;
    if (
      before !== null &&
      before.pixelsPerMetre === this.#pixelsPerMetre &&
      before.centre.x === this.#centre.x &&
      before.centre.y === this.#centre.y
    ) {
      return;
    }
    this.#reportedView = this.#view();
    this.#options.onView?.(this.#view());
  }

  /** Reports the scale to {@link ViewportOptions.onScale} if it changed since last time. */
  #reportScale(): void {
    if (this.#reportedScale !== this.#pixelsPerMetre) {
      this.#reportedScale = this.#pixelsPerMetre;
      this.#options.onScale?.(this.#pixelsPerMetre);
    }
  }

  /** Draws once at the next frame, if there is a renderer. */
  #requestRender(): void {
    if (this.#renderer !== null) {
      this.#requestFrame();
    }
  }

  /** At the next frame, once: moves a pending camera, then draws. */
  #requestFrame(): void {
    if (this.#frame !== 0) {
      return;
    }
    this.#frame = requestAnimationFrame(() => {
      // The camera first: what it asks to draw is drawn now.
      if (this.#cameraPending) {
        this.#updateCamera();
      }
      this.#frame = 0;
      this.#renderer?.render(this.#scene, this.#camera);
    });
  }

  /** Gives every component the materials for highlighted or not. */
  #applyHighlight(): void {
    for (const object of this.#objects.children) {
      const highlighted = this.#highlighted.has(object.name);
      for (const part of object.children) {
        const role: PlanRole | undefined = part.userData.role;
        if (role === "pick" && part instanceof Mesh) {
          part.material = highlighted ? this.#highlightPickMaterial : this.#pickMaterial;
          part.renderOrder = part.userData.order + (highlighted ? HIGHLIGHTED_ORDER : 0);
        } else if (role === "line" && part instanceof Mesh) {
          part.material = highlighted ? this.#highlightLineMaterial : part.userData.material;
          part.renderOrder = part.userData.order + (highlighted ? HIGHLIGHTED_ORDER : 0);
        } else if (role !== undefined) {
          // Fills and hatch lines keep their pens.
        } else if (part instanceof Mesh) {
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
          if (part.userData.material?.userData.owned === true) {
            part.userData.material.dispose();
          }
        }
      }
    }
    this.#objects.clear();
    this.#bodies = [];
  }

  /**
   * Draws the floor plan of the scene at the current zoom, instead of the objects before:
   * per component the fills and hatch lines of its cut polygons, its outlines in their pens
   * (its lines instead where the scene has `lines`, dashed in their Line Types) and, under
   * each outline, the area a click hits. Pens and lengths bound to paper hold at the paper
   * scale (#193); only the smallest line width (1 px, and every line with thin lines)
   * depends on the zoom, so it draws again when the zoom changes.
   */
  #drawPlan(): void {
    // Drawn now, at the scale of the moment: a redraw still waiting after a zoom is moot.
    this.#cancelPlanRedraw();
    const plan = this.#plan;
    if (plan === null) {
      return;
    }
    this.#clearObjects();
    const pixelsPerMetre = this.#pixelsPerMetre;
    const paperScale = this.#paperScale;
    this.#planScale = pixelsPerMetre;
    const pens = new Map(plan.pens.map((pen) => [pen.number, pen]));
    const patterns = new Map(plan.hatchPatterns.map((pattern) => [pattern.id, pattern]));
    const lineTypes = new Map(plan.lineTypes.map((lineType) => [lineType.id, lineType]));
    const colourOf = (pen: number) => pens.get(pen)?.color ?? this.#penFallbackColour;
    // A colour of its own, from „Umbau“ (#327), the Umbau-Filter (#587) or an Override-Regel
    // (#590), goes before that of its pens, and a fill of its own before its hatch.
    const appearances = new Map(plan.appearances.map((of) => [of.entityId, of]));
    // In the Compare Mode (#386) the colour of a component is that of what was done to it.
    const comparison = this.#comparison;
    const compared = new Map(comparison?.marks.map(({ entityId, change }) => [entityId, change]));
    const colourOfEntity = (entityId: string, pen: number) => {
      if (comparison !== null) {
        const change = compared.get(entityId);
        // Not overlaid, a changed component is violet in its new state alone (#394).
        return change === "changed" && !comparison.changedAsOverlay
          ? comparison.colours.changed
          : change === "added" || change === "changed"
            ? comparison.colours.added
            : comparison.colours.unchanged;
      }
      return appearances.get(entityId)?.color ?? colourOf(pen);
    };
    // One width for every line: that of its pen, with thin lines 1 px.
    const widthOf = (pen: number) =>
      this.#lineWeight === "thin"
        ? 1 / pixelsPerMetre
        : penWidth(pens.get(pen)?.width ?? 0, paperScale, pixelsPerMetre);
    const byId = new Map<string, Group>();
    const objectOf = (entityId: string): Group => {
      let object = byId.get(entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        byId.set(entityId, object);
        this.#objects.add(object);
      }
      return object;
    };

    const areas: ViewportPlanArea[] = [];
    for (const polygon of plan.cutPolygons) {
      // The dot at the Antritt of a stair (#606) is no cut area: it keeps the colour of its pen.
      const isSymbol = polygon.hatchPatternId === SOLID_FILL;
      const fill = isSymbol ? null : (appearances.get(polygon.entityId)?.fill ?? null);
      if (fill !== null) {
        const foreground =
          comparison === null ? fill : colourOfEntity(polygon.entityId, polygon.foregroundPen);
        objectOf(polygon.entityId).add(
          planPart(new Mesh(shapeOf(polygon.points), planMaterial(foreground, 1)), "fill", 0.25),
        );
        areas.push({
          entityId: polygon.entityId,
          hatchPatternId: polygon.hatchPatternId,
          background: null,
          foreground,
          opacity: 1,
          spacings: [],
          segments: 0,
          width: null,
          hatchLines: [],
        });
        continue;
      }
      const pattern = patterns.get(polygon.hatchPatternId);
      if (pattern === undefined) {
        continue;
      }
      const object = objectOf(polygon.entityId);
      const background = polygon.backgroundPen === null ? null : colourOf(polygon.backgroundPen);
      if (background !== null) {
        object.add(
          planPart(new Mesh(shapeOf(polygon.points), planMaterial(background, 1)), "fill", 0),
        );
      }
      const foreground = colourOfEntity(polygon.entityId, polygon.foregroundPen);
      const opacity = pattern.opacity / 100;
      const spacings: number[] = [];
      const segments: PlanSegment[] = [];
      if (pattern.kind === "solid") {
        object.add(
          planPart(
            new Mesh(shapeOf(polygon.points), planMaterial(foreground, opacity)),
            "fill",
            0.25,
          ),
        );
      } else {
        for (const family of pattern.lines) {
          const spacing = hatchLength(family.spacing, pattern.scale, paperScale);
          spacings.push(spacing);
          // Always true, also with lines closer than a pixel (#182).
          const offset = hatchLength(family.offset, pattern.scale, paperScale);
          segments.push(
            ...hatchSegments(
              polygon.points,
              family.angle,
              spacing,
              offset,
              polygon.hatchOrientation,
            ),
          );
        }
        if (segments.length > 0) {
          const stroke = strokeOf(segments, widthOf(polygon.foregroundPen));
          object.add(planPart(new Mesh(stroke, planMaterial(foreground, opacity)), "fill", 0.25));
        }
      }
      areas.push({
        entityId: polygon.entityId,
        hatchPatternId: pattern.id,
        background,
        foreground,
        opacity,
        spacings,
        segments: segments.length,
        width: pattern.kind === "solid" ? null : widthOf(polygon.foregroundPen),
        hatchLines: segments,
      });
    }

    const lines: ViewportPlanLine[] = [];
    // A line of a component, its pieces `segments` drawn in the pen `pen`, dashed in the
    // Line Type `lineType` if it has one in the scene.
    const drawLine = (
      entityId: string,
      segments: readonly PlanSegment[],
      pen: number,
      kind: ViewportPlanLine["kind"],
      lineType: string | null = null,
    ) => {
      const color = colourOfEntity(entityId, pen);
      const width = widthOf(pen);
      const type = lineType === null ? undefined : lineTypes.get(lineType);
      const dashes =
        type?.kind === "dashed"
          ? type.dashes.map(({ dash, gap }) => ({
              dash: dashLength(dash, type.scale, paperScale),
              gap: dashLength(gap, type.scale, paperScale),
            }))
          : undefined;
      const pieces =
        dashes === undefined
          ? segments
          : dashSegments(segments, dashes.flatMap(({ dash, gap }) => [dash, gap]));
      const stroke = strokeOf(pieces, width);
      objectOf(entityId).add(planPart(new Mesh(stroke, planMaterial(color, 1)), "line", 0.75));
      lines.push(
        dashes === undefined
          ? { entityId, kind, color, width }
          : { entityId, kind, color, width, dashes, pieces: pieces.length },
      );
    };
    for (const outline of plan.outlines) {
      const object = objectOf(outline.entityId);
      const pick = planPart(new Mesh(shapeOf(outline.points), this.#pickMaterial), "pick", 0.5);
      this.#bodies.push({ kind: "polygon", entityId: outline.entityId, points: outline.points });
      // The outline as thin lines, not drawn: what the preview moves.
      const hairline = new LineSegments(
        new BufferGeometry().setFromPoints(
          edges(outline.points).flatMap((segment) => segment.map(([x, y]) => new Vector3(x, y, 0))),
        ),
        this.#outlineMaterial,
      );
      hairline.visible = false;
      object.add(pick, planPart(hairline, "outline", 0.75));
      if (plan.lines === null) {
        drawLine(outline.entityId, edges(outline.points), outline.pen, outline.kind);
      }
    }
    for (const line of plan.lines ?? []) {
      drawLine(
        line.entityId,
        polylineSegments(line.points),
        line.pen,
        line.kind,
        line.lineType ?? null,
      );
    }
    this.#planContent = { areas, lines };

    this.#applyHighlight();
    this.#drawReferenceLines();
    // Outlines in the preview follow the new objects.
    this.#drawPreview();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Draws the lines of {@link setGrid} across the visible area at the current zoom, instead
   * of those before, under everything else (render order −1).
   */
  #drawGrid(): void {
    this.#clearGrid();
    const grid = this.#grid;
    if (grid === null) {
      this.#gridContent = null;
      return;
    }
    const halfWidth = this.#width / 2 / this.#pixelsPerMetre;
    const halfHeight = this.#height / 2 / this.#pixelsPerMetre;
    const { x, y } = this.#centre;
    const area: PlanSegment[0][] =
      halfWidth > 0 && halfHeight > 0
        ? [
            [x - halfWidth, y - halfHeight],
            [x + halfWidth, y - halfHeight],
            [x + halfWidth, y + halfHeight],
            [x - halfWidth, y + halfHeight],
          ]
        : [];
    const { major, minor } = gridSegments(grid, area, this.#pixelsPerMetre);
    const draw = (segments: readonly PlanSegment[], material: LineBasicMaterial, order: number) => {
      if (segments.length === 0) {
        return;
      }
      const lines = new LineSegments(
        new BufferGeometry().setFromPoints(
          segments.flatMap((segment) => segment.map(([px, py]) => new Vector3(px, py, 0))),
        ),
        material,
      );
      lines.renderOrder = order;
      this.#gridShapes.add(lines);
    };
    draw(minor, this.#gridMinorMaterial, -2);
    draw(major, this.#gridMajorMaterial, -1);
    this.#gridShapes.updateMatrixWorld();
    const lineOf = ([[startX, startY], [endX, endY]]: PlanSegment): ViewportGridLine => [
      { x: startX, y: startY },
      { x: endX, y: endY },
    ];
    this.#gridContent = { major: major.map(lineOf), minor: minor.map(lineOf) };
  }

  #clearOverlays(): void {
    for (const group of this.#overlays.children) {
      (group.userData.material as LineBasicMaterial).dispose();
      for (const object of group.children) {
        for (const part of object.children) {
          if (part instanceof LineSegments) {
            part.geometry.dispose();
          }
        }
      }
    }
    this.#overlays.clear();
  }

  /** A colour of the page: a CSS variable `var(--x)` as the host has it, else the colour itself. */
  #cssColour(value: string): Color {
    const variable = /^var\((--[\w-]+)\)$/.exec(value)?.[1];
    const resolved =
      variable === undefined ? value : getComputedStyle(this.#host).getPropertyValue(variable).trim();
    return new Color(resolved === "" ? "#86868b" : resolved);
  }

  #clearUnderlay(): void {
    for (const object of this.#underlay.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
        }
      }
    }
    this.#underlay.clear();
  }

  #clearGrid(): void {
    for (const lines of this.#gridShapes.children) {
      if (lines instanceof LineSegments) {
        lines.geometry.dispose();
      }
    }
    this.#gridShapes.clear();
  }

  /** Draws the shapes of {@link setPreview} with the components of the scene. */
  #drawPreview(): void {
    this.#clearPreview();
    const context: PreviewContext = {
      group: this.#previewShapes,
      material: this.#previewMaterial,
      dashedMaterial: this.#dashedPreviewMaterial,
      areaMaterial: this.#areaMaterial,
      guideMaterial: this.#guideMaterial,
      pixelsPerMetre: this.#pixelsPerMetre,
      width: this.#width,
      height: this.#height,
      centre: this.#centre,
      shownOf: (ids) => this.#shownOf(ids),
      addLabel: (className, text, point, left, top, tooltip) =>
        this.#addLabel(className, text, point, left, top, tooltip),
    };
    for (const shape of this.#preview) {
      drawPreviewShape(shape, context);
    }
  }

  /**
   * Puts the text `text` as an element of the class `className` over the canvas, its top
   * left corner `left` and `top` px on the screen from `point`.
   */
  #addLabel(
    className: string,
    text: string,
    point: ProjectPoint,
    left: number,
    top: number,
    tooltip?: string,
  ): void {
    const label = document.createElement("div");
    label.className = className;
    label.textContent = text;
    if (tooltip !== undefined) {
      label.title = tooltip;
    }
    // In px from the top left corner of the element.
    const { x, y } = point;
    label.style.left = `${this.#width / 2 + (x - this.#centre.x) * this.#pixelsPerMetre + left}px`;
    label.style.top = `${this.#height / 2 - (y - this.#centre.y) * this.#pixelsPerMetre + top}px`;
    this.#host.append(label);
    this.#labels.push(label);
  }

  /** Places the rings of {@link setKeptPoints}; `Viewport.css` draws them. */
  #drawKeptPoints(): void {
    for (const ring of this.#keptRings) {
      ring.remove();
    }
    this.#keptRings = this.#keptPoints.map(({ x, y }) => {
      const ring = document.createElement("div");
      ring.className = "viewport-kept-point";
      const left = this.#width / 2 + (x - this.#centre.x) * this.#pixelsPerMetre;
      const top = this.#height / 2 - (y - this.#centre.y) * this.#pixelsPerMetre;
      ring.style.left = `${left - KEPT_POINT_PIXELS / 2}px`;
      ring.style.top = `${top - KEPT_POINT_PIXELS / 2}px`;
      this.#host.append(ring);
      return ring;
    });
  }

  /** The reference lines of the highlighted walls that have a display mesh. */
  #referenceLines(): ViewportReferenceLine[] {
    return this.#shownWalls()
      .filter((wall) => this.#highlighted.has(wall.entityId))
      .map((wall): ViewportReferenceLine => {
        const [start, end] = wall.axis.map(([x, y]) => ({ x, y }));
        return axisArc(wall) === null
          ? { entityId: wall.entityId, ends: [start, end] }
          : { entityId: wall.entityId, ends: [start, end], points: referenceLinePoints(wall) };
      });
  }

  /** Draws the reference lines of the highlighted walls, with their handles, over the scene. */
  #drawReferenceLines(): void {
    this.#clearReferenceLines();
    for (const { ends, points } of this.#referenceLines()) {
      const toVectors = (line: readonly ProjectPoint[]) =>
        line.map((point) => new Vector3(point.x, point.y, 0));
      const handles = new BufferGeometry().setFromPoints(toVectors(ends));
      // On an arc the line runs through its points; the handles stay at the ends.
      const line =
        points === undefined ? handles : new BufferGeometry().setFromPoints(toVectors(points));
      this.#referenceShapes.add(
        overScene(new Line(line, this.#previewMaterial)),
        overScene(new Points(handles, this.#handleMaterial)),
      );
    }
    for (const { points } of [...this.#slabHandles(), ...this.#stairHandles()]) {
      const handles = new BufferGeometry().setFromPoints(
        points.map((point) => new Vector3(point.x, point.y, 0)),
      );
      this.#referenceShapes.add(overScene(new Points(handles, this.#handleMaterial)));
    }
  }

  /**
   * The handles of the highlighted slabs that have a display mesh (#309): the points of the
   * outline, then of the cut-outs.
   */
  #slabHandles(): { entityId: string; points: ProjectPoint[] }[] {
    return this.#shownSlabs()
      .filter((slab) => this.#highlighted.has(slab.entityId))
      .map((slab) => ({
        entityId: slab.entityId,
        points: [slab.outline, ...(slab.cutouts ?? [])].flatMap((ring) =>
          ring.map(({ point: [x, y] }) => ({ x, y })),
        ),
      }));
  }

  /** The handles of the highlighted stairs that have a display mesh (#610): the line's points. */
  #stairHandles(): { entityId: string; points: ProjectPoint[] }[] {
    return this.#shownStairs()
      .filter((stair) => this.#highlighted.has(stair.entityId))
      .map(({ entityId, walkingLine }) => ({
        entityId,
        points: walkingLine.map(([x, y]) => ({ x, y })),
      }));
  }

  #clearReferenceLines(): void {
    // Line and handles share their geometry, but on an arc; disposing twice does no harm.
    for (const shape of this.#referenceShapes.children) {
      if (shape instanceof Line || shape instanceof Points) {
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
      if (shape instanceof Line || shape instanceof Mesh) {
        shape.geometry.dispose();
      }
    }
    this.#previewShapes.clear();
    for (const label of this.#labels) {
      label.remove();
    }
    this.#labels = [];
  }
}

/**
 * What a part of a component in the floor plan is: a fill or the hatch lines of a cut area
 * (`"fill"`), the area a click hits (`"pick"`), an outline in its pen (`"line"`) or the
 * outline as thin lines, not drawn, which the preview moves (`"outline"`).
 */
type PlanRole = "fill" | "pick" | "line" | "outline";

/** `part` as a part of the floor plan in the role `role`, drawn in the order `order`. */
function planPart<T extends Mesh | LineSegments>(part: T, role: PlanRole, order: number): T {
  part.userData.role = role;
  // The material and the render order when not highlighted.
  part.userData.material = part.material;
  part.userData.order = order;
  part.renderOrder = order;
  return part;
}

/**
 * A material of the floor plan in `colour` with `opacity` (0 to 1). All parts lie in one
 * plane, so they are drawn without the depth test in the order of their parts.
 */
function planMaterial(colour: string, opacity: number): MeshBasicMaterial {
  const material = new MeshBasicMaterial({
    color: new Color(colour),
    opacity,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    side: DoubleSide,
  });
  // Belongs to its part and goes with it.
  material.userData.owned = true;
  return material;
}


/**
 * The pieces `segments` drawn `width` wide in the plane z = 0: a rectangle per piece,
 * lengthened by half the width at both ends, so that the pieces of an outline meet at its
 * corners.
 */
function strokeOf(segments: readonly PlanSegment[], width: number): BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  const half = width / 2;
  for (const [[startX, startY], [endX, endY]] of segments) {
    const length = Math.hypot(endX - startX, endY - startY);
    if (length === 0) {
      continue;
    }
    const [alongX, alongY] = [((endX - startX) / length) * half, ((endY - startY) / length) * half];
    const [acrossX, acrossY] = [-alongY, alongX];
    const first = positions.length / 3;
    positions.push(
      startX - alongX - acrossX,
      startY - alongY - acrossY,
      0,
      endX + alongX - acrossX,
      endY + alongY - acrossY,
      0,
      endX + alongX + acrossX,
      endY + alongY + acrossY,
      0,
      startX - alongX + acrossX,
      startY - alongY + acrossY,
      0,
    );
    indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  return geometry;
}



/** The renderer `choice` asks for; without a choice WebGL 2 where the browser has it. */
export function createRenderer(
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

/** What a click can hit of a stair, with the text of what it was made of. */
interface RememberedStair extends HitStair {
  readonly madeOf: string;
}

/**
 * What a click can hit of `stair` (#610); one without a layout has no edges. `before`, that of the
 * scene before, stays where the stair is as it was, for each change of the project brings a new
 * scene and the layout of a wound stair takes up to half a millisecond.
 */
function hitStair(
  { entityId, walkingLine, shape }: ViewportStair,
  before: RememberedStair | undefined,
): RememberedStair {
  const madeOf = JSON.stringify([walkingLine, shape]);
  if (before?.madeOf === madeOf) {
    return before;
  }
  const layout = stairLayout({ ...shape, walkingLine });
  return {
    entityId,
    madeOf,
    walkingLine: structuredClone(walkingLine),
    edges: layout instanceof StairLayoutError ? [] : stairEdges(layout),
    bends: shape.form !== "spiral",
  };
}

function clampScale(pixelsPerMetre: number): number {
  return Math.min(MAX_PIXELS_PER_METRE, Math.max(MIN_PIXELS_PER_METRE, pixelsPerMetre));
}

/** The box around the bodies of the components `objects`, without the pens of the plan. */
function bodiesBox(objects: readonly Object3D[]): Box3 {
  const box = new Box3();
  for (const object of objects) {
    for (const part of object.children) {
      if ((part.userData.role ?? "pick") === "pick") {
        box.expandByObject(part);
      }
    }
  }
  return box;
}
