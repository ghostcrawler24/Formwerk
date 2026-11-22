/*
 * Die Form eines Fensters im Mock (#439), like the kernel (`opening/shape.rs`): the shape
 * `rectangle` (the standard), `segmentalArch` with its rise `archRise`, `roundArch` (rising by
 * half the width) or `round`, the height to the crown; in the scene (`shape`, `archRise`), in
 * the kernel's checks and wording (`shapeInvalid`, `shapeWithoutDivision`,
 * `revealNotForShape`), and where the cut plane passes through the arch or the circle, as
 * narrow as the outline there.
 */

import type {
  ParameterDefinition,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
} from "../BackendClient";
import { roundCoordinate } from "../../plan/WallPlan";

/** Key of the shape of a window. */
export const SHAPE = "shape";

/** Key of the rise of a segmental arch. */
export const ARCH_RISE = "archRise";

/** The rise of a segmental arch while the window names none, as in the kernel. */
const STANDARD_ARCH_RISE = 0.2;

/** Lengths closer than this count as equal, as in the kernel. */
const TOLERANCE = 1e-9;

/** The shapes a window can have, by their name in a record. */
const SHAPES = ["rectangle", "segmentalArch", "roundArch", "round"] as const;

/** The parameters of the shape, in the group „Form“, as the kernel describes them. */
export const MOCK_SHAPE_PARAMETERS: ParameterDefinition[] = [
  {
    key: SHAPE,
    label: "Form",
    group: "shape",
    kind: "choice",
    attributeKind: null,
    options: [
      { value: "rectangle", label: "Rechteck" },
      { value: "segmentalArch", label: "Stichbogen" },
      { value: "roundArch", label: "Rundbogen" },
      { value: "round", label: "Rund" },
    ],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
  },
  {
    key: ARCH_RISE,
    label: "Stichhöhe",
    group: "shape",
    kind: "length",
    attributeKind: null,
    options: [],
    optional: false,
    min: { value: 0, inclusive: false },
    max: null,
    condition: { key: SHAPE, values: ["segmentalArch"], negated: false },
    columns: [],
  },
];

type Values = Readonly<Record<string, ParameterValue | null | undefined>>;

/** The shape of `values`, a rectangle without one and for the name of no shape. */
function shapeOf(values: Values): (typeof SHAPES)[number] {
  const shape = values[SHAPE];
  return SHAPES.find((candidate) => candidate === shape) ?? "rectangle";
}

/** The values of the shape as the kernel reads them: the standard where `values` has none. */
export function shapeValues(values: Values): Record<string, ParameterValue> {
  return {
    [SHAPE]: shapeOf(values),
    [ARCH_RISE]: typeof values[ARCH_RISE] === "number" ? values[ARCH_RISE] : STANDARD_ARCH_RISE,
  };
}

/**
 * The shape of a window with `values` in the scene, as the kernel gives it: none for a
 * rectangle, the rise of an arch (half the width of a round arch, as far as the height
 * allows).
 */
export function sceneShape(values: Values): Partial<Pick<SceneOpening, "shape" | "archRise">> {
  const shape = shapeOf(values);
  const [width, height] = [Number(values.width), Number(values.height)];
  switch (shape) {
    case "rectangle":
      return {};
    case "round":
      return { shape };
    case "roundArch":
      return { shape, archRise: Math.min(width / 2, height) };
    default: {
      const rise = shapeValues(values)[ARCH_RISE] as number;
      return { shape, archRise: Math.min(Math.max(rise, 0), width / 2, height) };
    }
  }
}

/**
 * From where to where along `opening` (from its first end) its outline lies at `height` above
 * the floor of its wall: the whole width below the springline of an arch, the chord of the arc
 * or the circle above it; `null` for a rectangle and where the outline does not reach.
 */
function spanAt(opening: SceneOpening, height: number): [number, number] | null {
  const { width, bottom, top } = opening;
  const middle = width / 2;
  const chord = (radius: number, offset: number) =>
    Math.sqrt(Math.max(radius * radius - offset * offset, 0));
  if (opening.shape === "round") {
    const radius = Math.min(width, top - bottom) / 2;
    const half = chord(radius, height - (bottom + top) / 2);
    return [middle - half, middle + half];
  }
  const rise = opening.archRise ?? 0;
  if (opening.shape === undefined || opening.shape === null || rise <= TOLERANCE) {
    return null;
  }
  if (height <= top - rise) {
    return [0, width];
  }
  const radius = (middle * middle + rise * rise) / (2 * rise);
  const half = chord(radius, height - (top - radius));
  return [middle - half, middle + half];
}

/**
 * `opening` as the cut plane `height` above the floor of its wall passes through it, like the
 * core (`WallOpening::plan_sides`): an arched or round window as narrow as its outline there,
 * its ends moved in along their chord; any other as it is.
 */
export function atPlane(opening: SceneOpening, height: number): SceneOpening {
  const span = spanAt(opening, height);
  if (span === null || (span[0] <= 0 && span[1] >= opening.width)) {
    return opening;
  }
  const [from, to] = opening.ends;
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  if (length === 0) {
    return opening;
  }
  const point = (along: number): [number, number] => [
    from[0] + ((to[0] - from[0]) * along) / length,
    from[1] + ((to[1] - from[1]) * along) / length,
  ];
  return { ...opening, ends: [point(span[0]), point(span[1])] };
}

/**
 * The kernel's Validation Errors of the shape of the window `opening` with the values `values`
 * at its record `recordPath`, in its order and wording (`shape_errors`).
 */
export function shapeErrors(
  opening: SceneOpening,
  values: Values,
  recordPath: string,
): ProjectDiagnostic[] {
  const errors: ProjectDiagnostic[] = [];
  const error = (code: string, message: string) =>
    errors.push({
      severity: "error",
      entityId: opening.entityId,
      recordPath,
      message: `window opening ${opening.entityId} ${message}`,
      code,
    });
  const named = values[SHAPE];
  if (named !== undefined && named !== null && !SHAPES.some((shape) => shape === named)) {
    error("shapeInvalid", "shape must be rectangle, segmentalArch, roundArch or round");
    return errors;
  }
  const shape = shapeOf(values);
  const [width, height] = [Number(values.width), Number(values.height)];
  if (shape === "rectangle" || !(width > 0) || !(height > 0)) {
    return errors;
  }
  const standard = values.windowKind !== "empty";
  // The width of the frame at the top, per side or coupled.
  const frameTop = standard
    ? Number(
        (values["frame.sides"] === "perSide" ? values["frame.widths.top"] : values["frame.width"]) ??
          0.07,
      )
    : 0;
  const gap = Number(values.installationGap ?? 0.01);
  const rise =
    shape === "segmentalArch"
      ? Number(shapeValues(values)[ARCH_RISE])
      : shape === "roundArch"
        ? width / 2
        : 0;
  const divided = values.division === true;
  if (shape === "round") {
    if (Math.abs(width - height) > TOLERANCE) {
      error("shapeInvalid", `shape round must be as wide as high, not ${width} × ${height}`);
    }
    if (divided) {
      error("shapeWithoutDivision", "shape round must not have a division");
    }
  } else if (shape === "segmentalArch" && (rise <= 0 || rise > width / 2 + TOLERANCE)) {
    error(
      "shapeInvalid",
      `archRise must be greater than 0 and at most half the width ${roundCoordinate(width / 2)}`,
    );
  } else if (rise > height + TOLERANCE) {
    error("shapeInvalid", `archRise ${rise} must be at most the height ${height}`);
  } else if (rise <= gap + frameTop + TOLERANCE) {
    error(
      "shapeInvalid",
      `archRise ${rise} must be greater than ${roundCoordinate(gap + frameTop)}, the installation gap and the frame width at the top`,
    );
  } else if (standard && divided) {
    const spring = roundCoordinate(height - rise - gap);
    const transoms = values["division.transoms"];
    (Array.isArray(transoms) ? transoms : []).forEach((row, index) => {
      const cell = (key: string) => {
        const value = row.find((setting) => setting.key === key)?.value;
        return typeof value === "number" ? value : 0;
      };
      if (roundCoordinate(cell("position") + cell("width") / 2) > spring) {
        error(
          "shapeInvalid",
          `division.transoms ${index + 1} must lie below the springline of the arch at ${spring}`,
        );
      }
    });
  }
  const angled = ["interiorAngle", "exteriorAngle", "headAngle", "sillAngle"].some(
    (key) => typeof values[key] === "number" && values[key] !== 0,
  );
  const wrapped = values.wrapLayer !== undefined && values.wrapLayer !== null;
  if (angled || wrapped) {
    error(
      "revealNotForShape",
      `parameters.reveal must be straight or with a rebate only for shape ${shape}`,
    );
  }
  return errors;
}
