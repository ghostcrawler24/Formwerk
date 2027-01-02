import { useImperativeHandle, useLayoutEffect, useRef, type Ref } from "react";

import { DEFAULT_PAPER_SCALE } from "./PlanGeometry";
import type { ViewportComparison } from "./Comparison";
import type { ViewportMarks } from "./Marks";
import type { ViewportPlanProposal } from "./Proposed";
import { Viewport } from "./Viewport";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportCamera,
  ViewportDrag,
  ViewportGrid,
  ViewportHotspot,
  ViewportKeep,
  ViewportLineWeight,
  ViewportPointer,
  ViewportPointerStyle,
  ViewportPointerTool,
  ViewportOverlay,
  ViewportPlanTriangles,
  ViewportRegion,
  ViewportReveal,
  ViewportScene,
  ViewportUnderlay,
} from "./ViewportTypes";
import "./Viewport.css";

/** What a caller asks the viewport of a {@link ViewportView} for, through its `ref` (#584). */
export interface ViewportHandle {
  /** See {@link Viewport.region}. */
  readonly region: () => ViewportRegion | null;
  /** See {@link Viewport.showRegion}. */
  readonly showRegion: (region: ViewportRegion) => void;
}

export interface ViewportViewProps {
  ref?: Ref<ViewportHandle>;
  /** Names the view for screen readers, e.g. „Grundriss Erdgeschoss“. */
  label: string;
  scene: ViewportScene;
  /**
   * Whether `scene` is not drawn yet (#667): the first one that is shows all. Without it, it is.
   */
  pending?: boolean;
  /** See {@link ViewportOptions.planGeometryOf}. */
  planGeometryOf: (geometryKey: string) => ViewportPlanTriangles | undefined;
  /** See {@link ViewportOptions.keep}; without it, nothing stays once the view is gone. */
  keep?: ViewportKeep;
  /**
   * Shown pale under the scene, e.g. the scene of the Storey below, which nothing can hit
   * (see {@link Viewport.setUnderlay}); without it, none.
   */
  underlay?: ViewportUnderlay | null;
  /**
   * Model Branches laid over the scene as thin lines in their colours, under the components,
   * which nothing can hit (see {@link Viewport.setOverlays}, #392); without it, none.
   */
  overlays?: readonly ViewportOverlay[];
  /**
   * The shapes of the preview, e.g. a line, a rectangle or moved outlines; without it, none.
   */
  preview?: readonly PreviewShape[];
  /** The kept points of the track, each shown with a ring; without it, none. */
  keptPoints?: readonly ProjectPoint[];
  /** The IDs of the components to draw highlighted, e.g. the selection; without it, none. */
  highlighted?: ReadonlySet<string>;
  /** See {@link Viewport.setLineWeight}; without it, the pens' widths. */
  lineWeight?: ViewportLineWeight;
  /** See {@link Viewport.setPaperScale}; without it, 1:100. */
  paperScale?: number;
  /** See {@link Viewport.setGrid}; without it, no grid. */
  grid?: ViewportGrid | null;
  /** See {@link Viewport.setPointerStyle}; without it, the crosshair. */
  pointerStyle?: ViewportPointerStyle;
  /** See {@link Viewport.setPointerTool}; without it, the chosen pointer. */
  pointerTool?: ViewportPointerTool | null;
  /** See {@link Viewport.setPointerSnap}; without it, the pointer itself. */
  pointerSnap?: ProjectPoint | null;
  /** See {@link ViewportOptions.onPick}. */
  onPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
    entityIds: readonly string[],
  ) => void;
  /** See {@link ViewportOptions.onDoublePick}. */
  onDoublePick?: (entityId: string | null) => void;
  /** See {@link ViewportOptions.onContextPick}. */
  onContextPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
    entityIds: readonly string[],
  ) => void;
  /** See {@link ViewportOptions.onPointer}. */
  onPointer?: (pointer: ViewportPointer) => void;
  /** See {@link ViewportOptions.onHover}. */
  onHover?: (entityIds: readonly string[]) => void;
  /** See {@link ViewportOptions.onLeave}. */
  onLeave?: () => void;
  /** See {@link ViewportOptions.onDrag}. */
  onDrag?: (drag: ViewportDrag) => void;
  /** See {@link ViewportOptions.onScale}. */
  onScale?: (pixelsPerMetre: number) => void;
  /** Each new value shows the whole scene again (see {@link Viewport.showAll}). */
  showAllSignal?: number;
  /**
   * The preview of an open AI Change Set (#223, see {@link Viewport.setProposed}); without
   * it, none.
   */
  proposed?: ViewportPlanProposal | null;
  /**
   * The marks of the floor plan of a merge (#368, see {@link Viewport.setMarks}); without
   * it, none.
   */
  marks?: ViewportMarks | null;
  /**
   * The Compare Mode of the floor plan (#386, see {@link Viewport.setComparison}); without it,
   * off.
   */
  comparison?: ViewportComparison | null;
  /**
   * The view to show, e.g. that of a coupled view (#368, see {@link Viewport.setView}); each
   * new value moves the view there. Without it, the view is the viewport's own.
   */
  view?: ViewportCamera | null;
  /**
   * The region to show instead of the whole scene (#584, see {@link Viewport.showRegion}), when
   * the view is mounted and with each other centre or width; `null` or left out, the whole scene.
   */
  region?: ViewportRegion | null;
  /** See {@link ViewportOptions.onView}. */
  onView?: (view: ViewportCamera) => void;
  /** Each new value brings its components into view (see {@link Viewport.reveal}). */
  reveal?: ViewportReveal | null;
}

/** For {@link ViewportViewProps.highlighted} left out: the same empty set every render. */
const NOTHING_HIGHLIGHTED: ReadonlySet<string> = new Set();
/** For {@link ViewportViewProps.overlays} left out: the same empty list every render. */
const NO_OVERLAYS: readonly ViewportOverlay[] = [];
/** For {@link ViewportViewProps.preview} left out: the same empty list every render. */
const NO_PREVIEW: readonly PreviewShape[] = [];
/** For {@link ViewportViewProps.keptPoints} left out. */
const NO_KEPT_POINTS: readonly ProjectPoint[] = [];

/**
 * The {@link Viewport} as a React component: fills its parent, shows `scene` over the pale
 * `underlay`, `preview` and
 * the components in `highlighted` highlighted, the plan's outlines in `lineWeight` at the paper
 * scale 1:`paperScale`, the construction grid `grid` under everything, and
 * reports clicks, drags, the pointer and the components under it. When it is mounted it shows
 * `region`, without one the whole scene; a
 * later scene keeps the view as it is, so a new wall does not move the plan. Each new value
 * of `showAllSignal` shows the whole scene again. It draws where
 * the browser has WebGL 2 and otherwise only reports.
 */
export function ViewportView({
  ref,
  label,
  scene,
  planGeometryOf,
  keep,
  underlay = null,
  overlays = NO_OVERLAYS,
  preview = NO_PREVIEW,
  keptPoints = NO_KEPT_POINTS,
  highlighted = NOTHING_HIGHLIGHTED,
  lineWeight = "pen",
  paperScale = DEFAULT_PAPER_SCALE,
  grid = null,
  pointerStyle = "crosshair",
  pointerSnap = null,
  pointerTool = null,
  onPick,
  onDoublePick,
  onContextPick,
  onPointer,
  onHover,
  onLeave,
  onDrag,
  onScale,
  showAllSignal = 0,
  proposed = null,
  marks = null,
  comparison = null,
  view = null,
  region = null,
  pending = false,
  onView,
  reveal = null,
}: ViewportViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewport = useRef<Viewport | null>(null);
  const showAll = useRef(false);
  const shownAllSignal = useRef(showAllSignal);
  // The latest handlers, so that new functions on every render reach the same viewport.
  const handlers = useRef({
    planGeometryOf,
    keep,
    onPick,
    onDoublePick,
    onContextPick,
    onPointer,
    onHover,
    onLeave,
    onDrag,
    onScale,
    onView,
  });
  useLayoutEffect(() => {
    handlers.current = {
      planGeometryOf,
      keep,
      onPick,
      onDoublePick,
      onContextPick,
      onPointer,
      onHover,
      onLeave,
      onDrag,
      onScale,
      onView,
    };
  });

  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = new Viewport(element, {
      planGeometryOf: (geometryKey) => handlers.current.planGeometryOf(geometryKey),
      keep: () => handlers.current.keep,
      onPick: (entityId, pointer, hotspots, entityIds) =>
        handlers.current.onPick?.(entityId, pointer, hotspots, entityIds),
      onDoublePick: (entityId) => handlers.current.onDoublePick?.(entityId),
      onContextPick: (entityId, pointer, hotspots, entityIds) =>
        handlers.current.onContextPick?.(entityId, pointer, hotspots, entityIds),
      onPointer: (pointer) => handlers.current.onPointer?.(pointer),
      onHover: (entityIds) => handlers.current.onHover?.(entityIds),
      onLeave: () => handlers.current.onLeave?.(),
      onDrag: (drag) => handlers.current.onDrag?.(drag),
      onScale: (pixelsPerMetre) => handlers.current.onScale?.(pixelsPerMetre),
      onView: (shown) => handlers.current.onView?.(shown),
    });
    viewport.current = created;
    showAll.current = true;
    return () => {
      created.dispose();
      viewport.current = null;
    };
  }, []);

  useImperativeHandle(
    ref,
    () => ({
      region: () => viewport.current?.region() ?? null,
      showRegion: (shown) => viewport.current?.showRegion(shown),
    }),
    [],
  );

  // Before the scene, so that a new viewport draws its first plan in this weight.
  useLayoutEffect(() => {
    viewport.current?.setLineWeight(lineWeight);
  }, [lineWeight]);

  // Likewise the paper scale.
  useLayoutEffect(() => {
    viewport.current?.setPaperScale(paperScale);
  }, [paperScale]);

  useLayoutEffect(() => {
    viewport.current?.setGrid(grid);
  }, [grid]);

  useLayoutEffect(() => {
    viewport.current?.setPointerStyle(pointerStyle);
  }, [pointerStyle]);

  useLayoutEffect(() => {
    viewport.current?.setPointerTool(pointerTool);
  }, [pointerTool]);

  useLayoutEffect(() => {
    viewport.current?.setPointerSnap(pointerSnap);
  }, [pointerSnap]);

  useLayoutEffect(() => {
    viewport.current?.setScene(scene);
  }, [scene]);

  // Whether the first scene had to be waited for (#667).
  const waited = useRef(false);
  useLayoutEffect(() => {
    if (!showAll.current) {
      return;
    }
    if (pending) {
      waited.current = true;
      return;
    }
    showAll.current = false;
    // A coupled view (#368) shows what `view` says instead, and a Saved View its region, see
    // below.
    if (view === null && region === null) {
      viewport.current?.showAll();
    }
    // What was to be seen meanwhile had nothing drawn yet.
    if (waited.current && reveal !== null) {
      viewport.current?.reveal(reveal.entityIds, reveal.places);
    }
    // Only the first scene shows all, not a new view.
  }, [scene, pending]);

  // By its numbers: every answer of the backend brings a new object with the same region, which
  // must not move the view back.
  const hadRegion = useRef(false);
  const { x, y } = region?.centre ?? { x: null, y: null };
  const width = region?.width ?? null;
  useLayoutEffect(() => {
    if (x !== null && y !== null && width !== null) {
      viewport.current?.showRegion({ centre: { x, y }, width });
    } else if (hadRegion.current) {
      viewport.current?.showAll();
    }
    hadRegion.current = width !== null;
  }, [x, y, width]);

  useLayoutEffect(() => {
    viewport.current?.setUnderlay(underlay);
  }, [underlay]);

  useLayoutEffect(() => {
    viewport.current?.setOverlays(overlays);
  }, [overlays]);

  useLayoutEffect(() => {
    if (shownAllSignal.current !== showAllSignal) {
      shownAllSignal.current = showAllSignal;
      viewport.current?.showAll();
    }
  }, [showAllSignal]);

  useLayoutEffect(() => {
    viewport.current?.setPreview(preview);
  }, [preview]);

  useLayoutEffect(() => {
    viewport.current?.setKeptPoints(keptPoints);
  }, [keptPoints]);

  useLayoutEffect(() => {
    viewport.current?.setHighlighted(highlighted);
  }, [highlighted]);

  useLayoutEffect(() => {
    viewport.current?.setProposed(proposed);
  }, [proposed]);

  // After the scene and the proposal, whose components it finds.
  useLayoutEffect(() => {
    if (reveal !== null) {
      viewport.current?.reveal(reveal.entityIds, reveal.places);
    }
  }, [reveal]);

  useLayoutEffect(() => {
    viewport.current?.setMarks(marks);
  }, [marks]);

  useLayoutEffect(() => {
    viewport.current?.setComparison(comparison);
  }, [comparison]);

  useLayoutEffect(() => {
    if (view !== null) {
      viewport.current?.setView(view);
    }
  }, [view]);

  return <div ref={host} className="viewport" role="img" aria-label={label} />;
}
