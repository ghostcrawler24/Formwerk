/*
 * Which components the scenes of a state show, like the core (`scene/visibility.rs`, #590): in
 * 3D those on a shown Layer that the Umbau-Filter of the session keeps, in a floor plan those its
 * own keeps (#593), and besides what its Override-Regeln and the View Overrides (#591) say. Both
 * also bring back what the filter hides, never what a Layer hides.
 */

import type { MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { openingsOf } from "./Openings";
import { openingsOnLayers } from "./OpeningSettings";
import type { MockLooks } from "./OverrideRules";
import { hiddenStatuses, mockRenovationStatus } from "./RenovationFilter";
import { slabsOnLayers } from "./Slabs";
import { stairsOnLayers } from "./Stairs";
import { undrawnOnLayers } from "./Undrawn";
import { wallsOnLayers } from "./WallParameters";

/** The IDs of the components of `state` on a Layer that `which` takes. */
export function componentsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  // Slabs lie on a Layer too (#306), and so do windows and doors (#332), whose holes stay in
  // their walls, and stairs (#604).
  return new Set([
    ...wallsOnLayers(state, which),
    ...slabsOnLayers(state, which),
    ...openingsOnLayers(state, which),
    ...stairsOnLayers(state, which),
    ...undrawnOnLayers(state, which),
  ]);
}

/** What the Layers, the Umbau-Filter, the Override-Regeln and the View Overrides show. */
export interface MockShownComponents {
  /** Whether the 3D view shows the component. */
  inModel(entityId: string): boolean;
  /** Whether the floor plan shows the component. */
  inPlan(entityId: string): boolean;
  /**
   * Whether the 3D view shows the wall whole where the window or door is: the Umbau-Filter hides it,
   * whatever its Layer (#655).
   */
  closesHoleInModel(entityId: string): boolean;
  /**
   * Whether the floor plan shows the wall whole where the window or door is: the Umbau-Filter hides
   * it, whatever its Layer (#587). What anything else hides leaves its hole.
   */
  closesHole(entityId: string): boolean;
}

/**
 * What `state` shows with the Umbau-Filter `renovation`, without one everything, and with what the
 * rules and the View Overrides say, `looks` (see `overrideLooks`): as the View Override of the
 * component says, else that of its host, also against a rule; else as the last rule says that names
 * its visibility; else as the filter says for its own status; else like its host, so that a window
 * goes with its wall.
 */
export function shownComponents(
  state: MockProjectState,
  renovation: MockAttributeEntry | undefined,
  looks: MockLooks,
): MockShownComponents {
  const onHiddenLayers = componentsOnLayers(state, (layer) => layer.values.visible === false);
  const statuses = hiddenStatuses(renovation);
  const hostOf = new Map(
    state.project.scenes.flatMap(openingsOf).map(({ entityId, hostId }) => [entityId, hostId]),
  );
  const kept = (entityId: string, byRules: boolean): "shown" | "byRule" | "byFilter" => {
    const visible = byRules ? looks.byComponent.get(entityId)?.visible : undefined;
    if (visible !== undefined) {
      return visible ? "shown" : "byRule";
    }
    if (statuses.includes(mockRenovationStatus(state, entityId))) {
      return "byFilter";
    }
    const host = hostOf.get(entityId);
    return host === undefined ? "shown" : kept(host, byRules);
  };
  const byView = (entityId: string): boolean | undefined => {
    const host = hostOf.get(entityId);
    return (
      looks.byView.get(entityId)?.visible ?? (host === undefined ? undefined : byView(host))
    );
  };
  return {
    inModel: (entityId) => !onHiddenLayers.has(entityId) && kept(entityId, false) === "shown",
    inPlan: (entityId) =>
      !onHiddenLayers.has(entityId) && (byView(entityId) ?? kept(entityId, true) === "shown"),
    closesHoleInModel: (entityId) => kept(entityId, false) === "byFilter",
    closesHole: (entityId) =>
      byView(entityId) === undefined && kept(entityId, true) === "byFilter",
  };
}
