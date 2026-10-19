import { useRef } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import type { Selection } from "./Selection";

/** Below this sine of the angle between two axes they count as parallel, as in the kernel. */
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
  // While the backend joins.
  const joining = useRef(false);
  const pair = joinableWalls(selection.ids, walls);

  async function joinCorners(wallIds: string[]): Promise<void> {
    joining.current = true;
    try {
      handleChange(await backend.joinCorners(wallIds));
    } finally {
      joining.current = false;
    }
  }

  useAction({
    id: "join-corners",
    label: "Ecken zusammenfügen",
    title: "Ecken zusammenfügen",
    disabled: pair === null,
    run: () => {
      if (pair === null || joining.current) {
        return;
      }
      onJoin();
      void joinCorners(pair);
    },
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
