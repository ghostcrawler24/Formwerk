import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useChangeAction } from "./ChangeAction";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/**
 * Below this sine of the angle between two axes they count as parallel, as in the kernel
 * (`PARALLEL_SINE` in `crates/project-kernel/src/corner_join.rs`), so that „Ecken
 * zusammenfügen“ is greyed out exactly where the kernel would refuse it; change both together.
 */
const PARALLEL_SINE = 1e-9;

/**
 * „Ecken zusammenfügen“ of the `selection` of a view, while the calling component is
 * mounted: the action „Ecken zusammenfügen“, on only with exactly two selected walls of
 * `walls` whose axes are not parallel (see {@link joinableWalls}), greyed out otherwise.
 * It calls `joinCorners` with both IDs; the core lengthens or shortens both walls up to the
 * intersection of their axes and connects them there, in one Undo Step.
 *
 * It first calls `onJoin`, so an input begun on the selection (a move) stops. The answer
 * of the backend goes to `handleChange`; the selection stays either way. While the backend
 * joins, a second click does not send the same walls again.
 */
export function useJoinCornersAction({
  selection,
  walls,
  onJoin,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  onJoin: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  useChangeAction({
    action: { id: "join-corners", label: "Ecken zusammenfügen", title: "Ecken zusammenfügen" },
    subject: joinableWalls(selection.ids, walls),
    before: onJoin,
    send: (pair) => backend.joinCorners(pair),
    handleChange,
  });
}

/**
 * The IDs of `selected`, in their order, if they are exactly two walls of `walls` whose
 * axes are not parallel in plan; `null` otherwise.
 */
export function joinableWalls(
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
): [string, string] | null {
  const ids = [...selected];
  if (ids.length !== 2) {
    return null;
  }
  const [first, second] = ids.map((id) => walls.find((wall) => wall.entityId === id));
  if (first === undefined || second === undefined) {
    return null;
  }
  const direction = ({ axis: [start, end] }: SceneWall) => [end[0] - start[0], end[1] - start[1]];
  const [ax, ay] = direction(first);
  const [bx, by] = direction(second);
  const cross = ax * by - ay * bx;
  if (Math.abs(cross) <= PARALLEL_SINE * Math.hypot(ax, ay) * Math.hypot(bx, by)) {
    return null;
  }
  return [first.entityId, second.entityId];
}
