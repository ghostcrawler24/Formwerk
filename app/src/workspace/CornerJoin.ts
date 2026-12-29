import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { lineCrossing } from "../plan/WallPlan";
import { doneAtOnce, useChangeAction } from "./ChangeAction";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";

/**
 * The Edit Action „Schnittpunkt“, done at once: in the Pet Palette at an end of the selection
 * and in the context menu, refused unless two selected walls can meet (see
 * {@link intersectionRefusal}, {@link useIntersectionAction}).
 */
export const INTERSECTION_ACTION: EditActionDescription = {
  id: "intersection",
  name: "Schnittpunkt",
  icon: "intersection",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["endpoint"],
  contextMenu: true,
  refusal: intersectionRefusal,
  topbarOrder: 4,
  use: useIntersectionAction,
};

/**
 * „Schnittpunkt“ (until M3.3 „Ecken zusammenfügen“) of the `selection` of a view, while the
 * calling component is mounted: the action „Schnittpunkt“, on only with exactly two
 * selected walls of `walls` whose axes are not parallel (see {@link intersectionRefusal}),
 * greyed out otherwise. It calls `joinCorners` with both IDs; the core lengthens or shortens
 * both walls up to the intersection of their axes and connects them there, in one Undo Step.
 * Its start, from the Pet Palette or the context menu, joins them as well.
 *
 * It first calls `before`, so an input begun on the selection (a move) stops. The answer of
 * the backend goes to `handleCommand`; the selection stays either way. While the backend
 * joins, a second click does not send the same walls again.
 */
function useIntersectionAction({
  selection,
  walls,
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const intersection = useChangeAction({
    action: {
      id: "intersection",
      icon: INTERSECTION_ACTION.icon,
      label: "Schnittpunkt",
      title: "Schnittpunkt",
    },
    subject: joinableWalls(selection.ids, walls),
    before,
    send: (pair) => backend.joinCorners(pair),
    handleChange: handleCommand,
  });
  return doneAtOnce(intersection.run);
}

/**
 * Why „Schnittpunkt“ is not possible on `selected` of `walls`: not exactly two walls, or
 * two whose axes are parallel in plan; `null` if it is.
 */
export function intersectionRefusal(
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
): string | null {
  const ids = [...selected];
  const pair = ids.map((id) => walls.find((wall) => wall.entityId === id));
  const [first, second] = pair;
  if (pair.length !== 2 || first === undefined || second === undefined) {
    return "Schnittpunkt braucht genau zwei ausgewählte Wände.";
  }
  // Parallel by the kernel's sine (see `PLANE_TOLERANCE`), so that „Schnittpunkt“ is greyed out
  // exactly where the kernel would refuse it.
  if (lineCrossing(first.axis, second.axis) === null) {
    return "Die beiden Wände sind parallel und haben keinen Schnittpunkt.";
  }
  return null;
}

/**
 * The IDs of `selected`, in their order, if they are exactly two walls of `walls` whose
 * axes are not parallel in plan; `null` otherwise.
 */
export function joinableWalls(
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
): [string, string] | null {
  if (intersectionRefusal(selected, walls) !== null) {
    return null;
  }
  const [first, second] = selected;
  return [first, second];
}
