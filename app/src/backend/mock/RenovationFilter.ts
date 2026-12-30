/*
 * The Umbau-Filter of the floor plan (#326) in the mock, like the core: which components, by
 * their Renovation Status (#319), the scenes show and a selection takes. It holds for the
 * session in the open project and writes nothing.
 */

import type { RenovationFilter } from "../BackendClient";
import type { MockProjectState } from "./MockProject";
import { slabParameters } from "./SlabParameters";
import { slabsOf } from "./Slabs";
import { stairsOf } from "./Stairs";
import { wallParameters } from "./WallParameters";

/** The Renovation Statuses the filter hides; a component without the field is new. */
const HIDDEN: Record<RenovationFilter, readonly string[]> = {
  all: [],
  newAndExisting: ["demolish"],
  demolitionAndExisting: ["new"],
};

/** The filters that hide a component without the field, e.g. one no scene of the mock draws. */
export const HIDES_NEW = (Object.keys(HIDDEN) as RenovationFilter[]).filter((filter) =>
  HIDDEN[filter].includes("new"),
);

/** The IDs of the walls, slabs and stairs of the open project in `state` that `filter` hides. */
export function hiddenByRenovationFilter(
  state: MockProjectState,
  filter: RenovationFilter,
): Set<string> {
  const hides = HIDDEN[filter];
  if (hides.length === 0) {
    return new Set();
  }
  const statusOf = (values: { renovationStatus?: unknown } | null): string =>
    typeof values?.renovationStatus === "string" ? values.renovationStatus : "new";
  return new Set([
    ...stairsOf(state)
      .filter(({ values }) => hides.includes(statusOf(values)))
      .map(({ id }) => id),
    ...state.project.scenes.flatMap((scene) => [
      ...scene.walls
        .filter((wall) => hides.includes(statusOf(wallParameters(state, wall.entityId))))
        .map((wall) => wall.entityId),
      ...slabsOf(scene)
        .filter((slab) => hides.includes(statusOf(slabParameters(state, slab.entityId))))
        .map((slab) => slab.entityId),
    ]),
  ]);
}
