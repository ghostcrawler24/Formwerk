/*
 * Which components the scenes of a state show, like the core (`scene/visibility.rs`, #590): in
 * 3D those on a shown Layer that the Umbau-Filter keeps, and in the floor plans besides what the
 * Override-Regeln say. A rule also brings back what the filter hides, never what a Layer hides.
 */

import type { MockAppearance } from "./Appearance";
import type { MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { openingsOf } from "./Openings";
import { openingsOnLayers } from "./OpeningSettings";
import { hiddenStatuses, mockRenovationStatus } from "./RenovationFilter";
import { slabsOnLayers } from "./Slabs";
import { undrawnOnLayers } from "./Undrawn";
import { wallsOnLayers } from "./WallParameters";

/** The IDs of the components of `state` on a Layer that `which` takes. */
export function componentsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  // Slabs lie on a Layer too (#306), and so do windows and doors (#332), whose holes stay in
  // their walls.
  return new Set([
    ...wallsOnLayers(state, which),
    ...slabsOnLayers(state, which),
    ...openingsOnLayers(state, which),
    ...undrawnOnLayers(state, which),
  ]);
}

/** What the Layers, the Umbau-Filter and the Override-Regeln show of a state. */
export interface MockShownComponents {
  /** Whether the 3D view shows the component. */
  inModel(entityId: string): boolean;
  /** Whether the floor plan shows the component. */
  inPlan(entityId: string): boolean;
}

/**
 * What `state` shows with the Umbau-Filter of `renovationFilter` and what the rules say, `looks`
 * (see `ruleLooks`): as the last rule says that names the visibility of the component; else as
 * the filter says for its own status; else like its host, so that a window goes with its wall.
 */
export function shownComponents(
  state: MockProjectState,
  renovationFilter: string | null,
  looks: ReadonlyMap<string, MockAppearance>,
): MockShownComponents {
  const onHiddenLayers = componentsOnLayers(state, (layer) => layer.values.visible === false);
  const statuses = hiddenStatuses(state, renovationFilter);
  const hostOf = new Map(
    state.project.scenes.flatMap(openingsOf).map(({ entityId, hostId }) => [entityId, hostId]),
  );
  const kept = (entityId: string, byRules: boolean): boolean => {
    const visible = byRules ? looks.get(entityId)?.visible : undefined;
    if (visible !== undefined) {
      return visible;
    }
    const host = hostOf.get(entityId);
    return (
      !statuses.includes(mockRenovationStatus(state, entityId)) &&
      (host === undefined || kept(host, byRules))
    );
  };
  return {
    inModel: (entityId) => !onHiddenLayers.has(entityId) && kept(entityId, false),
    inPlan: (entityId) => !onHiddenLayers.has(entityId) && kept(entityId, true),
  };
}
