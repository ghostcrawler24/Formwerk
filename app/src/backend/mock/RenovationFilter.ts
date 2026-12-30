/*
 * The Umbau-Filter (#326) in the mock, like the core: which components, by their Renovation
 * Status (#319), a view shows and a selection takes (see `Visibility.ts`). The filters are
 * entries of the project (#586); which one applies says each view for its floor plan (#593, see
 * `SavedViews.ts`), for 3D the session in the open project, which writes nothing.
 */

import {
  MOCK_FILTERED_STATUSES,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { findStair } from "./Stairs";

/** The Umbau-Filter that applies with `chosen`: that entry if the project has it, else the first. */
export function mockRenovationFilter(
  attributes: MockAttributes,
  chosen: string | null,
): MockAttributeEntry | undefined {
  const filters = attributes.renovationFilter;
  return filters.find(({ id }) => id === chosen) ?? filters[0];
}

/** The Renovation Statuses that `filter` hides; none without one. */
export function hiddenStatuses(filter: MockAttributeEntry | undefined): readonly string[] {
  return MOCK_FILTERED_STATUSES.map(([status]) => status).filter(
    (status) => filter?.values[`${status}.visible`] === false,
  );
}

/**
 * The Renovation Status by which the floor plan of `state` draws the component `entityId`; one
 * without the field, e.g. one no scene of the mock draws, is new.
 */
export function mockRenovationStatus(state: MockProjectState, entityId: string): string {
  const status = (state.parameters.get(entityId) ?? findStair(state, entityId)?.values)
    ?.renovationStatus;
  return status === "demolish" || status === "existing" ? status : "new";
}
