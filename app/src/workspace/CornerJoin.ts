import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useChangeAction, type ChangeCommand } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/**
 * Below this sine of the angle between two axes they count as parallel, as in the kernel
 * (`PARALLEL_SINE` in `crates/project-kernel/src/corner_join.rs`), so that „Schnittpunkt“
 * is greyed out exactly where the kernel would refuse it; change both together.
 */
const PARALLEL_SINE = 1e-9;

/**
 * „Schnittpunkt“ (until M3.3 „Ecken zusammenfügen“) of the `selection` of a view, while the
 * calling component is mounted: the action „Schnittpunkt“, on only with exactly two
 * selected walls of `walls` whose axes are not parallel (see {@link intersectionRefusal}),
 * greyed out otherwise. It calls `joinCorners` with both IDs; the core lengthens or shortens
 * both walls up to the intersection of their axes and connects them there, in one Undo Step.
 * Returns it for the Pet Palette and the context menu as well; {@link intersectionRefusal}
 * says why it is greyed out.
 *
 * It first calls `onJoin`, so an input begun on the selection (a move) stops. The answer
 * of the backend goes to `handleChange`; the selection stays either way. While the backend
 * joins, a second click does not send the same walls again.
 */
export function useIntersectionAction({
  selection,
  walls,
  onJoin,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  onJoin: () => void;
  handleChange: ChangeHandler;
}): ChangeCommand {
  const backend = useBackend();
  return useChangeAction({
    action: { id: "intersection", label: "Schnittpunkt", title: "Schnittpunkt" },
    subject: joinableWalls(selection.ids, walls),
    before: onJoin,
    send: (pair) => backend.joinCorners(pair),
    handleChange,
  });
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
  const direction = ({ axis: [start, end] }: SceneWall) => [end[0] - start[0], end[1] - start[1]];
  const [ax, ay] = direction(first);
  const [bx, by] = direction(second);
  const cross = ax * by - ay * bx;
  if (Math.abs(cross) <= PARALLEL_SINE * Math.hypot(ax, ay) * Math.hypot(bx, by)) {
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
