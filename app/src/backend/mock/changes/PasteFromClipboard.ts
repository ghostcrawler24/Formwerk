import { idsOfCopies, type MockCopySource } from "../HostedCopies";
import { invalid, objectIdsOf, type MockChange } from "../MockProject";
import { stairsOf, together } from "../Stairs";
import { listedComponents, undrawnAmong } from "../Undrawn";
import { pasteStairs } from "./EditStairs";
import { copiesOnStoreys } from "./MoveToStoreys";

/**
 * The Zwischenablage of the mock (#325): the Blocks `entityIds` of `source`, also those no scene
 * draws, in the order of the selection, and the state of the project when they were copied, so they
 * paste as they were then with what sits in them.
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
  const entityIds = listedComponents(state, selected, "goes to another storey");
  if (typeof entityIds === "string") {
    return entityIds;
  }
  const known = new Set([
    ...objectIdsOf(state),
    ...undrawnAmong(state.components).map(({ id }) => id),
  ]);
  const unknown = entityIds.find((id) => !known.has(id));
  if (unknown !== undefined) {
    return `invalid change: ${unknown} is no 3D Object of the project`;
  }
  return { source: state, entityIds: [...new Set(entityIds)] };
}

/**
 * „Einfügen“ of `clipboard` on the Storey `storey`, like the kernel's: copies as with „Auf
 * Geschoss kopieren“ to that one Storey, of the components as they were when copied; the
 * kernel's text for a Storey the project lacks. The IDs go in the order of the selection, also with
 * stairs among the others (#604).
 */
export function pasteFromClipboard(clipboard: MockClipboard, storey: string): MockChange {
  return (state, numbers) => {
    if (!state.project.storeys.some((candidate) => candidate.id === storey)) {
      return invalid(`invalid change: there is no Storey ${storey}`);
    }
    const { source, entityIds } = clipboard;
    const ids = idsOfCopies(state, source, entityIds, 1, numbers);
    const stairs = stairsOf(source).filter(({ id }) => entityIds.includes(id));
    const rest = entityIds.filter((id) => !stairs.some((stair) => stair.id === id));
    const others: MockChange = copiesOnStoreys(source, rest, [storey], ids);
    if (stairs.length === 0) {
      return others(state, numbers);
    }
    const pasted = pasteStairs(stairs, storey, source, ids);
    return (rest.length === 0 ? pasted : together(others, pasted))(state, numbers);
  };
}
