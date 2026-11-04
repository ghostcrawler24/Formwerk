import { useBackend } from "../backend/BackendContext";
import { doneAtOnce } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „In Wand einpassen“ (#347), done at once, on the body of a selected window
 * or door and in the context menu of an opening; refused for an opening that fits its wall
 * (it carries no warning, see `SceneOpening.warning`). It stands last among the actions of
 * openings (see {@link useFitAction}).
 */
export const FIT_ACTION: EditActionDescription = {
  id: "fit",
  name: "In Wand einpassen",
  icon: "fit-to-wall",
  shortcut: null,
  hotspots: ["body"],
  forOpenings: true,
  contextMenu: true,
  refusal: (selection, _walls, place) =>
    (place?.openings ?? []).some(({ entityId, warning }) => selection.has(entityId) && warning)
      ? null
      : "Die Öffnung passt in ihre Wand.",
  use: useFitAction,
};

/**
 * „In Wand einpassen“ of the openings selected in a view: those that do not fit their walls
 * are shifted into them and shrunk only where shifting does not reach, the anchor staying,
 * through `BackendClient` in one change. It first calls `before`, so an input begun on the
 * selection stops; the answer of the backend goes to `handleCommand`, and the selection stays.
 * Its start, from the Pet Palette or the context menu, does it.
 */
function useFitAction({
  selection,
  openings = [],
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const ids = openings
    .filter(({ entityId, warning }) => warning && selection.ids.has(entityId))
    .map(({ entityId }) => entityId);
  return doneAtOnce(() => {
    if (ids.length === 0) {
      return;
    }
    before();
    void backend.fitOpenings(ids).then(handleCommand);
  });
}
