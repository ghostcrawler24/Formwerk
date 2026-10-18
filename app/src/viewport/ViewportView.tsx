import { useLayoutEffect, useRef } from "react";

import { Viewport, type PreviewLine, type ViewportPointer, type ViewportScene } from "./Viewport";

export interface ViewportViewProps {
  /** Names the view for screen readers, e.g. „Grundriss Erdgeschoss“. */
  label: string;
  scene: ViewportScene;
  /** The preview line; without it, none. */
  preview?: PreviewLine | null;
  /** The IDs of the components to draw highlighted, e.g. the selection; without it, none. */
  highlighted?: ReadonlySet<string>;
  /** See {@link ViewportOptions.onPick}. */
  onPick?: (entityId: string | null) => void;
  /** See {@link ViewportOptions.onPointer}. */
  onPointer?: (pointer: ViewportPointer) => void;
}

/** For {@link ViewportViewProps.highlighted} left out: the same empty set every render. */
const NOTHING_HIGHLIGHTED: ReadonlySet<string> = new Set();

/**
 * The {@link Viewport} as a React component: fills its parent, shows `scene`, `preview`
 * and the components in `highlighted` highlighted, and reports clicks and the pointer. When it is mounted it shows the whole
 * scene; a later scene keeps the view as it is, so a new wall does not move the plan. It
 * draws where the browser has WebGL 2 and otherwise only reports.
 */
export function ViewportView({
  label,
  scene,
  preview = null,
  highlighted = NOTHING_HIGHLIGHTED,
  onPick,
  onPointer,
}: ViewportViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewport = useRef<Viewport | null>(null);
  const showAll = useRef(false);
  // The latest handlers, so that new functions on every render reach the same viewport.
  const handlers = useRef({ onPick, onPointer });
  useLayoutEffect(() => {
    handlers.current = { onPick, onPointer };
  });

  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = new Viewport(element, {
      onPick: (entityId) => handlers.current.onPick?.(entityId),
      onPointer: (pointer) => handlers.current.onPointer?.(pointer),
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
    viewport.current?.setPreview(preview);
  }, [preview]);

  useLayoutEffect(() => {
    viewport.current?.setHighlighted(highlighted);
  }, [highlighted]);

  return <div ref={host} className="viewport" role="img" aria-label={label} />;
}
