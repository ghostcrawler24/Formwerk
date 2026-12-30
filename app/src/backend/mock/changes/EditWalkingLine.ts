import type { WalkingLineEdit } from "../../BackendClient";
import { editedWalkingLine } from "../../../plan/WalkingLine";
import { invalid, type MockChange } from "../MockProject";
import { findStair } from "../Stairs";
import { withChanged } from "./EditStairs";

/**
 * „Lauflinie bearbeiten“ (#610) like the core: the operation of `edit` done to the Walking Line of
 * its stair, whose values stay. No stair, a point or piece the line lacks and one of its last two
 * points deleted are invalid; the kernel's Validation Errors of the stair block it.
 */
export function editWalkingLine({ stairId, operation }: WalkingLineEdit): MockChange {
  return (state) => {
    const stair = findStair(state, stairId);
    if (stair === undefined) {
      return invalid(`invalid change: ${stairId} is no stair`);
    }
    const walkingLine = editedWalkingLine(stair.walkingLine, operation);
    if (walkingLine !== null) {
      return withChanged(state, [{ ...stair, walkingLine }]);
    }
    if (operation.kind === "insertPoint") {
      return invalid(
        `invalid change: ${stairId} has no piece ${operation.segment} in its Walking Line`,
      );
    }
    return invalid(
      operation.index < stair.walkingLine.length
        ? `invalid change: at least 2 points must stay in the Walking Line of ${stairId}`
        : `invalid change: ${stairId} has no point ${operation.index} in its Walking Line`,
    );
  };
}
