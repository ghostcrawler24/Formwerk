/*
 * The Modellansichtsoptionen of the floor plan (#588) in the mock: entries of the project, of
 * which one applies for the session and writes nothing, like the core. The walls of the mock
 * have no layers and no hatches, so of the choice it draws only the windows and doors, in detail
 * or simplified (#589).
 */

import type { MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";

/** How detailed the plan draws the components of a kind, like the kernel's `PlanDisplay` (#589). */
export type MockPlanDisplay = "detailed" | "simplified";

/** The kinds whose Component Module names stages for the floor plan, with their label. */
export const MOCK_DISPLAYED_KINDS = [
  ["window", "Fenster"],
  ["door", "Türen"],
] as const;

/** How the options `entry` draw the components of `kind`; detailed where they do not say. */
export function mockPlanDisplay(
  entry: MockAttributeEntry | undefined,
  kind: (typeof MOCK_DISPLAYED_KINDS)[number][0],
): MockPlanDisplay {
  return entry?.values[`${kind}.display`] === "simplified" ? "simplified" : "detailed";
}

/** The options that apply with `chosen`: that entry if the project has it, else the first. */
export function mockModelViewOptions(
  state: MockProjectState,
  chosen: string | null,
): MockAttributeEntry | undefined {
  const entries = state.attributes.modelViewOptions;
  return entries.find(({ id }) => id === chosen) ?? entries[0];
}
