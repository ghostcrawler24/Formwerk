/*
 * The Umbau-Filter of the floor plan (#326) in the mock, like the core: which components, by
 * their Renovation Status (#319), the scenes show and a selection takes. The filters are
 * entries of the project (#586); which one applies holds for the session in the open project
 * and writes nothing.
 */

import { MOCK_FILTERED_STATUSES, type MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { slabParameters } from "./SlabParameters";
import { slabsOf } from "./Slabs";
import { wallParameters } from "./WallParameters";

/** The Umbau-Filter that applies with `chosen`: that entry if the project has it, else the first. */
export function mockRenovationFilter(
  state: MockProjectState,
  chosen: string | null,
): MockAttributeEntry | undefined {
  const filters = state.attributes.renovationFilter;
  return filters.find(({ id }) => id === chosen) ?? filters[0];
}

/** The Renovation Statuses that the filter of `chosen` hides in `state`. */
function hiddenStatuses(state: MockProjectState, chosen: string | null): readonly string[] {
  const filter = mockRenovationFilter(state, chosen);
  return MOCK_FILTERED_STATUSES.map(([status]) => status).filter(
    (status) => filter?.values[`${status}.visible`] === false,
  );
}

/**
 * Whether the filter of `chosen` hides a component without the field, e.g. one no scene of the
 * mock draws.
 */
export function hidesNew(state: MockProjectState, chosen: string | null): boolean {
  return hiddenStatuses(state, chosen).includes("new");
}

/** The IDs of the walls and slabs of the open project in `state` that the filter of `chosen` hides. */
export function hiddenByRenovationFilter(
  state: MockProjectState,
  chosen: string | null,
): Set<string> {
  const hides = hiddenStatuses(state, chosen);
  if (hides.length === 0) {
    return new Set();
  }
  const statusOf = (values: { renovationStatus?: unknown } | null): string =>
    typeof values?.renovationStatus === "string" ? values.renovationStatus : "new";
  return new Set(
    state.project.scenes.flatMap((scene) => [
      ...scene.walls
        .filter((wall) => hides.includes(statusOf(wallParameters(state, wall.entityId))))
        .map((wall) => wall.entityId),
      ...slabsOf(scene)
        .filter((slab) => hides.includes(statusOf(slabParameters(state, slab.entityId))))
        .map((slab) => slab.entityId),
    ]),
  );
}
