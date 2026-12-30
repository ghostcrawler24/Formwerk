import type { MockCopySource } from "../HostedCopies";
import { entityIdsOf, invalid, type MockChange } from "../MockProject";
import { listedComponents } from "../Undrawn";
import { copiesOnStoreys } from "./MoveToStoreys";

/**
 * The Zwischenablage of the mock (#325): the walls and slabs `entityIds` of `source`, the
 * state of the project when they were copied, so they paste as they were then with what sits in
 * them.
 */
export interface MockClipboard {
  readonly source: MockCopySource;
  readonly entityIds: readonly string[];
}

/**
 * „Kopieren“ of `selected` of `state` into a {@link MockClipboard}, or the kernel's text for what
 * it cannot take: none, a Subblock without a host listed, or an ID the mock does not know.
 */
export function copyToClipboard(
  state: MockCopySource,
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
  return { source: state, entityIds: [...new Set(entityIds)] };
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
    return copiesOnStoreys(clipboard.source, clipboard.entityIds, [storey])(state, numbers);
  };
}
