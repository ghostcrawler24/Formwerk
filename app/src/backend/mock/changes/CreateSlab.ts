import type { NewSlab, ProjectDiagnostic, SceneSlab } from "../../BackendClient";
import { crossesItself, enclosesArea, ringPolyline } from "../../../plan/Polygon";
import {
  MOCK_SLAB_THICKNESS,
  newSlabValues,
  slabReferenceError,
  slabReferenceOffset,
  slabLayers,
  type MockSlabParameters,
} from "../SlabParameters";
import {
  blockedBy,
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "../MockProject";
import { mockSlabMesh } from "../Scene";

export { MOCK_SLAB_THICKNESS };

/**
 * „Decke anlegen“ (#303, arcs #304) like the core: the next slab ID, the outline as sent, its top on the
 * elevation of its Storey, its thickness from `slab.parameters` (or the thickness of the mock
 * Assembly), one mesh for its one layer. The kernel's Validation Errors of the outline block
 * it, in its order and wording; the mock's Layers and the fallbacks of the presets are not
 * checked.
 */
export function createSlab(slab: NewSlab): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const slabNumber = highestNumber(entityIdsOf(project), "slab", numbers.slab) + 1;
    const entityId = numberedId("slab", slabNumber);
    const given = newSlabValues(slab.parameters, state.attributes);
    const status = given.renovationStatus;
    if (status != null && !["existing", "demolish", "new"].includes(String(status))) {
      return invalid("invalid change: renovationStatus takes one of existing, demolish, new");
    }
    const values: MockSlabParameters = {
      ...given,
      ...(given.structure === "assembly"
        ? {}
        : { thickness: given.thickness ?? MOCK_SLAB_THICKNESS }),
    };
    const thickness = Math.round(slabLayers(values).reduce((a, b) => a + b, 0) * 1e9) / 1e9;
    const referenceError = slabReferenceError(entityId, values);
    const storey = project.storeys.find((candidate) => candidate.id === slab.baseStorey);
    const errors = [
      ...(storey === undefined ? [`baseStorey references missing Storey ${slab.baseStorey}`] : []),
      ...outlineErrors(entityId, slab),
      ...(referenceError === null ? [] : [referenceError]),
    ];
    if (errors.length > 0 || storey === undefined) {
      return blockedBy(
        errors.map(
          (message): ProjectDiagnostic => ({
            severity: "error",
            entityId,
            recordPath: `objects/${entityId}/object.json`,
            message,
          }),
        ),
      );
    }
    // The mesh of the outline with its arcs split into chords, as the contour of the plan.
    const corners = ringPolyline(slab.outline);
    const top =
      Math.round(
        (storey.elevation + Number(values.baseOffset ?? 0) + (slabReferenceOffset(values) ?? 0)) *
          1e9,
      ) / 1e9;
    const added: SceneSlab = {
      entityId,
      outline: slab.outline.map(({ point, bulge }) => ({ point, bulge })),
      thickness,
      top,
    };
    const scenes = project.scenes.map((scene) =>
      scene.storeyId === storey.id
        ? {
            ...scene,
            meshes: [
              ...scene.meshes,
              mockSlabMesh(entityId, corners, top, thickness),
            ],
            slabs: [...(scene.slabs ?? []), added],
          }
        : scene,
    );
    return changedTo(
      {
        ...state,
        project: { ...project, scenes },
        parameters: new Map(state.parameters).set(entityId, values),
      },
      { numbers: { slab: slabNumber } },
    );
  };
}

/** The kernel's Validation Errors of the outline of the new slab `entityId`, in its order. */
function outlineErrors(entityId: string, slab: NewSlab): string[] {
  const outline = slab.outline;
  // Two points joined by an arc are enough, e.g. a circle.
  const arc = outline.some(({ bulge }) => bulge !== 0);
  if (outline.length < 3 && !(outline.length === 2 && arc)) {
    return [`slab ${entityId} placement.outline must have at least 3 points`];
  }
  if (!enclosesArea(outline)) {
    return [`slab ${entityId} placement.outline must enclose an area`];
  }
  if (crossesItself(outline)) {
    return [`slab ${entityId} placement.outline crosses itself`];
  }
  return [];
}
