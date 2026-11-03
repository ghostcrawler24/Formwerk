/*
 * The checks of the slope arrows of a slab in the mock (#314), by the rule of the Project
 * Kernel (`validate_slopes` in `crates/project-kernel/src/component/slab/slopes.rs`), in its
 * wording: a layer the slab lacks and more than one slope (there are no slope dividers yet)
 * are Validation Errors; a slope of a flat roof below `minimumSlope` of the Project Settings
 * is a Validation Warning. A direction without length and a negative slope, which the kernel
 * reports of a file, cannot reach the mock: „Gefälle setzen“ refuses them before.
 */

import type { ProjectDiagnostic, SceneSlope } from "../BackendClient";
import type { MockProjectState } from "./MockProject";
import { MOCK_MINIMUM_SLOPE } from "./ProjectSettings";
import { slabLayers, slabParameters } from "./SlabParameters";
import { slabsOf } from "./Slabs";

/** The kernel's Validation Errors of `slopes`, of the slab `slabId` with `layers` layers. */
export function slopeErrors(
  slabId: string,
  slopes: readonly SceneSlope[],
  layers: number,
): ProjectDiagnostic[] {
  const messages: string[] = [];
  slopes.forEach(({ layer }, index) => {
    if (layer != null && !(layer >= 1 && layer <= layers)) {
      messages.push(
        `slab ${slabId} slope ${index + 1} names layer ${layer}, but the slab has ${layers} ${layers === 1 ? "layer" : "layers"}`,
      );
    }
  });
  if (slopes.length > 1) {
    messages.push(
      `slab ${slabId} has ${slopes.length} slopes, but without slope dividers it may have one`,
    );
  }
  return messages.map((message) => slabDiagnostic(slabId, "error", message));
}

/** The kernel's Validation Errors of `slopes`, of the slab `slabId` in `state`. */
export function slabSlopeErrors(
  state: MockProjectState,
  slabId: string,
  slopes: readonly SceneSlope[],
): ProjectDiagnostic[] {
  const values = slabParameters(state, slabId);
  return values === null ? [] : slopeErrors(slabId, slopes, slabLayers(values).length);
}

/**
 * The kernel's Validation Warnings of the slopes of every slab of `state`, in the order of
 * the scenes: a slope of a slab with the function `flatRoof` below the minimum slope of the
 * Project Settings, in per cent.
 */
export function slopeWarnings(state: MockProjectState): ProjectDiagnostic[] {
  const minimum = Number(state.projectInfo.minimumSlope ?? MOCK_MINIMUM_SLOPE);
  return state.project.scenes.flatMap(slabsOf).flatMap(({ entityId, slopes }) => {
    if (slabParameters(state, entityId)?.function !== "flatRoof") {
      return [];
    }
    return (slopes ?? []).flatMap(({ slope }, index) =>
      slope * 100 < minimum - 1e-9
        ? [
            slabDiagnostic(
              entityId,
              "warning",
              `slab ${entityId} slope ${index + 1} of ${perCent(slope * 100)} % is below the minimum slope of ${perCent(minimum)} % for flat roofs`,
            ),
          ]
        : [],
    );
  });
}

/** A diagnostic of the record of the slab `slabId`. */
function slabDiagnostic(
  slabId: string,
  severity: ProjectDiagnostic["severity"],
  message: string,
): ProjectDiagnostic {
  return { severity, entityId: slabId, recordPath: `objects/${slabId}/object.json`, message };
}

/** `value` per cent as text like the kernel: rounded to 1e-6, without trailing zeros. */
function perCent(value: number): string {
  return String(Math.round(value * 1e6) / 1e6 + 0);
}
