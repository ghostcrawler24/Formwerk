import { useEffect, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ViewportDrag, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { useDeleteAction } from "./Deletion";
import { useMoveMode } from "./MoveMode";
import { useSelection, type SelectableScene } from "./Selection";
import { useWallTool } from "./WallTool";

/** The tools of a view; exactly one is on. „Auswahl“ is the default. */
type Tool = "selection" | "wall";

/** What the tools give the view: what to show besides the scene, and where the pointer goes. */
export interface Tools {
  /** The IDs to show highlighted: the selection. */
  readonly highlighted: ReadonlySet<string>;
  /**
   * The preview of the tool that is on: the axis of the wall being drawn, or with „Auswahl“
   * the rectangle being dragged or the line and outlines of a move.
   */
  readonly preview: readonly PreviewShape[];
  /** Hands the tools the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Hands the tools the ID of a clicked component, `null` beside every one, and the click. */
  readonly onPick: (entityId: string | null, pointer: ViewportPointer) => void;
  /** Hands the tools a drag of the viewport. */
  readonly onDrag: (drag: ViewportDrag) => void;
}

/**
 * The tools of the floor plan of the Storey `storeyId`, which shows `scene`: the tool
 * model and the selection, outside the viewport, so that another view (the 3D view of M3)
 * can take them over. „Auswahl“ is on until another tool is chosen; with it a click or a
 * rectangle selects (see {@link useSelection}), and the mode „Verschieben“ moves the
 * selection with two clicks instead (see {@link useMoveMode}). With „Wand“ two clicks make
 * a wall (see {@link useWallTool}); switching it on clears the selection. The answers of
 * the backend to their changes go to `handleChange`.
 *
 * While the calling component is mounted, the tools offer themselves as the actions
 * „Auswahl“, „Wand“ (once more goes back to „Auswahl“) and „Verschieben“ (greyed out
 * without a selection, once more cancels the move) and listen to the keys (see
 * {@link useShortcuts}): Q switches to „Auswahl“, W to „Wand“, G starts a move. Choosing a
 * tool, „Auswahl“ included, cancels a move, which is a mode of „Auswahl“. Escape takes
 * back one step, the first in its order that does something: a move with its reference
 * point or the first point of a wall, then „Wand“ back to „Auswahl“, then the selection.
 * Each new value of `cancelInputSignal` (with each Rückgängig and Wiederholen) cancels a
 * move and drops the first point of a wall, so neither goes on on another state. The hint
 * text of the status bar shows the hint of the tool or the move that is on, otherwise that
 * of the selection.
 *
 * The action „Löschen“, Entf and Backspace delete the selection and cancel a move (see
 * {@link useDeleteAction}, which hands its answer to `handleChange` as well).
 */
export function useTools({
  storeyId,
  scene,
  cancelInputSignal,
  handleChange,
}: {
  storeyId: string;
  scene: SelectableScene & { readonly walls: readonly SceneWall[] };
  cancelInputSignal: number;
  handleChange: ChangeHandler;
}): Tools {
  const contract = useLayoutContract();
  const [tool, setTool] = useState<Tool>("selection");
  const selection = useSelection(scene);
  const wallTool = useWallTool({
    active: tool === "wall",
    storeyId,
    walls: scene.walls,
    handleChange,
  });
  const move = useMoveMode({ selection: selection.ids, handleChange });

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. A move ends with
   * any choice, also of „Auswahl“ while it is on.
   */
  const switchTo = (next: Tool) => {
    move.cancel();
    if (next === tool) {
      return;
    }
    wallTool.cancel();
    if (next === "wall") {
      selection.clear();
    }
    setTool(next);
  };

  useAction({
    id: "selection-tool",
    label: "Auswahl",
    title: "Auswahl (Q)",
    pressed: tool === "selection",
    run: () => switchTo("selection"),
  });
  useAction({
    id: "wall-tool",
    label: "Wand",
    title: "Wand (W)",
    pressed: tool === "wall",
    run: () => switchTo(tool === "wall" ? "selection" : "wall"),
  });
  useAction({
    id: "move",
    label: "Verschieben",
    title: "Verschieben (G)",
    pressed: move.active,
    disabled: selection.ids.size === 0,
    run: () => (move.active ? move.cancel() : move.start()),
  });

  /**
   * What Escape takes back, in this order: a move with its reference point; the first point
   * of a wall; „Wand“, back to „Auswahl“; the selection. Each says whether it did something.
   */
  const escapeSteps: (() => boolean)[] = [
    move.cancel,
    wallTool.cancel,
    () => {
      if (tool !== "wall") {
        return false;
      }
      switchTo("selection");
      return true;
    },
    selection.clear,
  ];
  useShortcuts({
    Q: () => switchTo("selection"),
    W: () => switchTo("wall"),
    G: move.start,
    Escape: () => escapeSteps.some((step) => step()),
  });
  useDeleteAction({ selection, onDelete: move.cancel, handleChange });

  // Runs on each new signal, with the tools of that render.
  useEffect(() => {
    wallTool.cancel();
    move.cancel();
  }, [cancelInputSignal]);

  // A move and the wall tool are never on together; G without a selection says so in both.
  const hint = move.hint ?? wallTool.hint ?? selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  return {
    highlighted: selection.ids,
    preview: tool === "wall" ? wallTool.preview : move.active ? move.preview : selection.preview,
    onPointer: (pointer) => {
      wallTool.onPointer(pointer);
      move.onPointer(pointer);
    },
    // While a move is on, its clicks are its points, and a drag selects nothing.
    onPick: (entityId, pointer) => {
      if (tool === "selection" && !move.active) {
        selection.click(entityId, pointer.shift);
      }
    },
    onDrag: (drag) => {
      if (tool === "selection" && !move.active) {
        selection.drag(drag);
      }
    },
  };
}
