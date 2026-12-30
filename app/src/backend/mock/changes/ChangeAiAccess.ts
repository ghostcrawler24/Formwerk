import type { AiAccess, ComponentEntry } from "../../BackendClient";
import { mockComponentList } from "../../MockComponents";
import { changedTo, invalid, type MockChange } from "../MockProject";

/**
 * „AI Access ändern“ (#225): the components `entityIds` of the Bauteil-Liste (with the entries
 * `listed` the folder gives, see `mockComponentList`) get `access`; no ID or one the list
 * lacks is an error, like in the core.
 */
export function changeAiAccess(
  entityIds: string[],
  access: AiAccess,
  listed: readonly ComponentEntry[] | undefined,
): MockChange {
  return (state) => {
    const known = new Set(
      mockComponentList(state.project, listed, state.lockedForAi, state.stairs).map(({ id }) => id),
    );
    const unknown = entityIds.find((id) => !known.has(id));
    if (entityIds.length === 0 || unknown !== undefined) {
      return invalid(
        `Die Änderung ist ungültig: ${unknown ?? "kein Bauteil"} is no 3D Object of the project`,
      );
    }
    const lockedForAi = new Set(state.lockedForAi);
    for (const id of entityIds) {
      if (access === "locked") {
        lockedForAi.add(id);
      } else {
        lockedForAi.delete(id);
      }
    }
    return changedTo({ ...state, lockedForAi });
  };
}
