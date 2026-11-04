/*
 * Die Laibung einer Öffnung in the mock (#343): the fields of the reveal as the kernel describes
 * them (group *Laibung*), the reveal an opening keeps in the scene (`SceneOpening.reveal`, left
 * out while it is straight), the kernel's Validation Errors of a reveal its wall cannot have in
 * its wording, and how the reveal cuts the plan of a wall like the core: the sides splayed from
 * the middle of the wall towards each face, narrower by the rebate. The mock's walls have one
 * layer, which is their outer layer and contains the frame, so a wrapped layer changes nothing.
 * The reveal bends in the middle of the wall: the core bends it in the middle of the frame, at
 * the installation position (#333), which the plan of the mock does not know; with the standard
 * position *Mitte* both are the same, and no Golden File moves the frame of a splayed reveal.
 */

import type {
  ParameterDefinition,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
  SceneReveal,
  SceneWall,
} from "../BackendClient";
import { facesAcrossAxis } from "../../plan/WallPlan";

/** The largest angle of a splayed reveal, head or sill, as in the kernel (degrees). */
const MAX_REVEAL_ANGLE = 60;

/** The keys of the angles of the reveal, in the order of the list. */
const REVEAL_ANGLES = ["interiorAngle", "exteriorAngle", "headAngle", "sillAngle"] as const;

/** The fields of the reveal of a window, as the kernel describes them. */
export const MOCK_REVEAL_PARAMETERS: ParameterDefinition[] = (() => {
  const parameter = (
    key: string,
    label: string,
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
    key,
    label,
    group: "reveal",
    kind,
    attributeKind: null,
    options: [],
    optional: false,
    min: { value: 0, inclusive: true },
    max: null,
    condition: null,
    columns: [],
    ...more,
  });
  const labels = ["Winkel innen", "Winkel außen", "Winkel Sturz", "Winkel Brüstung"];
  return [
    ...REVEAL_ANGLES.map((key, index) =>
      parameter(key, labels[index], "angle", { max: { value: MAX_REVEAL_ANGLE, inclusive: true } }),
    ),
    parameter("rebateDepth", "Anschlag", "length"),
    parameter("wrapLayer", "Umgeschlagene Schicht", "integer", {
      optional: true,
      min: { value: 1, inclusive: true },
    }),
  ];
})();

/** Whether `key` is a field of the reveal. */
export function isRevealKey(key: string): boolean {
  return MOCK_REVEAL_PARAMETERS.some((parameter) => parameter.key === key);
}

/** The values of the reveal of `opening`: straight where it has none, like the kernel reads it. */
export function revealValues(opening: SceneOpening): Record<string, ParameterValue | null> {
  const reveal = opening.reveal ?? null;
  return {
    interiorAngle: reveal?.interiorAngle ?? 0,
    exteriorAngle: reveal?.exteriorAngle ?? 0,
    headAngle: reveal?.headAngle ?? 0,
    sillAngle: reveal?.sillAngle ?? 0,
    rebateDepth: reveal?.rebateDepth ?? 0,
    wrapLayer: reveal?.wrapLayer ?? null,
  };
}

/** The reveal of the values `values` in the scene; `undefined` for a straight one. */
export function sceneReveal(
  values: Readonly<Record<string, ParameterValue | null | undefined>>,
): SceneReveal | undefined {
  const number = (key: string) => (typeof values[key] === "number" ? (values[key] as number) : 0);
  const wrapLayer = typeof values.wrapLayer === "number" ? values.wrapLayer : null;
  const reveal: SceneReveal = {
    interiorAngle: number("interiorAngle"),
    exteriorAngle: number("exteriorAngle"),
    headAngle: number("headAngle"),
    sillAngle: number("sillAngle"),
    rebateDepth: number("rebateDepth"),
    wrapLayer,
  };
  const straight =
    REVEAL_ANGLES.every((key) => reveal[key] === 0) &&
    reveal.rebateDepth === 0 &&
    reveal.wrapLayer === null;
  return straight ? undefined : reveal;
}

/**
 * The kernel's Validation Errors of the reveal `values` of `opening` in its wall `wall`, at its
 * record `recordPath`: a rebate not less than the outer layer (the mock's one layer) and a
 * wrapped layer the wall does not have. The bounds of the fields are those of every field of
 * the window (`windowBoundErrors` in `Openings.ts`).
 */
export function revealErrors(
  opening: SceneOpening,
  wall: SceneWall,
  values: Readonly<Record<string, ParameterValue | null | undefined>>,
  recordPath: string,
): ProjectDiagnostic[] {
  const name = `${opening.kind} opening ${opening.entityId} parameters.reveal`;
  const error = (key: string, rule: string): ProjectDiagnostic => ({
    severity: "error",
    entityId: opening.entityId,
    recordPath,
    message: `${name}.${key} ${rule}`,
  });
  const errors: ProjectDiagnostic[] = [];
  const depth = values.rebateDepth;
  if (typeof depth === "number" && depth >= wall.thickness) {
    errors.push(
      error(
        "rebateDepth",
        `must be less than ${wall.thickness}, the thickness of the outer layer of its wall`,
      ),
    );
  }
  const layer = values.wrapLayer;
  // Below 1 the bounds of the field say so already (`windowBoundErrors`).
  if (typeof layer === "number" && layer >= 1 && !(Number.isInteger(layer) && layer === 1)) {
    errors.push(error("wrapLayer", "must be a whole number from 1 to 1, a layer of its wall"));
  }
  return errors;
}

/**
 * The half-planes the hole of `opening` in `wall` leaves of the plan of the wall, like the core
 * (`WallOpening::plan_sides`): before the hole and after it, each as the sides that bound it,
 * functions of a point that are 0 or more on the kept side. Without a reveal they are the lines
 * square to the chord through its ends; a splayed side gives way from the middle of the wall
 * towards each face by the tangent of its angle, the rebate narrows the hole on both sides.
 */
export function revealSides(
  opening: SceneOpening,
  wall: SceneWall,
): { before: ((point: [number, number]) => number)[]; after: ((point: [number, number]) => number)[] } | null {
  const [from, to] = opening.ends;
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  if (length === 0) {
    return null;
  }
  const direction: [number, number] = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  const along = (point: [number, number]) =>
    (point[0] - from[0]) * direction[0] + (point[1] - from[1]) * direction[1];
  const across = (point: [number, number]) =>
    (point[1] - from[1]) * direction[0] - (point[0] - from[0]) * direction[1];
  const [right, left] = facesAcrossAxis(wall);
  const middle = (right + left) / 2;
  const outward = opening.exteriorSide === "right" ? -1 : 1;
  const reveal = opening.reveal ?? null;
  const inset = reveal?.rebateDepth ?? 0;
  const tangent = (angle: number) => Math.tan((angle * Math.PI) / 180);
  // The depth from the middle towards the exterior face, and towards the interior one.
  const outside = (point: [number, number]) => (across(point) - middle) * outward;
  const exterior = [tangent(reveal?.exteriorAngle ?? 0), outside] as const;
  const interior = [
    tangent(reveal?.interiorAngle ?? 0),
    (point: [number, number]) => -outside(point),
  ] as const;
  // A straight reveal is one line on either side.
  const lines = exterior[0] === 0 && interior[0] === 0 ? [exterior] : [exterior, interior];
  return {
    before: lines.map(
      ([slope, depth]) =>
        (point: [number, number]) =>
          inset - depth(point) * slope - along(point),
    ),
    after: lines.map(
      ([slope, depth]) =>
        (point: [number, number]) =>
          along(point) - (length - inset) - depth(point) * slope,
    ),
  };
}
