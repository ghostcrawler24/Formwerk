import { useBackend } from "../backend/BackendContext";
import { doneAtOnce, useChangeAction } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „Bezugsseite“, done at once: in the context menu, greyed out without a
 * selected wall (see {@link useReferenceSideAction}).
 */
export const REFERENCE_SIDE_ACTION: EditActionDescription = {
  id: "reference-side",
  name: "Bezugsseite",
  icon: "reference-side",
  shortcut: null,
  kinds: ["wall"],
  hotspots: [],
  contextMenu: true,
  refusal: (selection, walls) =>
    walls.some((wall) => selection.has(wall.entityId)) ? null : "Keine Wand ausgewählt.",
  topbarOrder: 6,
  use: useReferenceSideAction,
};

/**
 * „Bezugsseite umschalten“ of the selected walls of a view, while the calling component is
 * mounted: the action „Bezugsseite“, greyed out while no wall of `walls` is selected. It
 * calls `switchReferenceSides` once with all selected walls, which go from `left` to
 * `center` to `right` and back to `left`, their bodies staying where they are; it is one
 * Undo Step. Selected components that are no walls stay out of it.
 *
 * It first calls `before`, so an input begun on the selection (a move, a corner move) stops.
 * The answer of the backend goes to `handleCommand`; the selection stays, as the walls stay
 * where they are. While the backend switches, a second click does not send the same walls
 * again. Its start, e.g. from the context menu or the infobox, switches as well.
 */
function useReferenceSideAction({
  selection,
  walls,
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const selectedWalls = walls
    .map((wall) => wall.entityId)
    .filter((entityId) => selection.ids.has(entityId));
  const switchSides = useChangeAction({
    action: {
      id: "reference-side",
      icon: REFERENCE_SIDE_ACTION.icon,
      label: "Bezugsseite",
      title: "Bezugsseite: links, Mitte, rechts",
    },
    subject: selectedWalls.length === 0 ? null : selectedWalls,
    before,
    send: (wallIds) => backend.switchReferenceSides(wallIds),
    handleChange: handleCommand,
  });
  return doneAtOnce(switchSides.run);
}
