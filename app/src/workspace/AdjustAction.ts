import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { adjustedWalls } from "../plan/WallAdjust";
import { axisArc, footprint } from "../plan/WallPlan";
import { REFERENCE_LINE_PIXELS, type PreviewShape, type ViewportPointer } from "../viewport";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { wallUnder } from "./Track";

/**
 * The Edit Action „Anpassen“, at an end point of the selection and from its action, refused
 * without a selected wall or with an arc wall among them (see {@link adjustRefusal},
 * {@link useAdjustAction}).
 */
export const ADJUST_ACTION: EditActionDescription = {
  id: "adjust",
  name: "Anpassen",
  icon: "adjust",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["endpoint"],
  refusal: adjustRefusal,
  topbarOrder: 2,
  use: useAdjustAction,
};

/** What the Edit Action „Anpassen“ gives the tools of the floor plan. */
export interface AdjustAction extends EditActionInstance {
  /** Whether „Anpassen“ is on: from its start until the click on the target or a cancel. */
  readonly active: boolean;
  /**
   * The preview while the pointer lies over a wall the selection can be adjusted to: the
   * selected walls as they would be, each a closed outline with its thickness and reference
   * side.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while „Anpassen“ is on; `null` otherwise. */
  readonly hint: string | null;
  /** „Anpassen“ from the Pet Palette or its action: the next click is the target wall. */
  readonly start: () => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels „Anpassen“; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** Why the selection cannot be adjusted, by the Project Kernel's rule; `null` if it can. */
export function adjustRefusal(
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
): string | null {
  const chosen = walls.filter((wall) => selected.has(wall.entityId));
  if (chosen.length === 0) {
    return "Keine Wand ausgewählt.";
  }
  if (chosen.some((wall) => axisArc(wall) !== null)) {
    return "Gebogene Wände lassen sich noch nicht anpassen.";
  }
  return null;
}

/** The wall under the pointer while „Anpassen“ is on, and why it cannot be the target. */
interface Target {
  readonly wall: SceneWall;
  readonly refusal: string | null;
}

/**
 * The Edit Action „Anpassen“ on the selection `selection` of a view, outside the viewport, like in
 * ArchiCAD: started from the Pet Palette at an end of a selected wall (see
 * {@link AdjustAction.start}) or with the action „Anpassen“ of the group command (while
 * `startable`, greyed out without a selected wall or with an arc wall among them, see
 * {@link adjustRefusal}), the next click on a wall of `walls`, on its body or within
 * {@link REFERENCE_LINE_PIXELS} of it, is the target wall („Ziel-Wand klicken, Escape bricht
 * ab.“). Over a wall the preview shows the selected walls lengthened or shortened up to the
 * line through its reference line, each at its end nearer to it (see {@link adjustedWalls});
 * the click sends them, without the target if it is selected as well, through `BackendClient`
 * („Anpassen“, one Undo Step), and the Edit Action ends. An arc wall cannot be the target, nor the
 * one selected wall itself; the hint says so and the click changes nothing. The answer of the
 * backend goes to `handleChange`, which shows the notice that names the walls parallel to
 * the target. `before` runs before the action starts it, e.g. to cancel another Edit Action.
 */
function useAdjustAction({
  selection: { ids: selection },
  walls,
  startable,
  before,
  handleChange,
}: EditActionContext): AdjustAction {
  const backend = useBackend();
  const [active, setActive] = useState(false);
  const [target, setTarget] = useState<Target | null>(null);
  const refusal = adjustRefusal(selection, walls);

  const cancel = () => {
    setActive(false);
    setTarget(null);
    return active;
  };
  const start = () => {
    setTarget(null);
    setActive(true);
  };
  useAction({
    id: "adjust-walls",
    changesProject: true,
    icon: ADJUST_ACTION.icon,
    label: "Anpassen",
    title:
      refusal === null
        ? "Anpassen: die ausgewählten Wände bis an eine Ziel-Wand verlängern oder kürzen"
        : `Anpassen: ${refusal}`,
    disabled: !startable || refusal !== null,
    run: () => {
      before();
      start();
    },
  });

  /** The walls the click on `wall` adjusts: the selection without the target. */
  const adjustedBy = (wall: SceneWall) =>
    walls.filter((other) => selection.has(other.entityId) && other.entityId !== wall.entityId);

  const targetAt = (pointer: ViewportPointer): Target | null => {
    const id = wallUnder(
      pointer.point,
      REFERENCE_LINE_PIXELS / pointer.pixelsPerMetre,
      walls,
      true,
    );
    const wall = walls.find((candidate) => candidate.entityId === id);
    if (wall === undefined) {
      return null;
    }
    if (axisArc(wall) !== null) {
      return { wall, refusal: "Gebogene Wände lassen sich noch nicht als Ziel wählen." };
    }
    if (adjustedBy(wall).length === 0) {
      return { wall, refusal: "Eine Wand lässt sich nicht an sich selbst anpassen." };
    }
    return { wall, refusal: null };
  };

  async function adjust(wallIds: string[], targetWall: string): Promise<void> {
    handleChange(await backend.adjustWalls({ wallIds, targetWall }));
  }

  const onPointer = (pointer: ViewportPointer) => {
    if (!active) {
      return;
    }
    const at = targetAt(pointer);
    if (pointer.kind === "move") {
      setTarget(at);
      return;
    }
    if (pointer.kind !== "click") {
      return;
    }
    if (at === null || at.refusal !== null) {
      setTarget(at);
      return;
    }
    cancel();
    void adjust(
      adjustedBy(at.wall).map((wall) => wall.entityId),
      at.wall.entityId,
    );
  };

  const shown = active && target !== null && target.refusal === null ? target.wall : null;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (shown === null) {
      return [];
    }
    const others = walls.filter(
      (other) => selection.has(other.entityId) && other.entityId !== shown.entityId,
    );
    return adjustedWalls(others, shown).adjusted.map(({ wall, axis }) => ({
      kind: "polygon",
      points: footprint({ ...wall, axis }),
    }));
  }, [shown, walls, selection]);

  const hint = !active
    ? null
    : (target?.refusal ??
      (target === null
        ? "Ziel-Wand klicken, Escape bricht ab."
        : "Klicken verlängert oder kürzt die Auswahl bis an diese Wand."));
  return { active, preview, hint, start, onPointer, cancel };
}
