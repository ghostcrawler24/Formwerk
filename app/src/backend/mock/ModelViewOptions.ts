/*
 * The Modellansichtsoptionen of the floor plan (#588) in the mock: entries of the project, of
 * which one applies for the session and writes nothing, like the core. The walls of the mock
 * have no layers and no hatches, so the choice draws nothing here.
 */

import type { MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";

/** The options that apply with `chosen`: that entry if the project has it, else the first. */
export function mockModelViewOptions(
  state: MockProjectState,
  chosen: string | null,
): MockAttributeEntry | undefined {
  const entries = state.attributes.modelViewOptions;
  return entries.find(({ id }) => id === chosen) ?? entries[0];
}
