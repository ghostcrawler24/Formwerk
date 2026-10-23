import { useBackend } from "../backend/BackendContext";
import type { SceneWall } from "../backend/BackendClient";
import { useChangeAction, type ChangeCommand } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/**
 * „Bezugsseite umschalten“ of the selected walls of a view, while the calling component is
 * mounted: the action „Bezugsseite“, greyed out while no wall of `walls` is selected. It
 * calls `switchReferenceSides` once with all selected walls, which go from `left` to
 * `center` to `right` and back to `left`, their bodies staying where they are; it is one
 * Undo Step. Selected components that are no walls stay out of it.
 *
 * It first calls `onSwitch`, so an input begun on the selection (a move, a corner move)
 * stops. The answer of the backend goes to `handleChange`; the selection stays, as the walls
 * stay where they are. While the backend switches, a second click does not send the same
 * walls again. Returns the switch, e.g. for the context menu of the floor plan.
 */
export function useReferenceSideAction({
  selection,
  walls,
  onSwitch,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  onSwitch: () => void;
  handleChange: ChangeHandler;
}): ChangeCommand {
  const backend = useBackend();
  const selectedWalls = walls
    .map((wall) => wall.entityId)
    .filter((entityId) => selection.ids.has(entityId));
  return useChangeAction({
    action: {
      id: "reference-side",
      icon: "reference-side",
      label: "Bezugsseite",
      title: "Bezugsseite: links, Mitte, rechts",
    },
    subject: selectedWalls.length === 0 ? null : selectedWalls,
    before: onSwitch,
    send: (wallIds) => backend.switchReferenceSides(wallIds),
    handleChange,
  });
}
