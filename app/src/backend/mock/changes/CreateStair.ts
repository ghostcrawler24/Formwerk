import type { NewStair } from "../../BackendClient";
import { conditionError } from "../Conditions";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "../MockProject";
import { newParameters } from "../PresetFallbacks";
import {
  MOCK_STAIR_PARAMETERS,
  stairSettingError,
  standardStairValues,
} from "../StairParameters";
import {
  stairErrors,
  stairLockErrors,
  stairsOf,
  withStairs,
  type MockStair,
} from "../Stairs";

/**
 * „Treppe anlegen“ (#604) like the core: the next stair ID, the Walking Line as sent, its Storeys
 * and the settings of `stair` over the standard values of a new stair. What the presets name and
 * the project lacks falls back, with the core's notice (see `newParameters`); a setting that does
 * not apply is invalid, and the kernel's Validation Errors block it. No scene draws the stair.
 */
export function createStair(stair: NewStair): MockChange {
  return (state, numbers) => {
    const { settings, notice } = newParameters(
      "stair",
      MOCK_STAIR_PARAMETERS,
      stair.parameters,
      state,
    );
    for (const setting of settings) {
      const message = stairSettingError(setting);
      if (message !== null) {
        return invalid(message);
      }
    }
    const ids = stairsOf(state).map(({ id }) => id);
    const number = highestNumber(ids, "stair", numbers.stair ?? 0) + 1;
    const id = numberedId("stair", number);
    const created: MockStair = {
      id,
      walkingLine: stair.walkingLine.map(([x, y]) => [x, y] as const),
      values: {
        ...standardStairValues(state.attributes),
        ...Object.fromEntries(
          settings
            .filter(({ key }) => !isComputed(key))
            .map(({ key, value }) => [key, value]),
        ),
        baseStorey: stair.baseStorey,
        topStorey: stair.topStorey,
      },
    };
    const inapplicable = conditionError(MOCK_STAIR_PARAMETERS, created.values, id, settings);
    if (inapplicable !== null) {
      return invalid(inapplicable);
    }
    const after = withStairs(state, [...stairsOf(state), created]);
    const errors = [...stairLockErrors(state.attributes, [created]), ...stairErrors(after, [id])];
    return errors.length > 0
      ? blockedBy(errors)
      : changedTo(after, { numbers: { stair: number }, notice });
  };
}

/** Whether the value of the stair parameter `key` is computed and so has no place in a stair. */
function isComputed(key: string): boolean {
  return MOCK_STAIR_PARAMETERS.some(
    (parameter) => parameter.key === key && parameter.readOnly === true,
  );
}
