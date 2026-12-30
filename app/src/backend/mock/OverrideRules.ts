/*
 * The Override-Regeln (#590) in the mock, like the core (`override_rules.rs`): entries of the
 * project that connect a Criteria Set with a look for what it hits. Which draw, and in which
 * order, holds for the session in the open project and writes nothing; a later rule goes before
 * an earlier one, field by field.
 */

import type { Criterion, ProjectIdAlias } from "../BackendClient";
import { over, type MockAppearance } from "./Appearance";
import type { MockAttributeEntry, MockAttributes } from "./Attributes";
import { drawnComponentProperties } from "./ComponentProperties";
import { criterionHolds, withRecordId } from "./Criteria";
import type { MockProjectState } from "./MockProject";
import { undrawnProperties } from "./Undrawn";

/**
 * The rules switched on, as the open project has them, in their order. A scene of another state
 * (a commit, a branch) goes by them too: their criteria are evaluated in the state drawn.
 */
export interface MockRuleDisplay {
  readonly rules: readonly { readonly criteria: Criterion[]; readonly look: MockAppearance }[];
  readonly aliases: readonly ProjectIdAlias[];
}

/** No rule, as without a choice and in the merge. */
export const NO_RULES: MockRuleDisplay = { rules: [], aliases: [] };

/** The rules of `attributes` that `chosen` names, in its order; an unknown ID is passed over. */
export function chosenOverrideRules(
  attributes: MockAttributes,
  chosen: readonly string[],
): MockAttributeEntry[] {
  return chosen.flatMap((id) => attributes.overrideRule.find((rule) => rule.id === id) ?? []);
}

/** The rules `chosen` of `attributes`, ready to draw with; without those that hit nothing. */
export function mockRuleDisplay(
  attributes: MockAttributes,
  chosen: readonly string[],
  aliases: readonly ProjectIdAlias[],
): MockRuleDisplay {
  const rules = chosenOverrideRules(attributes, chosen).flatMap(({ values }) => {
    const set = attributes.criteriaSet.find(({ id }) => id === values.criteriaSetRef);
    return set === undefined ? [] : [{ criteria: criteriaOf(set), look: lookOf(values) }];
  });
  return { rules, aliases };
}

/** The criteria of the Criteria Set `set`, from the rows of its table. */
function criteriaOf(set: MockAttributeEntry): Criterion[] {
  const rows = Array.isArray(set.values.criteria) ? set.values.criteria : [];
  return rows.map((row) => {
    const cell = (key: string) => row.find((setting) => setting.key === key)?.value ?? null;
    const value = cell("value");
    return {
      field: String(cell("field")),
      operator: String(cell("operator")),
      value: typeof value === "string" || typeof value === "number" ? value : null,
    };
  });
}

/** What the rule with the values `values` says of the components it hits. */
function lookOf(values: MockAttributeEntry["values"]): MockAppearance {
  const text = (key: string) => {
    const value = values[key];
    return typeof value === "string" ? value : undefined;
  };
  return {
    pen: typeof values.pen === "number" ? values.pen : undefined,
    color: text("color"),
    fill: text("fill"),
    lineType: text("lineTypeRef"),
    visible: values.visibility === undefined || values.visibility === null
      ? undefined
      : values.visibility === "visible",
  };
}

/** What the rules of `display` say of each component of `state` they hit, by its ID. */
export function ruleLooks(
  state: MockProjectState,
  { rules, aliases }: MockRuleDisplay,
): ReadonlyMap<string, MockAppearance> {
  const looks = new Map<string, MockAppearance>();
  if (rules.length === 0) {
    return looks;
  }
  const components = [
    ...drawnComponentProperties(state, aliases),
    ...undrawnProperties(state.components, aliases),
  ];
  const known = new Set(components.map(({ entityId }) => entityId));
  for (const { criteria, look } of rules) {
    const resolved = criteria.map((criterion) => withRecordId(criterion, aliases, known));
    for (const { entityId, properties } of components) {
      if (resolved.every((criterion) => criterionHolds(criterion, properties))) {
        looks.set(entityId, over(looks.get(entityId) ?? {}, look));
      }
    }
  }
  return looks;
}
