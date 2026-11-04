/*
 * The windows and doors of the mock (#331): the parameter list and the presets of the window
 * as the kernel describes them, where an opening sits in its wall (`scene.openings`, the place
 * the mock keeps them), and the kernel's checks of them in its wording: the Validation
 * Warning „Öffnung passt nicht in die Wand“ (`openingDoesNotFit`, #330, ADR 0014), which every
 * change of a wall makes anew, and the Validation Error of two openings of a wall that overlap
 * (`openingsOverlap`). The hole in the wall is the geometry's: the mock's wall keeps its mesh;
 * its plan is cut where the cut plane passes through an opening (`withMockPlan`, #332).
 */

import type {
  ParameterDefinition,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
  SceneWall,
  StoreyScene,
} from "../BackendClient";
import { axisArc, pointBeside, roundCoordinate, wallLength } from "../../plan/WallPlan";
import { MOCK_LAYERS, MOCK_MATERIALS } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";
import { MOCK_REVEAL_PARAMETERS } from "./Reveal";

/** The code of the warning „Öffnung passt nicht in die Wand“, as the kernel gives it. */
export const OPENING_DOES_NOT_FIT = "openingDoesNotFit";

/** The code of the Validation Error „Öffnungen überschneiden sich“, as the kernel gives it. */
export const OPENINGS_OVERLAP = "openingsOverlap";

/** The parameter values of a window in the mock, by key of {@link MOCK_WINDOW_PARAMETERS}. */
export type MockWindowParameters = Record<string, ParameterValue | null>;

/** Key of the kind of the window, `standard` or `empty` (#333). */
const WINDOW_KIND = "windowKind";

/** Key of the choice between one width of the frame and one per side (#333). */
const FRAME_SIDES = "frame.sides";

/** The sides of the frame, seen from outside, in the core's order. */
const FRAME_SIDE_KEYS = ["top", "bottom", "left", "right"] as const;

/** The parameter list of the window, as the kernel describes it, with the mock's Layers. */
export const MOCK_WINDOW_PARAMETERS: ParameterDefinition[] = (() => {
  const parameter = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    kind: ParameterDefinition["kind"],
    more: Partial<ParameterDefinition> = {},
  ): ParameterDefinition => ({
    key,
    label,
    group,
    kind,
    attributeKind: null,
    options: [],
    optional: false,
    min: null,
    max: null,
    condition: null,
    columns: [],
    ...more,
  });
  const greaterThanZero = { min: { value: 0, inclusive: false } };
  const fromZero = { min: { value: 0, inclusive: true } };
  const onlyWith = (key: string, value: ParameterValue) => ({
    condition: { key, values: [value], negated: false },
  });
  const standardWindow = onlyWith(WINDOW_KIND, "standard");
  const material = (
    key: string,
    label: string,
    group: ParameterDefinition["group"],
    condition: object,
  ) =>
    parameter(key, label, group, "cadAttribute", {
      attributeKind: "buildingMaterial",
      options: MOCK_MATERIALS,
      optional: true,
      ...condition,
    });
  const sill = (key: string, side: string) => {
    const on = onlyWith(key, true);
    return [
      parameter(key, `Fensterbank ${side}`, "sill", "switch"),
      parameter(`${key}.projection`, `Ausladung ${side}`, "sill", "length", {
        ...fromZero,
        ...on,
      }),
      parameter(`${key}.thickness`, `Dicke ${side}`, "sill", "length", {
        ...greaterThanZero,
        ...on,
      }),
      parameter(`${key}.sideOverhang`, `Seitlicher Überstand ${side}`, "sill", "length", {
        ...fromZero,
        ...on,
      }),
      material(`${key}.materialRef`, `Baustoff ${side}`, "sill", on),
    ];
  };
  const side = (key: string, label: string) =>
    parameter(`frame.widths.${key}`, label, "frame", "length", {
      ...greaterThanZero,
      ...onlyWith(FRAME_SIDES, "perSide"),
    });
  return [
    parameter("width", "Breite", "dimensions", "length", greaterThanZero),
    parameter("height", "Höhe", "dimensions", "length", greaterThanZero),
    parameter("installationGap", "Einbaufuge", "dimensions", "length", fromZero),
    parameter("frameWidth", "Rahmenmaß Breite", "dimensions", "length", { readOnly: true }),
    parameter("frameHeight", "Rahmenmaß Höhe", "dimensions", "length", { readOnly: true }),
    parameter("sillHeight", "Brüstungshöhe", "height", "length"),
    parameter("exteriorSide", "Außenseite", "placement", "choice", {
      options: [
        { value: "left", label: "Links" },
        { value: "right", label: "Rechts" },
      ],
    }),
    parameter("insetReference", "Einbauposition", "placement", "choice", {
      options: [
        { value: "exterior", label: "Außen" },
        { value: "interior", label: "Innen" },
        { value: "center", label: "Mitte" },
        { value: "core", label: "Kernschicht" },
      ],
    }),
    parameter("insetOffset", "Abstand zur Einbauposition", "placement", "length"),
    parameter(WINDOW_KIND, "Art", "frame", "choice", {
      options: [
        { value: "standard", label: "Fenster" },
        { value: "empty", label: "Leeres Fenster" },
      ],
    }),
    parameter(FRAME_SIDES, "Ansichtsbreiten", "frame", "choice", {
      options: [
        { value: "coupled", label: "Gekoppelt" },
        { value: "perSide", label: "Je Seite" },
      ],
      ...standardWindow,
    }),
    parameter("frame.width", "Ansichtsbreite", "frame", "length", {
      ...greaterThanZero,
      ...onlyWith(FRAME_SIDES, "coupled"),
    }),
    side("top", "Ansichtsbreite oben"),
    side("bottom", "Ansichtsbreite unten"),
    side("left", "Ansichtsbreite links"),
    side("right", "Ansichtsbreite rechts"),
    parameter("frame.depth", "Rahmentiefe", "frame", "length", { ...greaterThanZero, ...standardWindow }),
    material("frame.materialRef", "Baustoff Rahmen", "frame", standardWindow),
    parameter("glazing.thickness", "Glasdicke", "glazing", "length", {
      ...greaterThanZero,
      ...standardWindow,
    }),
    material("glazing.materialRef", "Baustoff Glas", "glazing", standardWindow),
    parameter("glazing.panes", "Scheiben", "glazing", "integer", {
      min: { value: 1, inclusive: true },
      max: { value: 3, inclusive: true },
      ...standardWindow,
    }),
    ...sill("sillInterior", "innen"),
    ...sill("sillExterior", "außen"),
    ...MOCK_REVEAL_PARAMETERS,
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    parameter(MOCK_RENOVATION_STATUS, "Umbau-Status", "general", "choice", {
      options: MOCK_RENOVATION_STATUSES,
    }),
    parameter("description", "Beschreibung", "general", "text", { optional: true }),
  ];
})();

/**
 * The parameters of the Werkzeug-Voreinstellungen of the window: without the description and
 * the computed frame size.
 */
export const MOCK_WINDOW_PRESET_PARAMETERS: ParameterDefinition[] = MOCK_WINDOW_PARAMETERS.filter(
  ({ key, readOnly }) => key !== "description" && readOnly !== true,
);

/** The standard values of the Werkzeug-Voreinstellungen of the window, as in the core. */
export const MOCK_WINDOW_PRESETS: MockWindowParameters = {
  width: 1,
  height: 1.25,
  installationGap: 0.01,
  sillHeight: 0.9,
  exteriorSide: "left",
  insetReference: "center",
  insetOffset: 0,
  windowKind: "standard",
  "frame.sides": "coupled",
  "frame.width": 0.07,
  "frame.widths.top": 0.07,
  "frame.widths.bottom": 0.07,
  "frame.widths.left": 0.07,
  "frame.widths.right": 0.07,
  "frame.depth": 0.07,
  "frame.materialRef": null,
  "glazing.thickness": 0.024,
  "glazing.materialRef": null,
  "glazing.panes": 2,
  sillInterior: false,
  "sillInterior.projection": 0.03,
  "sillInterior.thickness": 0.025,
  "sillInterior.sideOverhang": 0.02,
  "sillInterior.materialRef": null,
  sillExterior: false,
  "sillExterior.projection": 0.05,
  "sillExterior.thickness": 0.03,
  "sillExterior.sideOverhang": 0.02,
  "sillExterior.materialRef": null,
  layerRef: MOCK_LAYERS[0].value,
  [MOCK_RENOVATION_STATUS]: "new",
};

/**
 * The values of a window as the core reads them (#333): those of `values`, the widths of the
 * sides from the coupled one while they are coupled, and the computed frame
 * size (rough opening less the installation gap on every side); an empty window has no choice
 * of its frame widths.
 */
export function windowValues(values: MockWindowParameters): MockWindowParameters {
  const read: MockWindowParameters = { ...values };
  for (const side of FRAME_SIDE_KEYS) {
    const own = values[FRAME_SIDES] === "perSide" ? values[`frame.widths.${side}`] : undefined;
    read[`frame.widths.${side}`] = own ?? values["frame.width"] ?? 0.07;
  }
  const gap = Number(values.installationGap ?? 0.01);
  read.frameWidth = roundCoordinate(Number(values.width) - 2 * gap);
  read.frameHeight = roundCoordinate(Number(values.height) - 2 * gap);
  if (values[WINDOW_KIND] === "empty") {
    read[FRAME_SIDES] = null;
  }
  return read;
}

/**
 * `values` with `key` set to `value` as the core writes it into the record of a window (#333):
 * „Je Seite“ gives every side the coupled width, „Gekoppelt“ takes the width of the top; a sill
 * switched off loses its values; a width of a side while they are coupled and a value of a sill
 * that is off are not written, nor the computed frame size.
 */
export function withWindowValue(
  values: MockWindowParameters,
  key: string,
  value: ParameterValue | null,
): MockWindowParameters {
  const next: MockWindowParameters = { ...values };
  if (key === FRAME_SIDES) {
    if (value === "perSide" && next[FRAME_SIDES] !== "perSide") {
      for (const side of FRAME_SIDE_KEYS) {
        next[`frame.widths.${side}`] = next["frame.width"] ?? 0.07;
      }
      delete next["frame.width"];
    } else if (value === "coupled" && next[FRAME_SIDES] === "perSide") {
      next["frame.width"] = next["frame.widths.top"] ?? 0.07;
      for (const side of FRAME_SIDE_KEYS) {
        delete next[`frame.widths.${side}`];
      }
    }
  } else if (["sillInterior", "sillExterior"].includes(key) && value !== true) {
    for (const field of Object.keys(next).filter((other) => other.startsWith(`${key}.`))) {
      delete next[field];
    }
  }
  // A width of a side only while they are per side, a value of a sill only while it is on.
  const [owner] = key.split(".");
  const intoExisting =
    key.startsWith("frame.widths.")
      ? next[FRAME_SIDES] === "perSide"
      : ["sillInterior", "sillExterior"].includes(owner) && key !== owner
        ? next[owner] === true
        : true;
  if (key === "frameWidth" || key === "frameHeight" || !intoExisting) {
    return next;
  }
  next[key] = value;
  return next;
}

/** The bounds of `parameter` in the core's words, e.g. `greater than zero`, `from 1 to 3`. */
function boundsText({ min, max }: ParameterDefinition): string {
  if (min !== null && max !== null && min.inclusive && max.inclusive) {
    return `from ${min.value} to ${max.value}`;
  }
  const lower =
    min === null
      ? []
      : [
          min.inclusive
            ? `of at least ${min.value}`
            : min.value === 0
              ? "greater than zero"
              : `greater than ${min.value}`,
        ];
  const upper =
    max === null ? [] : [max.inclusive ? `of at most ${max.value}` : `less than ${max.value}`];
  return [...lower, ...upper].join(" and ");
}

/**
 * The kernel's Validation Errors of the window `opening` with the values `values` (#333): each
 * value outside the bounds of its field (not the rough opening, which has its own), then each
 * width of the frame of a standard window that is not less than half the frame size across it.
 */
export function windowBoundErrors(
  opening: SceneOpening,
  values: MockWindowParameters,
): ProjectDiagnostic[] {
  const messages: string[] = [];
  // Only what stands in the record: no width of a side while they are coupled, no value of a
  // sill that is off.
  const inRecord = (key: string) =>
    key.startsWith("frame.widths.")
      ? values[FRAME_SIDES] === "perSide"
      : /^sill(Interior|Exterior)\./.test(key)
        ? values[key.split(".")[0]] === true
        : true;
  for (const parameter of MOCK_WINDOW_PARAMETERS) {
    const value = values[parameter.key];
    if (
      !inRecord(parameter.key) ||
      ["width", "height"].includes(parameter.key) ||
      parameter.readOnly === true ||
      (parameter.min === null && parameter.max === null) ||
      typeof value !== "number"
    ) {
      continue;
    }
    const { min, max } = parameter;
    const above = min === null || value > min.value || (min.inclusive && value === min.value);
    const below = max === null || value < max.value || (max.inclusive && value === max.value);
    if (!(above && below)) {
      messages.push(`${parameter.key} must be ${boundsText(parameter)}`);
    }
  }
  const [width, height] = [Number(values.width), Number(values.height)];
  if (values[WINDOW_KIND] !== "empty" && width > 0 && height > 0) {
    const read = windowValues(values);
    const size = { width: Number(read.frameWidth), height: Number(read.frameHeight) };
    const checks: [string, number, "width" | "height"][] =
      values[FRAME_SIDES] === "perSide"
        ? FRAME_SIDE_KEYS.map((side) => [
            `frame.widths.${side}`,
            Number(read[`frame.widths.${side}`]),
            side === "left" || side === "right" ? "width" : "height",
          ])
        : [
            ["frame.width", Number(values["frame.width"] ?? 0.07), "width"],
            ["frame.width", Number(values["frame.width"] ?? 0.07), "height"],
          ];
    const named = new Set<string>();
    for (const [key, frameWidth, across] of checks) {
      if (frameWidth > 0 && frameWidth >= size[across] / 2 && !named.has(key)) {
        messages.push(`${key} must be less than half the frame ${across} ${size[across]}`);
        named.add(key);
      }
    }
  }
  return messages.map((message) => ({
    severity: "error",
    entityId: opening.entityId,
    recordPath: openingRecordPath(opening),
    message: `window opening ${opening.entityId} ${message}`,
  }));
}

/** The openings of `scene`; none where it has none. */
export function openingsOf(scene: StoreyScene): readonly SceneOpening[] {
  return scene.openings ?? [];
}

/**
 * The two ends on the axis of `wall` of an opening `width` wide round `centre` along it, like
 * the kernel (`OpeningParameters::ends`): on a straight axis `width` apart along it; on an arc
 * as far apart in a straight line, the opening flat on their chord. Rounded to 1e-9 m.
 */
export function openingEnds(
  wall: SceneWall,
  centre: number,
  width: number,
): [[number, number], [number, number]] {
  const arc = axisArc(wall);
  const chordHalf = arc === null ? width / 2 : Math.asin(width / 2 / arc.radius) * arc.radius;
  const half = Number.isNaN(chordHalf) ? width / 2 : chordHalf;
  const end = (along: number): [number, number] => {
    const [x, y] = pointBeside(wall, along, 0);
    return [roundCoordinate(x), roundCoordinate(y)];
  };
  return [end(centre - half), end(centre + half)];
}

/** The type of an opening in the kernel's messages, `window` or `door`. */
function typeOf(opening: SceneOpening): string {
  return opening.kind;
}

/**
 * The kernel's warnings „Öffnung passt nicht in die Wand“ of `opening` in `wall`, in its order:
 * beyond the length, then beyond the height.
 */
function fitMessages(opening: SceneOpening, wall: SceneWall): string[] {
  const length = wallLength(wall);
  const name = `${typeOf(opening)} opening ${opening.entityId}`;
  const messages: string[] = [];
  const [from, to] = [
    opening.centerDistance - opening.width / 2,
    opening.centerDistance + opening.width / 2,
  ];
  if (from < 0 || to > length) {
    messages.push(`${name} extends beyond host wall length ${length}`);
  }
  if (opening.bottom < 0 || opening.top > wall.height) {
    messages.push(`${name} extends beyond host wall height ${wall.height}`);
  }
  return messages;
}

/** The record path of `opening`, in the folder of its wall. */
export function openingRecordPath(opening: Pick<SceneOpening, "entityId" | "hostId">): string {
  return `objects/${opening.hostId}/${opening.entityId}.json`;
}

/** Every opening of the project of `state` with its wall, in the order of the scenes. */
function openingsWithWalls(
  state: MockProjectState,
): { opening: SceneOpening; wall: SceneWall }[] {
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      return wall === undefined ? [] : [{ opening, wall }];
    }),
  );
}

/**
 * The kernel's warnings „Öffnung passt nicht in die Wand“ of every opening of `state`, as it
 * validates the project anew after every change.
 */
export function openingWarnings(state: MockProjectState): ProjectDiagnostic[] {
  return openingsWithWalls(state).flatMap(({ opening, wall }) =>
    fitMessages(opening, wall).map(
      (message): ProjectDiagnostic => ({
        severity: "warning",
        entityId: opening.entityId,
        recordPath: openingRecordPath(opening),
        message,
        code: OPENING_DOES_NOT_FIT,
      }),
    ),
  );
}

/**
 * The Validation Errors „Öffnungen überschneiden sich“ that `added`, a new opening of the
 * wall of `openings`, makes with them, like the kernel: two openings overlap where they cover
 * a common area of the wall (along it and above its floor, touching is none); each pair once,
 * at the opening with the larger ID, naming that one first.
 */
export function overlapErrors(
  added: SceneOpening,
  openings: readonly SceneOpening[],
): ProjectDiagnostic[] {
  const overlap = (a: [number, number], b: [number, number]) =>
    a[0] < b[1] - 1e-9 && b[0] < a[1] - 1e-9;
  const along = (opening: SceneOpening): [number, number] => [
    opening.centerDistance - opening.width / 2,
    opening.centerDistance + opening.width / 2,
  ];
  return openings
    .filter(
      (other) =>
        other.hostId === added.hostId &&
        other.entityId !== added.entityId &&
        overlap(along(added), along(other)) &&
        overlap([added.bottom, added.top], [other.bottom, other.top]),
    )
    .map((other) => {
      const [larger, smaller] = added.entityId > other.entityId ? [added, other] : [other, added];
      return {
        severity: "error",
        entityId: larger.entityId,
        recordPath: openingRecordPath(larger),
        message: `${typeOf(larger)} opening ${larger.entityId} overlaps ${typeOf(smaller)} opening ${smaller.entityId}`,
        code: OPENINGS_OVERLAP,
      };
    });
}

/**
 * `scene` of the open project in `state` with each opening where its wall puts it now, like
 * the kernel derives it after every change: its ends from the axis of the wall, and whether it
 * carries the warning „Öffnung passt nicht in die Wand“. An opening without its wall stays as
 * it is.
 */
export function withOpenings(scene: StoreyScene): StoreyScene {
  if (scene.openings === undefined || scene.openings === null) {
    return scene;
  }
  return {
    ...scene,
    openings: scene.openings.map((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      return wall === undefined
        ? opening
        : {
            ...opening,
            ends: openingEnds(wall, opening.centerDistance, opening.width),
            warning: fitMessages(opening, wall).length > 0,
          };
    }),
  };
}
