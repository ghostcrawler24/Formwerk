/*
 * The conditions of parameters in the mock: a setting that does not apply to the component as
 * it is after the change, like the kernel's `check_condition`.
 */

import type { ParameterDefinition, ParameterSetting, ParameterValue } from "../BackendClient";

/**
 * The kernel's error of the first of `settings` with a value whose condition in `parameters`
 * does not hold with `values`, those of the component `id` after the change; `null` if all
 * apply.
 */
export function conditionError(
  parameters: readonly ParameterDefinition[],
  values: Readonly<Record<string, ParameterValue | null>>,
  id: string,
  settings: readonly ParameterSetting[],
): string | null {
  for (const { key, value } of settings) {
    const condition = parameters.find((parameter) => parameter.key === key)?.condition ?? null;
    if (value === null || condition === null) {
      continue;
    }
    const other = values[condition.key] ?? null;
    if (condition.values.includes(other) === condition.negated) {
      const shown = other === null ? "none" : String(other);
      return `invalid change: ${key} does not apply to ${id} with ${condition.key} ${shown}`;
    }
  }
  return null;
}

/**
 * The settings of `settings` for a new component with the parameter list `parameters` that
 * apply with the others, like the kernel's `applicable_settings`: left out are an empty value
 * of a parameter that cannot be empty and a parameter whose condition does not hold with the
 * value `settings` give the other one; a condition on one they lack is no reason.
 */
export function applicableSettings(
  parameters: readonly ParameterDefinition[],
  settings: readonly ParameterSetting[],
): ParameterSetting[] {
  return settings.filter(({ key, value }) => {
    const parameter = parameters.find((candidate) => candidate.key === key);
    if (parameter === undefined) {
      return true;
    }
    if (value === null && !parameter.optional) {
      return false;
    }
    const { condition } = parameter;
    const other = settings.find((setting) => setting.key === condition?.key);
    return (
      condition === null ||
      other === undefined ||
      condition.values.includes(other.value) !== condition.negated
    );
  });
}
