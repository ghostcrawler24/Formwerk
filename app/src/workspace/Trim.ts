import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { footprint } from "../plan/WallPlan";
import { trimmedPart, type TrimRefusal, type TrimmedPart } from "../plan/WallTrim";
import type { PreviewShape, ViewportPointer } from "../viewport";
import { createdIds, type ChangeHandler } from "./Changes";
import { wallUnder } from "./Track";

/** What „Stutzen“ gives the tools of the floor plan. */
export interface Trim {
  /**
   * The preview while Strg is held over a wall that can be trimmed there: the outline of the
   * part that would fall away.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while Strg is held over a wall; `null` otherwise. */
  readonly hint: string | null;
  /** Hands it the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * A click with Strg on the component `entityId` (`null` beside every one): trims the wall
   * there if it can be trimmed. Whether the click was „Stutzen“, so that it selects nothing.
   */
  readonly pick: (entityId: string | null, pointer: ViewportPointer) => boolean;
}

/** The wall under the pointer with Strg, where it is, and what „Stutzen“ there cuts off. */
interface Target {
  readonly wall: SceneWall;
  readonly point: [number, number];
  readonly part: TrimmedPart | TrimRefusal;
}

/** The hint for a wall that cannot be trimmed at the pointer, by why not. */
const REFUSALS: Record<TrimRefusal, string> = {
  uncrossed: "Keine andere Wand kreuzt diese Wand, es gibt nichts zu stutzen.",
  arc: "Gebogene Wände lassen sich noch nicht stutzen.",
  outside: "Keine andere Wand kreuzt diese Wand, es gibt nichts zu stutzen.",
};

/**
 * „Stutzen“ with Strg+Klick, like in ArchiCAD, on the walls `walls` of a view while `active`
 * (the tool „Auswahl“ without a begun mode): with Strg held over a straight wall, the preview
 * marks the part around the pointer between the nearest crossing walls, or from the nearest
 * one up to its end (see {@link trimmedPart}), and the hint says that a click cuts it off; a
 * click with Strg on it trims the wall through `BackendClient` (the Undo Step „Stutzen“),
 * whether it is selected or not; the click selects nothing. A wall that falls into two, its
 * middle piece trimmed, goes with its new part to `onParts`, e.g. to select both (US 132).
 * Without a crossing wall the hint says so instead of a preview, and the click changes
 * nothing; so does an arc wall, which cannot be trimmed yet. With Alt as well, Strg is the
 * Spritze's (`useEyedropper`) and nothing is trimmed. The answer of the backend goes to
 * `handleChange`.
 */
export function useTrim({
  active,
  walls,
  handleChange,
  onParts,
}: {
  active: boolean;
  walls: readonly SceneWall[];
  handleChange: ChangeHandler;
  /** Takes the IDs of the two parts of a wall whose middle piece was trimmed. */
  onParts: (entityIds: readonly string[]) => void;
}): Trim {
  const backend = useBackend();
  const [target, setTarget] = useState<Target | null>(null);

  const targetAt = (wall: SceneWall | undefined, pointer: ViewportPointer): Target | null => {
    if (wall === undefined) {
      return null;
    }
    const point: [number, number] = [pointer.point.x, pointer.point.y];
    return { wall, point, part: trimmedPart(wall, point, walls) };
  };

  const onPointer = (pointer: ViewportPointer) => {
    if (!active || !pointer.ctrl || pointer.alt || pointer.kind !== "move") {
      if (pointer.kind === "move") {
        setTarget(null);
      }
      return;
    }
    const id = wallUnder(pointer.point, 0, walls);
    setTarget(targetAt(walls.find((wall) => wall.entityId === id), pointer));
  };

  const pick = (entityId: string | null, pointer: ViewportPointer) => {
    // With Alt as well, Strg is the Spritze's.
    if (!active || !pointer.ctrl || pointer.alt) {
      return false;
    }
    const picked = targetAt(
      walls.find((wall) => wall.entityId === entityId),
      pointer,
    );
    setTarget(picked);
    if (picked === null || typeof picked.part === "string") {
      return picked !== null;
    }
    setTarget(null);
    const wallId = picked.wall.entityId;
    void backend.trimWall({ wallId, point: picked.point }).then((result) => {
      const parts = createdIds(result);
      if (handleChange(result) === "accepted" && parts.length > 0) {
        onParts([wallId, ...parts]);
      }
    });
    return true;
  };

  const shown = active ? target : null;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (shown === null || typeof shown.part === "string") {
      return [];
    }
    const { wall, part } = shown;
    const from = part.from?.point ?? wall.axis[0];
    const to = part.to?.point ?? wall.axis[1];
    return [{ kind: "polygon", points: footprint({ ...wall, axis: [from, to] }) }];
  }, [shown]);

  const hint =
    shown === null
      ? null
      : typeof shown.part === "string"
        ? REFUSALS[shown.part]
        : "Klicken schneidet den markierten Teil der Wand ab.";
  return { preview, hint, onPointer, pick };
}
