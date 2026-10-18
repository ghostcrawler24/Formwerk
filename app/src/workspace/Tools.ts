import { useEffect, useState } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ViewportDrag, ViewportPointer } from "../viewport";
import { useSelection, type SelectableScene } from "./Selection";
import { useWallTool } from "./WallTool";

/** The tools of a view; exactly one is on. „Auswahl“ is the default. */
type Tool = "selection" | "wall";

/** What the tools give the view: what to show besides the scene, and where the pointer goes. */
export interface Tools {
  /** The IDs to show highlighted: the selection. */
  readonly highlighted: ReadonlySet<string>;
  /**
   * The preview of the tool that is on: the axis of the wall being drawn, or the rectangle
   * being dragged with „Auswahl“.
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
 * rectangle selects (see {@link useSelection}). With „Wand“ two clicks make a wall (see
 * {@link useWallTool}, which gets `onChanged` and `notify`); switching it on clears the
 * selection.
 *
 * While the calling component is mounted, the tools offer themselves as the actions
 * „Auswahl“ and „Wand“ (the latter once more goes back to „Auswahl“) and listen to the
 * keys (see {@link useShortcuts}): Q switches to „Auswahl“, W to „Wand“. Escape takes
 * back one step, the first in its order that does something: the first point of a wall,
 * then „Wand“ back to „Auswahl“, then the selection. Each Rückgängig and Wiederholen,
 * counted by `historySteps`, drops the first point of a wall, so the wall does not go on
 * on another state. The hint text of the status bar shows the hint of the tool that is on,
 * otherwise that of the selection.
 */
export function useTools({
  storeyId,
  scene,
  historySteps,
  onChanged,
  notify,
}: {
  storeyId: string;
  scene: SelectableScene;
  historySteps: number;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): Tools {
  const contract = useLayoutContract();
  const [tool, setTool] = useState<Tool>("selection");
  const selection = useSelection(scene);
  const wallTool = useWallTool({ active: tool === "wall", storeyId, onChanged, notify });

  /** Switches `next` on; what the tool switched off had begun is dropped. */
  const switchTo = (next: Tool) => {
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

  /**
   * What Escape takes back, in this order: the first point of a wall; „Wand“, back to
   * „Auswahl“; the selection. Each says whether it did something.
   */
  const escapeSteps: (() => boolean)[] = [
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
    Escape: () => escapeSteps.some((step) => step()),
  });

  // Runs on each new count, with the wall tool of that render.
  useEffect(() => {
    wallTool.cancel();
  }, [historySteps]);

  const hint = wallTool.hint ?? selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  return {
    highlighted: selection.ids,
    preview: tool === "wall" ? wallTool.preview : selection.preview,
    onPointer: wallTool.onPointer,
    onPick: (entityId, pointer) => {
      if (tool === "selection") {
        selection.click(entityId, pointer.shift);
      }
    },
    onDrag: (drag) => {
      if (tool === "selection") {
        selection.drag(drag);
      }
    },
  };
}
