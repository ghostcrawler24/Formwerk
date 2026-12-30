/*
 * The Override-Regeln (#590) in the mock, like the core (`override_rules.rs`): entries of the
 * project that connect a Criteria Set with a look for what it hits. Which draw, and in which
 * order, holds for the session in the open project and writes nothing; a later rule goes before
 * an earlier one, field by field. After them come the View Overrides (#591, `ViewOverrides.ts`).
 */

import type { Criterion, ProjectIdAlias } from "../BackendClient";
import { lookOf, over, type MockAppearance } from "./Appearance";
import type { MockAttributeEntry, MockAttributes } from "./Attributes";
import { drawnComponentProperties } from "./ComponentProperties";
import { criterionHolds, withRecordId } from "./Criteria";
import type { MockProjectState } from "./MockProject";
import { undrawnProperties } from "./Undrawn";
import { viewOverrideLooks } from "./ViewOverrides";

/**
 * The rules switched on, as the open project has them, in their order. A scene of another state
 * (a commit, a branch) goes by them too: their criteria are evaluated in the state drawn.
 */
export interface MockRuleDisplay {
  readonly rules: readonly { readonly criteria: Criterion[]; readonly look: MockAppearance }[];
  readonly aliases: readonly ProjectIdAlias[];
  /** Whether the View Overrides of the state drawn draw too (#591). */
  readonly viewOverrides: boolean;
}

/** No rule and no View Override, as in the merge, which shows everything. */
export const NO_OVERRIDES: MockRuleDisplay = { rules: [], aliases: [], viewOverrides: false };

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
  return { rules, aliases, viewOverrides: true };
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

/** What the Override-Regeln and after them the View Overrides say of the components of a state. */
export interface MockLooks {
  /** Both together, by the ID of the component. */
  readonly byComponent: ReadonlyMap<string, MockAppearance>;
  /** What the View Overrides alone say, for what they show (see `Visibility.ts`). */
  readonly byView: ReadonlyMap<string, MockAppearance>;
}

/** What `display` says of the components of `state`, a View Override before the rules. */
export function overrideLooks(state: MockProjectState, display: MockRuleDisplay): MockLooks {
  const byComponent = ruleLooks(state, display);
  const byView = display.viewOverrides ? viewOverrideLooks(state) : new Map<string, never>();
  for (const [entityId, look] of byView) {
    byComponent.set(entityId, over(byComponent.get(entityId) ?? {}, look));
  }
  return { byComponent, byView };
}

/** What the rules of `display` say of each component of `state` they hit, by its ID. */
function ruleLooks(
  state: MockProjectState,
  { rules, aliases }: MockRuleDisplay,
): Map<string, MockAppearance> {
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
