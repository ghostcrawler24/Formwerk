/*
 * What a criterion compares of each component a scene of the mock draws, for „Nach Kriterien
 * auswählen“ and for the Override-Regeln (#590), like the kernel's one evaluation: of a wall its
 * type `wall`, Layer, Assembly, Building Material (`materialRef`; the mock Assemblies have none),
 * Base Storey, height and thickness, of a slab likewise, of a window or door the type it names
 * and its wall, of all their topmost Block (#640), of a stair the Building Materials of all its parts. The mock components but the
 * stairs have no name, so `name` hits only with `isNot`.
 */

import { idProperties, type CriterionProperties } from "./Criteria";
import type { MockProjectState } from "./MockProject";
import { openingsOf } from "./Openings";
import { openingParameters } from "./OpeningSettings";
import { slabParameters } from "./SlabParameters";
import { slabsOf } from "./Slabs";
import { stairProperties } from "./Stairs";
import { wallParameters } from "./WallParameters";

/** A component a scene draws, with what a criterion compares of it. */
export interface MockComponentProperties {
  readonly entityId: string;
  /** Its Base Storey. */
  readonly storeyId: string;
  readonly properties: CriterionProperties;
}

/**
 * The components of the scenes of `state`, Storey by Storey: walls, slabs, windows and doors; then
 * the stairs (#604), which the state keeps beside its scenes.
 */
export function drawnComponentProperties(
  state: MockProjectState,
  aliases: Parameters<typeof idProperties>[1],
): MockComponentProperties[] {
  const text = (value: unknown): string | null => (typeof value === "string" ? value : null);
  const inScenes = state.project.scenes.flatMap((scene) => {
    const { storeyId } = scene;
    const walls = scene.walls.map(({ entityId, thickness }) => {
      const values = wallParameters(state, entityId) ?? {};
      const assembly = text(values.assemblyRef);
      return {
        entityId,
        type: "wall",
        layer: text(values.layerRef),
        assembly,
        buildingMaterial: assembly === null ? text(values.materialRef) : null,
        height: typeof values.height === "number" ? values.height : null,
        thickness,
        renovationStatus: text(values.renovationStatus) ?? "new",
        block: entityId,
      };
    });
    const slabs = slabsOf(scene).map(({ entityId, thickness }) => {
      const values = slabParameters(state, entityId) ?? {};
      const assembly = values.structure === "assembly" ? text(values.assemblyRef) : null;
      return {
        entityId,
        type: "slab",
        layer: text(values.layerRef),
        assembly,
        buildingMaterial: assembly === null ? text(values.materialRef) : null,
        thickness,
        renovationStatus: text(values.renovationStatus) ?? "new",
        function: text(values.function) ?? "floor",
        block: entityId,
      };
    });
    // Windows and doors (#346, #438): no height, thickness or name.
    const openings = openingsOf(scene).map(({ entityId, kind, hostId }) => {
      const values = openingParameters(state, entityId) ?? {};
      const type = text(values.typeRef);
      return {
        entityId,
        type: kind,
        layer: text(values.layerRef),
        renovationStatus: text(values.renovationStatus) ?? "new",
        windowType: kind === "window" ? type : null,
        doorType: kind === "door" ? type : null,
        typeRef: type,
        host: hostId,
        block: hostId,
      };
    });
    return [...walls, ...slabs, ...openings].map(({ entityId, ...own }) => ({
      entityId,
      storeyId,
      properties: { ...idProperties(entityId, aliases), storey: storeyId, ...own },
    }));
  });
  return [...inScenes, ...stairProperties(state, aliases)];
}
