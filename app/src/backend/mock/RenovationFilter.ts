/*
 * The Umbau-Filter of the floor plan (#326) in the mock, like the core: which components, by
 * their Renovation Status (#319), the scenes show and a selection takes (see `Visibility.ts`).
 * The filters are entries of the project (#586); which one applies holds for the session in the
 * open project and writes nothing.
 */

import { MOCK_FILTERED_STATUSES, type MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";

/** The Umbau-Filter that applies with `chosen`: that entry if the project has it, else the first. */
export function mockRenovationFilter(
  state: MockProjectState,
  chosen: string | null,
): MockAttributeEntry | undefined {
  const filters = state.attributes.renovationFilter;
  return filters.find(({ id }) => id === chosen) ?? filters[0];
}

/** The Renovation Statuses that the filter of `chosen` hides in `state`. */
export function hiddenStatuses(state: MockProjectState, chosen: string | null): readonly string[] {
  const filter = mockRenovationFilter(state, chosen);
  return MOCK_FILTERED_STATUSES.map(([status]) => status).filter(
    (status) => filter?.values[`${status}.visible`] === false,
  );
}

/**
 * The Renovation Status by which the floor plan of `state` draws the component `entityId`; one
 * without the field, e.g. one no scene of the mock draws, is new.
 */
export function mockRenovationStatus(state: MockProjectState, entityId: string): string {
  const status = state.parameters.get(entityId)?.renovationStatus;
  return status === "demolish" || status === "existing" ? status : "new";
}
