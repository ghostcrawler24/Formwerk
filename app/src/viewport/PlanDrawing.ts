import { Group, OrthographicCamera, Scene } from "three";

import { DrawCount } from "./DrawCount";
import { OutlineMaterials, PenUniforms, PlanOrigin } from "./plan2d";
import { PlanOutlines } from "./PlanOutlines";
import { PlanRenderer } from "./PlanRenderer";
import { PlanShapes } from "./PlanShapes";
import type { ViewportKeep, ViewportOptions } from "./ViewportTypes";

/** The underlay is drawn after the grid (−2, −1) and before the scene (0 and up). */
const UNDERLAY_ORDER = -0.5;
/** The overlaid branches (#392) are drawn over the underlay, still before the scene. */
const OVERLAY_ORDER = -0.4;
/**
 * What a proposal, a merge and a comparison draw lies over the scene with its highlight (up to
 * 1.75) and below the preview of a tool, the reference lines and their handles (from 2 on).
 */
const OVER_SCENE_ORDER = 1.9;

/** The colours of the page a drawing is made with. */
export type DrawingColours = ConstructorParameters<typeof PlanShapes>[2];

/**
 * What a floor plan draws, with its buffers and materials, apart from the element it is shown in
 * (#665): it belongs to the open view and outlives the {@link Viewport} on it, see
 * {@link takeDrawing}. What the user does in a view, its zoom and its selection are not part of it.
 */
export class PlanDrawing {
  readonly scene = new Scene();
  readonly camera = new OrthographicCamera();
  /** The floor plan's cut of the scene. */
  readonly plan: PlanShapes;
  /** Everything drawn by its outlines beside the scene, by its source. */
  readonly sources: Readonly<
    Record<"underlay" | "overlays" | "proposed" | "marks" | "comparison", PlanOutlines>
  >;
  /** What the viewport on it draws itself, and removes again when it goes. */
  readonly grid = new Group();
  readonly referenceLines = new Group();
  readonly preview = new Group();
  /** See {@link ViewportOptions.planGeometryOf}, of the viewport on it. */
  planGeometryOf: ViewportOptions["planGeometryOf"];
  /** The draw calls of its last frame; `null` before and without WebGL. */
  calls: number | null = null;
  readonly #colours: DrawingColours;
  /** The materials of all that is drawn by its outlines beside the scene. */
  readonly #outlineMaterials: OutlineMaterials;
  #renderer: PlanRenderer | null = null;
  #drawCount: DrawCount | undefined;

  constructor(colours: DrawingColours) {
    this.#colours = colours;
    const planGeometryOf = (key: string) => this.planGeometryOf?.(key);
    const origin = new PlanOrigin();
    const pens = new PenUniforms();
    this.plan = new PlanShapes({ origin, pens }, planGeometryOf, colours);
    this.#outlineMaterials = new OutlineMaterials(pens);
    const shared = { origin, materials: this.#outlineMaterials, planGeometryOf };
    this.sources = {
      underlay: new PlanOutlines({ name: "underlay", order: UNDERLAY_ORDER }, shared),
      overlays: new PlanOutlines({ name: "overlays", order: OVERLAY_ORDER }, shared),
      proposed: new PlanOutlines({ name: "proposed", order: OVER_SCENE_ORDER }, shared),
      marks: new PlanOutlines({ name: "marks", order: OVER_SCENE_ORDER }, shared),
      comparison: new PlanOutlines({ name: "comparison", order: OVER_SCENE_ORDER }, shared),
    };
    this.preview.name = "preview";
    this.referenceLines.name = "referenceLines";
    this.scene.add(
      this.grid,
      this.sources.underlay.group,
      this.sources.overlays.group,
      this.plan.buffers,
      this.sources.proposed.group,
      this.sources.marks.group,
      this.sources.comparison.group,
      this.referenceLines,
      this.preview,
    );
  }

  /** Whether it was made with `colours`. */
  isIn(colours: DrawingColours): boolean {
    return (Object.keys(colours) as (keyof DrawingColours)[]).every(
      (name) => colours[name] === this.#colours[name],
    );
  }

  /** What draws it, held until it goes; `null` without WebGL. */
  rendererFor(choice: ViewportOptions["renderer"]): PlanRenderer | null {
    this.#renderer ??= PlanRenderer.hold(choice);
    return this.#renderer;
  }

  /** Counts what it draws and builds, from the first time it is asked for. */
  get drawCount(): DrawCount {
    this.#drawCount ??= new DrawCount(this.scene, this.camera, () => this.calls, {
      storey: [this.plan.buffers],
      grid: [this.grid],
      underlay: [this.sources.underlay.group],
      overlays: [this.sources.overlays.group],
      proposed: [this.sources.proposed.group],
      marks: [this.sources.marks.group],
      comparison: [this.sources.comparison.group],
      referenceLines: [this.referenceLines],
      preview: [this.preview],
    });
    return this.#drawCount;
  }

  /** Counts what is new, once somebody asked for {@link drawCount}. */
  look(): void {
    this.#drawCount?.look();
  }

  /** Leaves the view: only the buffers of the plan and of what lies beside it stay. */
  rest(): void {
    Object.values(this.sources).forEach((source) => source.show([]));
    this.plan.setHighlighted(new Set());
  }

  /** Frees all it draws. */
  dispose(): void {
    Object.values(this.sources).forEach((source) => source.clear());
    this.#outlineMaterials.dispose();
    this.plan.dispose();
    this.#renderer?.release();
    this.#renderer = null;
  }
}

/** The drawings no viewport shows now, by what they are kept for and their name there. */
const kept = new WeakMap<AbortSignal, Map<string, PlanDrawing>>();

/** The drawing `keep` names, as the last viewport on it left it, otherwise a new one. */
export function takeDrawing(
  { until = null, as: name = "" }: Partial<ViewportKeep> = {},
  colours: DrawingColours,
): PlanDrawing {
  const drawings = until === null ? undefined : kept.get(until);
  const drawing = drawings?.get(name);
  drawings?.delete(name);
  if (drawing?.isIn(colours)) {
    return drawing;
  }
  drawing?.dispose();
  return new PlanDrawing(colours);
}

/** Keeps `drawing`, which its viewport leaves, as `keep` says, otherwise frees it. */
export function giveDrawing(
  { until = null, as: name = "" }: Partial<ViewportKeep> = {},
  drawing: PlanDrawing,
): void {
  if (until === null || until.aborted) {
    drawing.dispose();
    return;
  }
  const drawings = kept.get(until) ?? keepUntil(until);
  // Of two viewports with the same name at once, the one that goes last stays.
  drawings.get(name)?.dispose();
  drawing.rest();
  drawings.set(name, drawing);
}

/** Room for the drawings kept until `until`, which are freed then. */
function keepUntil(until: AbortSignal): Map<string, PlanDrawing> {
  const drawings = new Map<string, PlanDrawing>();
  kept.set(until, drawings);
  const free = () => {
    drawings.forEach((drawing) => drawing.dispose());
    drawings.clear();
  };
  until.addEventListener("abort", free, { once: true });
  return drawings;
}
