import { invalid, objectIdsOf, type MockChange, type MockProjectState } from "../MockProject";
import { stairsOf, together, type MockStair } from "../Stairs";
import { pasteStairs } from "./EditStairs";
import { copiesOnStoreys } from "./MoveToStoreys";

/**
 * The Zwischenablage of the mock (#325): the walls and slabs `entityIds` of `project`, the
 * project state when they were copied, with its `parameters`, so they paste as they were then, and
 * the stairs among them (#604).
 */
export interface MockClipboard extends Pick<MockProjectState, "project" | "parameters"> {
  readonly entityIds: readonly string[];
  readonly stairs: readonly MockStair[];
}

/**
 * „Kopieren“ of `entityIds` of the project in `state` into a {@link MockClipboard}, or the
 * kernel's text for what it cannot take: none, or an ID the mock does not know.
 */
export function copyToClipboard(
  state: Pick<MockProjectState, "project" | "parameters" | "stairs">,
  entityIds: readonly string[],
): MockClipboard | string {
  if (entityIds.length === 0) {
    return "invalid change: copying needs at least one 3D Object";
  }
  const known = new Set(objectIdsOf(state));
  const unknown = entityIds.find((id) => !known.has(id));
  if (unknown !== undefined) {
    return `invalid change: ${unknown} is no 3D Object of the project`;
  }
  const stairs = stairsOf(state).filter(({ id }) => entityIds.includes(id));
  return {
    project: state.project,
    parameters: state.parameters,
    entityIds: [...new Set(entityIds)].filter((id) => !stairs.some((stair) => stair.id === id)),
    stairs,
  };
}

/**
 * „Einfügen“ of `clipboard` on the Storey `storey`, like the kernel's: copies as with „Auf
 * Geschoss kopieren“ to that one Storey, of the components as they were when copied; the
 * kernel's text for a Storey the project lacks.
 */
export function pasteFromClipboard(clipboard: MockClipboard, storey: string): MockChange {
  return (state, numbers) => {
    if (!state.project.storeys.some((candidate) => candidate.id === storey)) {
      return invalid(`invalid change: there is no Storey ${storey}`);
    }
    const { entityIds, stairs } = clipboard;
    const others: MockChange = copiesOnStoreys(clipboard, entityIds, [storey]);
    if (stairs.length === 0) {
      return others(state, numbers);
    }
    return entityIds.length === 0
      ? pasteStairs(stairs, storey)(state, numbers)
      : together(others, pasteStairs(stairs, storey))(state, numbers);
  };
}
