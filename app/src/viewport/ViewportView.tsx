import { useLayoutEffect, useRef } from "react";

import {
  Viewport,
  type PreviewShape,
  type ViewportDrag,
  type ViewportHotspot,
  type ViewportMesh,
  type ViewportPointer,
  type ViewportScene,
} from "./Viewport";

export interface ViewportViewProps {
  /** Names the view for screen readers, e.g. „Grundriss Erdgeschoss“. */
  label: string;
  scene: ViewportScene;
  /**
   * Meshes shown pale under the scene, e.g. those of the Storey below, which nothing can hit;
   * without it, none.
   */
  underlay?: readonly ViewportMesh[];
  /**
   * The shapes of the preview, e.g. a line, a rectangle or moved outlines; without it, none.
   */
  preview?: readonly PreviewShape[];
  /** The IDs of the components to draw highlighted, e.g. the selection; without it, none. */
  highlighted?: ReadonlySet<string>;
  /** See {@link ViewportOptions.onPick}. */
  onPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** See {@link ViewportOptions.onContextPick}. */
  onContextPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** See {@link ViewportOptions.onPointer}. */
  onPointer?: (pointer: ViewportPointer) => void;
  /** See {@link ViewportOptions.onDrag}. */
  onDrag?: (drag: ViewportDrag) => void;
  /** See {@link ViewportOptions.onScale}. */
  onScale?: (pixelsPerMetre: number) => void;
  /** Each new value shows the whole scene again (see {@link Viewport.showAll}). */
  showAllSignal?: number;
}

/** For {@link ViewportViewProps.highlighted} left out: the same empty set every render. */
const NOTHING_HIGHLIGHTED: ReadonlySet<string> = new Set();
/** For {@link ViewportViewProps.preview} left out: the same empty list every render. */
const NO_PREVIEW: readonly PreviewShape[] = [];
/** For {@link ViewportViewProps.underlay} left out: the same empty list every render. */
const NO_UNDERLAY: readonly ViewportMesh[] = [];

/**
 * The {@link Viewport} as a React component: fills its parent, shows `scene` over the pale
 * `underlay`, `preview`
 * and the components in `highlighted` highlighted, and reports clicks, drags and the
 * pointer. When it is mounted it shows the whole scene; a later scene keeps the view as it
 * is, so a new wall does not move the plan. It draws where the browser has WebGL 2 and
 * otherwise only reports.
 */
export function ViewportView({
  label,
  scene,
  underlay = NO_UNDERLAY,
  preview = NO_PREVIEW,
  highlighted = NOTHING_HIGHLIGHTED,
  onPick,
  onContextPick,
  onPointer,
  onDrag,
  onScale,
  showAllSignal = 0,
}: ViewportViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewport = useRef<Viewport | null>(null);
  const showAll = useRef(false);
  const shownAllSignal = useRef(showAllSignal);
  // The latest handlers, so that new functions on every render reach the same viewport.
  const handlers = useRef({ onPick, onContextPick, onPointer, onDrag, onScale });
  useLayoutEffect(() => {
    handlers.current = { onPick, onContextPick, onPointer, onDrag, onScale };
  });

  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = new Viewport(element, {
      onPick: (entityId, pointer, hotspots) =>
        handlers.current.onPick?.(entityId, pointer, hotspots),
      onContextPick: (entityId, pointer, hotspots) =>
        handlers.current.onContextPick?.(entityId, pointer, hotspots),
      onPointer: (pointer) => handlers.current.onPointer?.(pointer),
      onDrag: (drag) => handlers.current.onDrag?.(drag),
      onScale: (pixelsPerMetre) => handlers.current.onScale?.(pixelsPerMetre),
    });
    viewport.current = created;
    showAll.current = true;
    return () => {
      created.dispose();
      viewport.current = null;
    };
  }, []);

  useLayoutEffect(() => {
    viewport.current?.setScene(scene);
    if (showAll.current) {
      showAll.current = false;
      viewport.current?.showAll();
    }
  }, [scene]);

  useLayoutEffect(() => {
    viewport.current?.setUnderlay(underlay);
  }, [underlay]);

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
    viewport.current?.setHighlighted(highlighted);
  }, [highlighted]);

  return <div ref={host} className="viewport" role="img" aria-label={label} />;
}
