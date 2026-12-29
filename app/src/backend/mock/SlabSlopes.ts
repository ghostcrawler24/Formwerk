/*
 * The checks of the slope arrows and slope dividers of a slab in the mock (#314, #315), by the
 * rule of the Project Kernel (`validate_slopes` in
 * `crates/project-kernel/src/component/slab/slopes.rs`), in its wording and order: a layer the
 * slab lacks, a slope divider without length, outside the outline or ending in the open, an
 * arrow outside the slab, without slope dividers more than one slope, with them two slopes in
 * one slope area and slope areas that do not meet at the same height at their slope divider
 * are Validation Errors (see `plan/SlopeAreas.ts`); a slope of a flat roof below
 * `minimumSlope` of the Project Settings is a Validation Warning. A direction without length
 * and a negative slope, which the kernel reports of a file, cannot reach the mock: „Gefälle
 * setzen“ refuses them before.
 */

import type { ProjectDiagnostic, SceneSlab } from "../BackendClient";
import {
  dividerDefects,
  divides,
  heightMessages,
  placed,
  slopeAreas,
  type SlopeArrow,
} from "../../plan/SlopeAreas";
import type { MockProjectState } from "./MockProject";
import { MOCK_MINIMUM_SLOPE } from "./ProjectSettings";
import { slabLayers, slabParameters } from "./SlabParameters";
import { slabsOf } from "./Slabs";

/**
 * The kernel's Validation Errors of the slope arrows and the slope dividers of `slab`, a slab
 * with `layers` layers.
 */
export function slopeErrors(slab: SceneSlab, layers: number): ProjectDiagnostic[] {
  const { entityId: slabId, outline } = slab;
  const slopes = slab.slopes ?? [];
  const dividers = slab.slopeDividers ?? [];
  const messages: string[] = [];
  const layerFits = (layer: number | null | undefined) =>
    layer == null || (layer >= 1 && layer <= layers);
  slopes.forEach(({ layer }, index) => {
    if (!layerFits(layer)) {
      messages.push(
        `slab ${slabId} slope ${index + 1} names layer ${layer}, but the slab has ${layers} ${layers === 1 ? "layer" : "layers"}`,
      );
    }
  });
  let divided = divides(outline);
  if (divided) {
    dividerDefects(outline, dividers).forEach((defect, index) => {
      const number = index + 1;
      if (defect !== null) {
        divided = false;
      }
      if (defect === "noLength") {
        messages.push(`slab ${slabId} slope divider ${number} must have some length`);
      } else if (defect === "outside") {
        messages.push(`slab ${slabId} slope divider ${number} must lie inside the outline`);
      } else if (defect === "openEnd") {
        messages.push(
          `slab ${slabId} slope divider ${number} must end on the outline or on another slope divider`,
        );
      }
    });
  }
  if (divided) {
    const areas = slopeAreas(outline, dividers);
    const places = placed(areas, slopes);
    const sloping: ({ number: number; arrow: SlopeArrow } | null)[] = areas.map(() => null);
    places.forEach((place, index) => {
      if (place.kind === "outside") {
        messages.push(`slab ${slabId} slope ${index + 1} starts outside the slab`);
      } else if (place.kind === "taken" && dividers.length > 0) {
        messages.push(
          `slab ${slabId} slope ${place.by + 1} and slope ${index + 1} lie in one slope area, which may have one slope`,
        );
      } else if (place.kind === "area" && layerFits(slopes[index].layer)) {
        sloping[place.area] = { number: index + 1, arrow: slopes[index] };
      }
    });
    if (dividers.length > 0) {
      messages.push(
        ...heightMessages(outline, dividers, areas, sloping, slab.top).map(
          (message) => `slab ${slabId} ${message}`,
        ),
      );
    }
  }
  if (dividers.length === 0 && slopes.length > 1) {
    messages.push(
      `slab ${slabId} has ${slopes.length} slopes, but without slope dividers it may have one`,
    );
  }
  return messages.map((message) => slabDiagnostic(slabId, "error", message));
}

/** The kernel's Validation Errors of the slopes and slope dividers of `slab` in `state`. */
export function slabSlopeErrors(state: MockProjectState, slab: SceneSlab): ProjectDiagnostic[] {
  const values = slabParameters(state, slab.entityId);
  return values === null ? [] : slopeErrors(slab, slabLayers(values, state.attributes).length);
}

/**
 * The kernel's Validation Warnings of the slopes of every slab of `state`, in the order of
 * the scenes: a slope of a slab with the function `flatRoof` below the minimum slope of the
 * Project Settings, in per cent, with the code the UI tells it by (`smallSlope`).
 */
export function slopeWarnings(state: MockProjectState): ProjectDiagnostic[] {
  const minimum = Number(state.projectInfo.minimumSlope ?? MOCK_MINIMUM_SLOPE);
  return state.project.scenes.flatMap(slabsOf).flatMap(({ entityId, slopes }) => {
    if (slabParameters(state, entityId)?.function !== "flatRoof") {
      return [];
    }
    return (slopes ?? []).flatMap(({ slope }, index) =>
      perCentOf(slope) < minimum - 1e-9
        ? [
            {
              ...slabDiagnostic(
                entityId,
                "warning",
                `slab ${entityId} slope ${index + 1} of ${perCent(perCentOf(slope))} % is below the minimum slope of ${perCent(minimum)} % for flat roofs`,
              ),
              code: "smallSlope",
            },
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

/** The slope `ratio` (0.02) in per cent (2), as the minimum slope of the Project Settings. */
function perCentOf(ratio: number): number {
  return ratio * 100;
}
