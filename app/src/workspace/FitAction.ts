import type { SceneOpening } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { doneAtOnce } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „In Wand einpassen“ (#347), done at once, on the body of a selected window
 * or door and in the context menu of an opening; refused (greyed out) for an opening that lies
 * whole in its wall (it has no `SceneOpening.protrudes`, ADR 0018). It stands last among the
 * actions of openings (see {@link useFitAction}).
 */
export const FIT_ACTION: EditActionDescription = {
  id: "fit",
  name: "In Wand einpassen",
  icon: "fit-to-wall",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  contextMenu: true,
  refusal: (selection, _walls, place) =>
    (place?.openings ?? []).some(
      (opening) => selection.has(opening.entityId) && protrudes(opening),
    )
      ? null
      : "Die Öffnung passt in ihre Wand.",
  use: useFitAction,
};

/**
 * Whether `opening` reaches beyond its wall in any direction (ADR 0018): the scene names the
 * directions only then, never none.
 */
export function protrudes(opening: Pick<SceneOpening, "protrudes">): boolean {
  return opening.protrudes != null;
}

/**
 * „In Wand einpassen“ of the openings selected in a view: those that reach beyond their walls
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
    .filter((opening) => protrudes(opening) && selection.ids.has(opening.entityId))
    .map(({ entityId }) => entityId);
  return doneAtOnce(() => {
    if (ids.length === 0) {
      return;
    }
    before();
    void backend.fitOpenings(ids).then(handleCommand);
  });
}
