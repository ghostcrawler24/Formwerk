/*
 * What the tool *Treppe* (#609) and the Edit Actions on a stair (#610) show of the stair they
 * would make: its preview, its risers, or why none is possible.
 */

import type { ProjectUnits } from "../backend/BackendClient";
import { arrowHead } from "../plan/SlopeArrow";
import {
  StairLayoutError,
  builtWalkingLine,
  stairOutlines,
  type StairLayout,
} from "../plan/StairLayout";
import type { PreviewShape, ProjectPoint } from "../viewport";
import { risersText, stepText } from "./StairInfobox";

/**
 * The preview of the stair along `drawnLine`: with its layout the outlines of its runs and
 * landings, its risers and its Walking Line as built with the arrow at the Austritt; without one
 * the Walking Line alone.
 */
export function stairPreview(
  drawnLine: readonly (readonly [number, number])[],
  layout: StairLayout | StairLayoutError | null,
): readonly PreviewShape[] {
  const point = ([x, y]: readonly [number, number]): ProjectPoint => ({ x, y });
  const lines = (polyline: readonly (readonly [number, number])[]): PreviewShape[] =>
    polyline.slice(1).map((to, index) => ({
      kind: "line",
      start: point(polyline[index]),
      end: point(to),
    }));
  if (layout === null || layout instanceof StairLayoutError) {
    return lines(drawnLine);
  }
  const walkingLine = builtWalkingLine(layout);
  return [
    ...stairOutlines(layout).map(
      (outline): PreviewShape => ({ kind: "polygon", points: outline.map(point) }),
    ),
    // The first riser of a run is an edge of its outline.
    ...layout.runs.flatMap(({ steps }) =>
      steps.slice(1).flatMap(({ outline }) => lines([outline[0], outline[3]])),
    ),
    ...lines(walkingLine),
    ...lines(
      arrowHead(
        walkingLine[walkingLine.length - 1],
        layout.runs[layout.runs.length - 1].direction,
      ),
    ),
  ];
}

/** The risers and the going of `layout` in a hint, e.g. „18 × 0.167 m, Auftritt 0.235 m“. */
export function stepsText(layout: StairLayout, units: ProjectUnits): string {
  return `${risersText(layout.riserCount, layout.riserHeight, units)}, Auftritt ${stepText(layout.going, units)}`;
}

/** Why no stair is possible here, as a hint (see {@link noStairReason}). */
export function noStairText(error: StairLayoutError, units: ProjectUnits): string {
  return `Hier ist keine Treppe möglich: ${noStairReason(error, units)}`;
}

/** Why no stair is possible, in words for the one who draws; the kernel's own are for the record. */
export function noStairReason({ reason, needed }: StairLayoutError, units: ProjectUnits): string {
  switch (reason) {
    case "form":
      return "Diese Form lässt sich noch nicht bauen, nur „Mit Podest“";
    case "walkingLine":
    case "samePoint":
      return "Die Lauflinie braucht zwei verschiedene Punkte";
    case "reversal":
      return "Die Lauflinie läuft auf sich selbst zurück";
    case "height":
      return "Sie endet nicht höher, als sie beginnt; die Versätze prüfen";
    case "notPositive":
      return "Laufbreite, Steigung und Auftritt müssen größer als 0 sein";
    case "landingTooShort":
      return `Das Podest muss für diesen Knick mindestens ${stepText(needed ?? 0, units)} lang sein`;
    case "pieceTooShort":
      return "Ein Stück der Lauflinie ist zu kurz für das Podest in Laufbreite";
    case "tooFewRisers":
      return `Mit diesen Podesten braucht sie mindestens ${needed ?? 0} Steigungen`;
    case "tooManyRisers":
      return "Es wären zu viele Steigungen; die Steigung prüfen";
    case "goingBeyondStepRule":
      return "Der Auftritt muss kleiner sein als das Schrittmaß";
    case "noRoomForTreads":
      return "Die Lauflinie ist zu kurz für die Stufen";
  }
}
