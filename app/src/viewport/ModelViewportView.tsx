import { useLayoutEffect, useRef } from "react";

import { ModelViewport, type ModelDisplayMode, type ModelScene } from "./ModelViewport";
import type { ViewportProposal } from "./Proposed";
import type { ViewportPointerStyle } from "./ViewportTypes";
import "./Viewport.css";

export interface ModelViewportViewProps {
  /** Names the view for screen readers, e.g. „3D“. */
  label: string;
  scene: ModelScene;
  /** The IDs of the components to draw highlighted, e.g. the selection; without it, none. */
  highlighted?: ReadonlySet<string>;
  /** See {@link ModelViewport.setDisplayMode}; without it, simply shaded. */
  displayMode?: ModelDisplayMode;
  /** See {@link ModelViewportOptions.onPick}. */
  onPick?: (entityId: string | null, modifiers: { readonly shift: boolean }) => void;
  /** See {@link ModelViewportOptions.onOpen}. */
  onOpen?: (entityId: string) => void;
  /**
   * The preview of an open AI Change Set (#223, see {@link ModelViewport.setProposed});
   * without it, none.
   */
  proposed?: ViewportProposal | null;
  /** See {@link ModelViewport.setPointerStyle}; without it, the crosshair. */
  pointerStyle?: ViewportPointerStyle;
}

/** For {@link ModelViewportViewProps.highlighted} left out: the same empty set every render. */
const NOTHING_HIGHLIGHTED: ReadonlySet<string> = new Set();

/**
 * The {@link ModelViewport} as a React component: fills its parent, shows `scene` in the
 * display mode `displayMode` with the components in `highlighted` highlighted and the
 * pointer `pointerStyle` of the floor plan over it (#276), and reports clicks and double
 * clicks. When it is
 * mounted it shows the whole scene; a later scene keeps the camera where it is. It draws
 * where the browser has WebGL 2 and otherwise only reports.
 */
export function ModelViewportView({
  label,
  scene,
  highlighted = NOTHING_HIGHLIGHTED,
  displayMode = "shaded",
  onPick,
  onOpen,
  proposed = null,
  pointerStyle = "crosshair",
}: ModelViewportViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewport = useRef<ModelViewport | null>(null);
  const showAll = useRef(false);
  // The latest handlers, so that new functions on every render reach the same viewport.
  const handlers = useRef({ onPick, onOpen });
  useLayoutEffect(() => {
    handlers.current = { onPick, onOpen };
  });

  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = new ModelViewport(element, {
      onPick: (entityId, modifiers) => handlers.current.onPick?.(entityId, modifiers),
      onOpen: (entityId) => handlers.current.onOpen?.(entityId),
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
    viewport.current?.setHighlighted(highlighted);
  }, [highlighted]);

  useLayoutEffect(() => {
    viewport.current?.setDisplayMode(displayMode);
  }, [displayMode]);

  useLayoutEffect(() => {
    viewport.current?.setProposed(proposed);
  }, [proposed]);

  useLayoutEffect(() => {
    viewport.current?.setPointerStyle(pointerStyle);
  }, [pointerStyle]);

  return <div ref={host} className="viewport" role="img" aria-label={label} />;
}
