/*
 * What uses the CAD Attributes of the mock, like the kernel's `cad_attribute_usages`; the
 * windows and doors of a type count beside it (`typeUsages` in `OpeningTypes.ts`).
 */

import type { ParameterDefinition } from "../BackendClient";
import { MOCK_DOOR_PARAMETERS } from "./Doors";
import type { MockProjectState } from "./MockProject";
import { MOCK_WINDOW_PARAMETERS } from "./Openings";
import { isValueOf, partsOf } from "./PartDetails";
import { slabContour, slabSurfaces } from "./SlabParameters";
import { stairAttributes, stairsOf } from "./Stairs";
import { wallParameters } from "./WallParameters";

/** The keys of the Building Materials among `parameters`, those of the parts of an opening. */
const materialKeys = (parameters: readonly ParameterDefinition[]) =>
  parameters
    .filter(({ attributeKind }) => attributeKind === "buildingMaterial")
    .map(({ key }) => key);

/**
 * The walls of the scenes of the open project in `state` on each Layer and with each Line
 * Type of their contour or of their boundaries (#180), by its ID, then the slabs with each
 * Line Type of their contour (#471) and with each Surface of their sides (#478), the stairs
 * with each CAD Attribute they name (#604), and the windows, doors and their types with each
 * Building Material they name themselves for a part (#613), a promoted detail (#643) with those
 * of its own instead of its opening; then the Umbau-Filters (#587), Override-Regeln (#590), Saved
 * Views (#583) and View Overrides (#591) with what they name. Each stands there once per ID.
 */
export function attributeUsages(state: MockProjectState): Map<string, string[]> {
  const usages = new Map<string, string[]>();
  const uses = (user: string, ids: readonly unknown[]) => {
    for (const id of new Set(ids)) {
      if (typeof id === "string") {
        usages.set(id, [...(usages.get(id) ?? []), user]);
      }
    }
  };
  const { attributes, parameters, project } = state;
  for (const { entityId } of project.scenes.flatMap((scene) => scene.walls)) {
    const values = wallParameters(state, entityId);
    uses(entityId, [values?.layerRef, values?.cutContourLineTypeRef, values?.boundaryLineTypeRef]);
  }
  for (const { entityId } of project.scenes.flatMap((scene) => scene.slabs ?? [])) {
    uses(entityId, [slabContour(state, entityId).lineType, ...slabSurfaces(state, entityId)]);
  }
  for (const stair of stairsOf(state)) {
    uses(stair.id, stairAttributes(stair));
  }
  const keys = {
    window: materialKeys(MOCK_WINDOW_PARAMETERS),
    door: materialKeys(MOCK_DOOR_PARAMETERS),
  };
  for (const { entityId, kind } of project.scenes.flatMap((scene) => scene.openings ?? [])) {
    const named = (among: readonly string[]) => among.map((key) => parameters.get(entityId)?.[key]);
    const parts = partsOf(state, entityId);
    uses(
      entityId,
      named(keys[kind].filter((key) => !parts.some(({ detail }) => isValueOf(detail, key)))),
    );
    for (const { id, detail } of parts) {
      uses(id, named(keys[kind].filter((key) => isValueOf(detail, key))));
    }
  }
  for (const [kind, entries] of [
    ["window", attributes.windowType],
    ["door", attributes.doorType],
  ] as const) {
    for (const { id, values } of entries) {
      uses(
        id,
        keys[kind].map((key) => values[key]),
      );
    }
  }
  // The Line Types the Umbau-Filters name.
  for (const { id, values } of attributes.renovationFilter) {
    const lineTypes = Object.entries(values).filter(([key]) => key.endsWith(".lineTypeRef"));
    uses(
      id,
      lineTypes.map(([, value]) => value),
    );
  }
  // The Criteria Set and the Line Type of the Override-Regeln.
  for (const { id, values } of attributes.overrideRule) {
    uses(id, [values.criteriaSetRef, values.lineTypeRef]);
  }
  // The combinations the Saved Views name, of every kind, and what their own values name like
  // such an entry (#594).
  for (const { id, saved } of project.savedViews ?? []) {
    const own = (saved.own ?? [])
      .filter(({ kind }) => kind === "renovationFilter" || kind === "overrideRule")
      .flatMap(({ entries }) => entries.flat())
      .filter(({ key }) => /(^|\.)(lineTypeRef|criteriaSetRef)$/.test(key))
      .map(({ value }) => value);
    uses(id, [...saved.combinations.map((named) => named.id), ...own]);
  }
  // The Line Type of the View Overrides.
  for (const { id, values } of project.viewOverrides ?? []) {
    uses(id, [values.find(({ key }) => key === "lineTypeRef")?.value]);
  }
  return usages;
}
