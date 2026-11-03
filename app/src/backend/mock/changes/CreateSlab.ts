import type { NewSlab, ProjectDiagnostic, SceneSlab } from "../../BackendClient";
import { crossesItself, enclosesArea } from "../../../plan/Polygon";
import { MOCK_ASSEMBLIES } from "../Attributes";
import {
  blockedBy,
  changedTo,
  entityIdsOf,
  highestNumber,
  numberedId,
  type MockChange,
} from "../MockProject";
import { mockSlabMesh } from "../Scene";

/** Thickness of a new slab without Werkzeug-Voreinstellungen, as in the core (metres). */
export const MOCK_SLAB_THICKNESS = 0.25;

/**
 * „Decke anlegen“ (#303) like the core: the next slab ID, the outline as sent, its top on the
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
    const value = (key: string) => slab.parameters.find((setting) => setting.key === key)?.value;
    const assembly = MOCK_ASSEMBLIES.find(({ value: id }) => id === value("assemblyRef"));
    const given = value("thickness");
    const thickness =
      value("structure") === "assembly" && assembly !== undefined
        ? assembly.thickness
        : typeof given === "number"
          ? given
          : MOCK_SLAB_THICKNESS;
    const storey = project.storeys.find((candidate) => candidate.id === slab.baseStorey);
    const errors = [
      ...(storey === undefined ? [`baseStorey references missing Storey ${slab.baseStorey}`] : []),
      ...outlineErrors(entityId, slab),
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
    const corners = slab.outline.map(({ point }) => point);
    const added: SceneSlab = {
      entityId,
      outline: slab.outline.map(({ point, bulge }) => ({ point, bulge })),
      thickness,
      top: storey.elevation,
    };
    const scenes = project.scenes.map((scene) =>
      scene.storeyId === storey.id
        ? {
            ...scene,
            meshes: [
              ...scene.meshes,
              mockSlabMesh(entityId, corners, storey.elevation, thickness),
            ],
            slabs: [...(scene.slabs ?? []), added],
          }
        : scene,
    );
    return changedTo(
      { ...state, project: { ...project, scenes } },
      { numbers: { slab: slabNumber } },
    );
  };
}

/** The kernel's Validation Errors of the outline of the new slab `entityId`, in its order. */
function outlineErrors(entityId: string, slab: NewSlab): string[] {
  const outline = slab.outline;
  if (outline.length < 3) {
    return [`slab ${entityId} placement.outline must have at least 3 points`];
  }
  const errors = outline.flatMap(({ bulge }, index) =>
    bulge === 0
      ? []
      : [
          `slab ${entityId} placement.outline point ${index + 1} has a bulge other than 0: arcs in the outline come later`,
        ],
  );
  const corners = outline.map(({ point }) => point);
  if (!enclosesArea(corners)) {
    return [...errors, `slab ${entityId} placement.outline must enclose an area`];
  }
  if (crossesItself(corners)) {
    return [...errors, `slab ${entityId} placement.outline crosses itself`];
  }
  return errors;
}
