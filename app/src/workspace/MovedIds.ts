import { useState } from "react";

import type { MovedId, ProjectState } from "../backend/BackendClient";
import { sameMoves } from "./BranchViews";

const NOTHING_MOVED: readonly MovedId[] = [];

/**
 * The IDs the last merge of the open project moved (#579): `movedIds` as long as `project` is open,
 * and `justMoved`, the same only in the render that sees them first, to take along what is kept by
 * an ID. They count once: a view may have an old one again afterwards.
 */
export function useMovedIds(project: Pick<ProjectState, "movedIds">): {
  readonly movedIds: readonly MovedId[];
  readonly justMoved: readonly MovedId[];
} {
  const [movedIds, setMovedIds] = useState(() => project.movedIds ?? NOTHING_MOVED);
  const justMoved =
    project.movedIds !== undefined && !sameMoves(project.movedIds, movedIds)
      ? project.movedIds
      : NOTHING_MOVED;
  if (justMoved !== NOTHING_MOVED) {
    setMovedIds(justMoved);
  }
  return { movedIds, justMoved };
}
