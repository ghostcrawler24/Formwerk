import { useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";

/** What the mode „Benutzerursprung setzen“ gives the tools of the floor plan. */
export interface UserOriginMode {
  /** Whether the next click sets the user origin: from „setzen“ until that click or Escape. */
  readonly active: boolean;
  /** While on, the shapes of the drawing aid at the pointer (the snap marker); else none. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while it is on; `null` otherwise. */
  readonly hint: string | null;
  /** Switches the mode on: the next click sets the user origin. */
  readonly start: () => void;
  /** Hands the mode the pointer of the viewport; a click sets the user origin and ends it. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels the mode; the user origin stays as it was. Whether it was on. */
  readonly cancel: () => boolean;
}

/**
 * The mode „Benutzerursprung setzen“ of a floor plan: after {@link UserOriginMode.start},
 * the next click, set by the drawing aid among `walls` with every snap (see
 * {@link drawingAid}), goes to `onSet` as the new user origin (Benutzerursprung); Escape
 * (through the tools) cancels it without a change. While it is on, the clicks set no other
 * point. The user origin itself is held by the workspace in the input aids `aids`; it is UI
 * state only, never through the backend and no step of the history.
 */
export function useUserOriginMode({
  walls,
  aids,
  onSet,
}: {
  /** The walls of the Storey, which the click snaps to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Takes the new user origin. */
  onSet: (userOrigin: ProjectPoint) => void;
}): UserOriginMode {
  const [active, setActive] = useState(false);
  const [preview, setPreview] = useState<readonly PreviewShape[]>([]);

  const cancel = () => {
    setActive(false);
    setPreview([]);
    return active;
  };
  const onPointer = (pointer: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer, walls, aids });
    if (pointer.kind === "move") {
      setPreview(aid.preview);
      return;
    }
    cancel();
    onSet(aid.point.point);
  };
  return {
    active,
    preview: active ? preview : [],
    hint: active ? "Benutzerursprung klicken, Escape bricht ab." : null,
    start: () => setActive(true),
    onPointer,
    cancel,
  };
}
