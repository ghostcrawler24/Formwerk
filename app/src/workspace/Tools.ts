import { useEffect, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ViewportDrag, ViewportHotspot, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { useCornerMode } from "./CornerMode";
import { useJoinCornersAction } from "./CornerJoin";
import { useDeleteAction } from "./Deletion";
import { actedHotspot, startHotspotAction, type HotspotActions } from "./HotspotActions";
import { useMoveMode } from "./MoveMode";
import { useReferenceSideAction } from "./ReferenceSide";
import { useSelection, type SelectableScene } from "./Selection";
import { useSplitMode } from "./SplitMode";
import { useWallInfobox } from "./WallInfobox";
import { useWallTool } from "./WallTool";

/** The tools of a view; exactly one is on. „Auswahl“ is the default. */
type Tool = "selection" | "wall";

/** What the tools give the view: what to show besides the scene, and where the pointer goes. */
export interface Tools {
  /** The IDs to show highlighted: the selection. */
  readonly highlighted: ReadonlySet<string>;
  /**
   * The preview of the tool that is on: the axis of the wall being drawn, or with „Auswahl“
   * the rectangle being dragged, the line and outlines of a move, the walls with the new
   * end of a corner move or the two halves of a wall being split.
   */
  readonly preview: readonly PreviewShape[];
  /** Hands the tools the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * Hands the tools the ID of a clicked component, `null` beside every one, the click and
   * the hotspots under the pointer.
   */
  readonly onPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** Hands the tools a drag of the viewport. */
  readonly onDrag: (drag: ViewportDrag) => void;
  /**
   * Hands the tools a right click, like {@link onPick}. Whether the context menu opens,
   * with {@link contextMenu} for the selection.
   */
  readonly onContextPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => boolean;
  /** The entries of the context menu: „Löschen“, „Bezugsseite“ and „Eigenschaften“. */
  readonly contextMenu: readonly ContextMenuItem[];
}

/**
 * The tools of the floor plan of the Storey `storeyId`, which shows `scene`: the tool
 * model and the selection, outside the viewport, so that another view (the 3D view of M3)
 * can take them over. „Auswahl“ is on until another tool is chosen; with it a click or a
 * rectangle selects (see {@link useSelection}). Like in ArchiCAD, a click without Shift on a
 * selected component starts the action of the hotspot it hits directly, without a Pet
 * Palette (see {@link actedHotspot}): on the body, any long edge included, the mode
 * „Verschieben“ from that click, whose next click is the target point (see
 * {@link useMoveMode}); on an end point of a wall's axis the mode „Ecke verschieben“, whose
 * next click is the new end (see {@link useCornerMode}); on the reference line of a wall
 * between its ends a new point there, whose next click is its new place, which splits the
 * wall (see {@link useSplitMode}). With „Wand“ two clicks make a wall
 * (see {@link useWallTool}); switching it on clears the selection. The answers of the backend
 * to their changes go to `handleChange`.
 *
 * While the calling component is mounted, the tools offer themselves as the actions
 * „Auswahl“ and „Wand“ (once more goes back to „Auswahl“) and listen to the keys (see
 * {@link useShortcuts}): Q switches to „Auswahl“, W to „Wand“. Choosing a tool, „Auswahl“
 * included, cancels a begun action (a move, „Ecke verschieben“ or „Wand teilen“), which is
 * a mode of „Auswahl“; the selection stays. Escape takes back one step, the first in its order that
 * does something: such an action, then the first point of a wall, then „Wand“ back to
 * „Auswahl“, then the selection. Each new value of `cancelInputSignal` (with each Rückgängig
 * and Wiederholen) cancels such an action and drops the first point of a wall, so none goes
 * on on another state. The hint text of the status bar shows the hint of the tool or the
 * action that is on, otherwise that of the selection.
 *
 * The action „Löschen“, Entf and Backspace delete the selection and cancel such an action
 * (see {@link useDeleteAction}, which hands its answer to `handleChange` as well). The
 * action „Ecken zusammenfügen“ joins two selected walls in their corner and cancels such an
 * action as well (see {@link useJoinCornersAction}); the action „Bezugsseite“ switches the
 * Reference Side of the selected walls, after the same (see {@link useReferenceSideAction}).
 * With exactly one wall selected, the infobox shows its thickness, height and Reference
 * Side; with „Wand“ on, those of the next wall (see {@link useWallInfobox}).
 *
 * A right click cancels a begun action (a mode or the first point of a wall) like Escape
 * and does nothing else. Otherwise, with „Auswahl“ on a component, it opens the context
 * menu: on a component not selected after selecting exactly it, on a selected one for the
 * whole selection. Its entries run „Löschen“ and „Bezugsseite“, the same as the actions;
 * „Eigenschaften“ is greyed out until the settings dialog of M3. Beside every component it
 * opens nothing and the selection stays.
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
  const corner = useCornerMode({ walls: scene.walls, handleChange });
  const split = useSplitMode({ walls: scene.walls, handleChange });
  /**
   * The modes a click on a hotspot of the selection starts; at most one is on, and its
   * clicks are its points.
   */
  const modes = [move, corner, split];
  const editing = modes.find((mode) => mode.active);

  /** How the action on each kind of hotspot starts, from the click on it. */
  const hotspotActions: HotspotActions = {
    endpoint: (_point, hotspot) => corner.start(hotspot),
    referenceLine: (_point, hotspot) => split.start(hotspot),
    body: (point) => move.start(point),
  };

  /** Cancels a begun mode. Whether one was on. */
  const cancelEdit = () => modes.map((mode) => mode.cancel()).includes(true);

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. A begun mode ends
   * with any choice, also of „Auswahl“ while it is on.
   */
  const switchTo = (next: Tool) => {
    cancelEdit();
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
    group: "tool",
    icon: "select",
    pressed: tool === "selection",
    run: () => switchTo("selection"),
  });
  useAction({
    id: "wall-tool",
    label: "Wand",
    title: "Wand (W)",
    group: "tool",
    icon: "wall",
    pressed: tool === "wall",
    run: () => switchTo(tool === "wall" ? "selection" : "wall"),
  });

  /**
   * What Escape takes back, in this order: a begun mode; the first point of a wall; „Wand“,
   * back to „Auswahl“; the selection. Each says whether it did something.
   */
  const escapeSteps: (() => boolean)[] = [
    cancelEdit,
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
  const deletion = useDeleteAction({ selection, onDelete: cancelEdit, handleChange });
  useJoinCornersAction({ selection, walls: scene.walls, onJoin: cancelEdit, handleChange });
  const referenceSide = useReferenceSideAction({
    selection,
    walls: scene.walls,
    onSwitch: cancelEdit,
    handleChange,
  });
  useWallInfobox({
    selection,
    walls: scene.walls,
    wallTool: tool === "wall" ? wallTool : null,
    onChange: cancelEdit,
    switchReferenceSide: referenceSide.run,
    handleChange,
  });

  // Runs on each new signal, with the tools of that render.
  useEffect(() => {
    wallTool.cancel();
    cancelEdit();
  }, [cancelInputSignal]);

  // A mode on the selection and the wall tool are never on together.
  const hint = editing?.hint ?? wallTool.hint ?? selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  return {
    highlighted: selection.ids,
    preview: tool === "wall" ? wallTool.preview : (editing?.preview ?? selection.preview),
    onPointer: (pointer) => {
      wallTool.onPointer(pointer);
      for (const mode of modes) {
        mode.onPointer(pointer);
      }
    },
    // While a mode is on, its clicks are its points; a click on the selection starts one.
    onPick: (entityId, pointer, hotspots) => {
      if (tool !== "selection" || editing !== undefined) {
        return;
      }
      const hotspot = pointer.shift ? null : actedHotspot(hotspots, selection.ids);
      if (hotspot === null) {
        selection.click(entityId, pointer.shift);
      } else {
        startHotspotAction(hotspotActions, pointer.point, hotspot);
      }
    },
    // While a mode is on, a drag selects nothing.
    onDrag: (drag) => {
      if (tool === "selection" && editing === undefined) {
        selection.drag(drag);
      }
    },
    onContextPick: (entityId) => {
      if (cancelEdit() || wallTool.cancel() || tool !== "selection" || entityId === null) {
        return false;
      }
      if (!selection.ids.has(entityId)) {
        selection.click(entityId, false);
      }
      return true;
    },
    contextMenu: [
      { id: "delete", label: "Löschen", ...deletion },
      { id: "reference-side", label: "Bezugsseite", ...referenceSide },
      // Opens the settings dialog of M3 (see the last ticket of M4L).
      { id: "properties", label: "Eigenschaften", disabled: true, run: () => {} },
    ],
  };
}
