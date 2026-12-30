import type { ProjectState } from "../../BackendClient";
import { entityIdsOf, invalid, type MockChange, type MockProjectState } from "../MockProject";
import { listedComponents } from "../Undrawn";
import { copiesOnStoreys } from "./MoveToStoreys";

/**
 * The Zwischenablage of the mock (#325): the walls and slabs `entityIds` of `project`, the
 * project state when they were copied, so they paste as they were then.
 */
export interface MockClipboard {
  readonly project: ProjectState;
  readonly entityIds: readonly string[];
}

/**
 * „Kopieren“ of `selected` of `state` into a {@link MockClipboard}, or the kernel's text for what
 * it cannot take: none, a Subblock without a host listed, or an ID the mock does not know.
 */
export function copyToClipboard(
  state: Pick<MockProjectState, "project" | "components">,
  selected: readonly string[],
): MockClipboard | string {
  if (selected.length === 0) {
    return "invalid change: copying needs at least one 3D Object";
  }
  const { project } = state;
  const entityIds = listedComponents(state, selected, "goes to another storey");
  if (typeof entityIds === "string") {
    return entityIds;
  }
  const known = new Set(entityIdsOf(project));
  const unknown = entityIds.find((id) => !known.has(id));
  if (unknown !== undefined) {
    return `invalid change: ${unknown} is no 3D Object of the project`;
  }
  return { project, entityIds: [...new Set(entityIds)] };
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
    return copiesOnStoreys(clipboard.project, clipboard.entityIds, [storey])(state, numbers);
  };
}
