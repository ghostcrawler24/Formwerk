import { useEffect, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportDrag,
  ViewportHotspot,
  ViewportPointer,
} from "../viewport";
import type { ChangeHandler } from "./Changes";
import { useCornerMode } from "./CornerMode";
import { useJoinCornersAction } from "./CornerJoin";
import { useDeleteAction } from "./Deletion";
import { useEdgeOffset } from "./EdgeOffset";
import { useMoveMode } from "./MoveMode";
import {
  usePetPalette,
  type OpenPalette,
  type PaletteActionId,
  type PaletteEntry,
} from "./PetPalette";
import { useReferenceSideAction } from "./ReferenceSide";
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
   * the rectangle being dragged, the line and outlines of a move, the wall with an offset
   * edge or the wall with the new end of a corner move.
   */
  readonly preview: readonly PreviewShape[];
  /** The open Pet Palette, which the view shows at the pointer; `null` while it is closed. */
  readonly palette: OpenPalette | null;
  /** Chooses the entry `entry` of the open Pet Palette: closes it and starts its action. */
  readonly choose: (entry: PaletteEntry) => void;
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
}

/**
 * The tools of the floor plan of the Storey `storeyId`, which shows `scene`: the tool
 * model, the selection and the Pet Palette, outside the viewport, so that another view (the
 * 3D view of M3) can take them over. „Auswahl“ is on until another tool is chosen; with it a
 * click or a rectangle selects (see {@link useSelection}). A click without Shift on a
 * selected component opens the Pet Palette at the pointer instead (see
 * {@link usePetPalette}) with the actions possible at the hotspot it hits; its entry
 * „Verschieben“ starts the mode „Verschieben“ from that click, whose next click is the
 * target point (see {@link useMoveMode}); „Kante versetzen“ on a long edge of a wall starts
 * the mode of that name, whose next click is the new position of the edge (see
 * {@link useEdgeOffset}); „Ecke verschieben“ on an end point of a wall's axis starts the
 * mode of that name, whose next click is the new end (see {@link useCornerMode}). With
 * „Wand“ two clicks make a wall (see {@link useWallTool}); switching it on clears the
 * selection. The answers of the backend to their changes go to `handleChange`.
 *
 * While the calling component is mounted, the tools offer themselves as the actions
 * „Auswahl“ and „Wand“ (once more goes back to „Auswahl“) and listen to the keys (see
 * {@link useShortcuts}): Q switches to „Auswahl“, W to „Wand“. Choosing a tool, „Auswahl“
 * included, closes the palette and cancels an action begun from it (a move, „Kante
 * versetzen“ or „Ecke verschieben“), which is a mode of „Auswahl“. Escape takes back one
 * step, the first in its order that does something: the open palette or such an action,
 * then the first point of a wall, then „Wand“ back to „Auswahl“, then the selection. A
 * click in the plan while the palette is open only closes it; the selection stays. Each new value of `cancelInputSignal` (with each Rückgängig and
 * Wiederholen) closes the palette, cancels such an action and drops the first point of a
 * wall, so none goes on on another state. The hint text of the status bar shows the hint of
 * the tool or the action that is on, otherwise that of the selection.
 *
 * The action „Löschen“, Entf and Backspace delete the selection, close the palette and
 * cancel such an action (see {@link useDeleteAction}, which hands its answer to
 * `handleChange` as well). The action „Ecken zusammenfügen“ joins two selected walls in
 * their corner and closes the palette and cancels such an action as well (see
 * {@link useJoinCornersAction}); the action „Bezugsseite“ switches the Reference Side of
 * the selected walls, after the same (see {@link useReferenceSideAction}).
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
  const edgeOffset = useEdgeOffset({ handleChange });
  const corner = useCornerMode({ walls: scene.walls, handleChange });
  /**
   * The modes the entries of the Pet Palette start; at most one is on, and its clicks are
   * its points.
   */
  const modes = [move, edgeOffset, corner];
  const editing = modes.find((mode) => mode.active);
  const palette = usePetPalette();

  /**
   * How each action of the Pet Palette starts, from the click `point` that opened the
   * palette on the hotspot of its entry.
   */
  const startAction: Record<
    PaletteActionId,
    (point: ProjectPoint, hotspot: ViewportHotspot) => void
  > = {
    move: (point) => move.start(point),
    "offset-edge": (point, hotspot) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === hotspot.entityId);
      if (hotspot.kind === "edge" && wall !== undefined) {
        edgeOffset.start(wall, hotspot.side, point);
      }
    },
    corner: (_point, hotspot) => corner.start(hotspot),
  };

  /** Closes the palette and cancels a mode begun from it. Whether either was on. */
  const cancelEdit = () => {
    const closed = palette.close();
    const cancelled = modes.map((mode) => mode.cancel());
    return closed || cancelled.includes(true);
  };

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. The palette and a
   * mode begun from it end with any choice, also of „Auswahl“ while it is on.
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
   * What Escape takes back, in this order: the open palette or a mode begun from it; the
   * first point of a wall; „Wand“, back to „Auswahl“; the selection. Each says
   * whether it did something.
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
  useDeleteAction({ selection, onDelete: cancelEdit, handleChange });
  useJoinCornersAction({ selection, walls: scene.walls, onJoin: cancelEdit, handleChange });
  useReferenceSideAction({ selection, walls: scene.walls, onSwitch: cancelEdit, handleChange });

  // Runs on each new signal, with the tools of that render.
  useEffect(() => {
    wallTool.cancel();
    cancelEdit();
  }, [cancelInputSignal]);

  // A mode of the palette and the wall tool are never on together.
  const hint = editing?.hint ?? wallTool.hint ?? selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  return {
    highlighted: selection.ids,
    preview: tool === "wall" ? wallTool.preview : (editing?.preview ?? selection.preview),
    palette: palette.open,
    choose: (entry) => {
      const open = palette.open;
      palette.close();
      if (open !== null) {
        startAction[entry.id](open.point, entry.hotspot);
      }
    },
    onPointer: (pointer) => {
      wallTool.onPointer(pointer);
      for (const mode of modes) {
        mode.onPointer(pointer);
      }
    },
    // While a mode of the palette is on, its clicks are its points; while the palette is
    // open, a click only closes it; a click on the selection opens it.
    onPick: (entityId, pointer, hotspots) => {
      if (tool !== "selection" || editing !== undefined || palette.close()) {
        return;
      }
      if (pointer.shift || !palette.openAt(pointer, hotspots, selection.ids)) {
        selection.click(entityId, pointer.shift);
      }
    },
    // A drag closes the palette; while a mode of the palette is on, it selects nothing.
    onDrag: (drag) => {
      palette.close();
      if (tool === "selection" && editing === undefined) {
        selection.drag(drag);
      }
    },
  };
}
