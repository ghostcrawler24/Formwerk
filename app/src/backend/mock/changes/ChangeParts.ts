import type { ParameterDefinition, ParameterSetting, ParameterValue } from "../../BackendClient";
import { mockSettingProblem } from "../Attributes";
import { changedTo, invalid, type MockChange, type MockProjectState } from "../MockProject";
import { changeOpenings, isDoor, openingParameters } from "../OpeningSettings";
import { MOCK_DOOR_PARAMETERS } from "../Doors";
import { MOCK_WINDOW_PARAMETERS } from "../Openings";
import {
  findPart,
  openingOf,
  PART,
  partHasNoType,
  partParameters,
  type MockPart,
} from "../PartDetails";
import { TYPE_REF } from "../OpeningTypes";

/** Key of the description, the only value a promoted detail has of its own. */
const DESCRIPTION = "description";

/** The parameter list of the window, door or promoted detail `id` of `state`. */
export function openingOrPartParameters(
  state: MockProjectState,
  id: string,
): readonly ParameterDefinition[] {
  const part = findPart(state, id);
  if (part !== null) {
    return partParameters(part.detail);
  }
  return isDoor(state, id) ? MOCK_DOOR_PARAMETERS : MOCK_WINDOW_PARAMETERS;
}

/** The values of the promoted detail `part`: those of its opening, its name and its description. */
export function partValuesOf(
  state: MockProjectState,
  { id, hostId, detail }: MockPart,
): Record<string, ParameterValue | null> | null {
  const values = openingParameters(state, hostId);
  return values === null
    ? null
    : {
        ...values,
        [PART]: detail.name,
        [DESCRIPTION]: state.parameters.get(id)?.[DESCRIPTION] ?? null,
      };
}

/**
 * „Einstellungen ändern“ of `entityIds`, promoted details and perhaps openings, like the kernel
 * (#647): the values of a detail are those of its opening, so a detail and its window chosen
 * together change once; only the description is its own. A type is one of the whole opening.
 */
export function changeParts(entityIds: string[], settings: ParameterSetting[]): MockChange {
  return (state, numbers) => {
    for (const id of entityIds) {
      const part = findPart(state, id);
      const list = openingOrPartParameters(state, id);
      const owner = part !== null ? "a part" : isDoor(state, id) ? "a door" : "a window";
      for (const setting of settings) {
        if (part !== null && setting.key === TYPE_REF) {
          return invalid(partHasNoType(part));
        }
        const readOnly = list.find(({ key }) => key === setting.key)?.readOnly === true;
        if (readOnly && setting.value !== null) {
          return invalid(`invalid change: ${setting.key} of ${owner} is computed and cannot be set`);
        }
        const problem = readOnly ? null : mockSettingProblem(list, setting, owner);
        if (problem !== null) {
          return invalid(`invalid change: ${problem}`);
        }
      }
    }
    const openings = [...new Set(entityIds.map((id) => openingOf(state, id)))];
    // The description of an opening chosen itself; that of a detail is written below.
    const describes = settings.filter(({ key }) => key === DESCRIPTION);
    const chosen = openings.filter((id) => entityIds.includes(id));
    let next = state;
    for (const [ids, own] of [
      [openings, settings.filter(({ key }) => key !== DESCRIPTION)],
      [chosen, describes],
    ] as const) {
      if (ids.length === 0 || own.length === 0) {
        continue;
      }
      const outcome = changeOpenings([...ids], [...own])(next, numbers);
      if (outcome.status !== "changed") {
        return outcome;
      }
      next = outcome.state;
    }
    if (describes.length > 0) {
      const parameters = new Map(next.parameters);
      const text = describes.at(-1)!.value;
      for (const id of entityIds.filter((id) => findPart(state, id) !== null)) {
        parameters.set(id, { [DESCRIPTION]: text === "" ? null : text });
      }
      next = { ...next, parameters };
    }
    return changedTo(next);
  };
}
