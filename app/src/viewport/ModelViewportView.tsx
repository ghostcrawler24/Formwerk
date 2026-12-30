import { useLayoutEffect, useRef } from "react";

import type { ViewportModelComparison } from "./Comparison";
import type { ViewportMarks } from "./Marks";
import type { ModelGeometry } from "./MeshTable";
import {
  ModelViewport,
  type ModelCamera,
  type ModelDisplayMode,
  type ModelHit,
  type ModelScene,
} from "./ModelViewport";
import type { ViewportProposal } from "./Proposed";
import type { ViewportPointerStyle, ViewportReveal } from "./ViewportTypes";
import "./Viewport.css";

export interface ModelViewportViewProps {
  /** Names the view for screen readers, e.g. „3D“. */
  label: string;
  scene: ModelScene;
  /** See {@link ModelViewportOptions.geometryOf}. */
  geometryOf: (meshKey: string) => ModelGeometry | undefined;
  /** The IDs of the components to draw highlighted, e.g. the selection; without it, none. */
  highlighted?: ReadonlySet<string>;
  /** See {@link ModelViewport.setDisplayMode}; without it, simply shaded. */
  displayMode?: ModelDisplayMode;
  /** See {@link ModelViewportOptions.onPick}. */
  onPick?: (entityId: string | null, modifiers: { readonly shift: boolean }) => void;
  /** See {@link ModelViewportOptions.onContextPick}. */
  onContextPick?: (hit: ModelHit | null, at: { readonly x: number; readonly y: number }) => void;
  /** See {@link ModelViewportOptions.onOpen}. */
  onOpen?: (entityId: string) => void;
  /**
   * The preview of an open AI Change Set (#223, see {@link ModelViewport.setProposed});
   * without it, none.
   */
  proposed?: ViewportProposal | null;
  /** See {@link ModelViewport.setPointerStyle}; without it, the crosshair. */
  pointerStyle?: ViewportPointerStyle;
  /**
   * The marks of a state of a merge (#379, see {@link ModelViewport.setMarks}); without them,
   * none.
   */
  marks?: ViewportMarks | null;
  /**
   * The Compare Mode of the 3D view (#390, see {@link ModelViewport.setComparison}); without
   * it, none.
   */
  comparison?: ViewportModelComparison | null;
  /**
   * The camera to show, e.g. that of a coupled view (#379, see {@link
   * ModelViewport.setCamera}); each new value moves the camera there, and mounted with one
   * the view does not show all. Without it, the camera is the viewport's own.
   */
  camera?: ModelCamera | null;
  /** See {@link ModelViewportOptions.onCamera}. */
  onCamera?: (camera: ModelCamera) => void;
  /** Each new value brings its components into view (see {@link ModelViewport.reveal}). */
  reveal?: ViewportReveal | null;
}

/** For {@link ModelViewportViewProps.highlighted} left out: the same empty set every render. */
const NOTHING_HIGHLIGHTED: ReadonlySet<string> = new Set();

/**
 * The {@link ModelViewport} as a React component: fills its parent, shows `scene` in the
 * display mode `displayMode` with the components in `highlighted` highlighted and the
 * pointer `pointerStyle` of the floor plan over it (#276), and reports clicks and double
 * clicks. When it is mounted it shows the whole scene; a later scene keeps the camera where
 * it is. It draws where the browser has WebGL 2 and otherwise only reports.
 */
export function ModelViewportView({
  label,
  scene,
  geometryOf,
  highlighted = NOTHING_HIGHLIGHTED,
  displayMode = "shaded",
  onPick,
  onContextPick,
  onOpen,
  proposed = null,
  pointerStyle = "crosshair",
  marks = null,
  comparison = null,
  camera = null,
  onCamera,
  reveal = null,
}: ModelViewportViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const viewport = useRef<ModelViewport | null>(null);
  const showAll = useRef(false);
  // The latest handlers, so that new functions on every render reach the same viewport.
  const handlers = useRef({ geometryOf, onPick, onContextPick, onOpen, onCamera });
  useLayoutEffect(() => {
    handlers.current = { geometryOf, onPick, onContextPick, onOpen, onCamera };
  });

  useLayoutEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = new ModelViewport(element, {
      geometryOf: (meshKey) => handlers.current.geometryOf(meshKey),
      onPick: (entityId, modifiers) => handlers.current.onPick?.(entityId, modifiers),
      onContextPick: (hit, at) => handlers.current.onContextPick?.(hit, at),
      onOpen: (entityId) => handlers.current.onOpen?.(entityId),
      onCamera: (moved) => handlers.current.onCamera?.(moved),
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
      // A coupled view (#379) shows what `camera` says instead, see below.
      if (camera === null) {
        viewport.current?.showAll();
      }
    }
    // Only the first scene shows all, not a new camera.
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

  // After the scene and the proposal, whose components it finds.
  useLayoutEffect(() => {
    if (reveal !== null) {
      viewport.current?.reveal(reveal.entityIds);
    }
  }, [reveal]);

  useLayoutEffect(() => {
    viewport.current?.setPointerStyle(pointerStyle);
  }, [pointerStyle]);

  useLayoutEffect(() => {
    viewport.current?.setMarks(marks);
  }, [marks]);

  useLayoutEffect(() => {
    viewport.current?.setComparison(comparison);
  }, [comparison]);

  useLayoutEffect(() => {
    if (camera !== null) {
      viewport.current?.setCamera(camera);
    }
  }, [camera]);

  return <div ref={host} className="viewport" role="img" aria-label={label} />;
}
