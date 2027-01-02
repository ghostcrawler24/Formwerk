/*
 * The windows and doors of the mock (#331): the parameter list and the presets of the window
 * as the kernel describes them, where an opening sits in its wall (`scene.openings`, the place
 * the mock keeps them), and the kernel's checks of them in its wording: the Validation
 * Error „Öffnung berührt ihre Wand nicht“ (`subblockDetached`, ADR 0018), which every change
 * of a wall makes anew, and the Validation Error of two openings of a wall that overlap
 * (`openingsOverlap`). Reaching beyond the wall is no error but the derived value
 * `protrudes` of the scene. The hole in the wall is the geometry's: the mock's wall keeps its mesh;
 * its plan is cut where the cut plane passes through an opening (`withMockPlan`, #332).
 */

import type {
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  Protrusion,
  SceneOpening,
  SceneWall,
  StoreyScene,
  WallEnd,
  WallSide,
} from "../BackendClient";
import { axisArc, pointBeside, roundCoordinate, wallLength } from "../../plan/WallPlan";
import {
  AT_CORNER_TOLERANCE,
  CORNER_WINDOW_NOT_AT_CORNER,
  CORNER_WITHOUT_CONNECTION,
  cornerGeometry,
  legOf,
  withCorner,
} from "./Corner";
import { MOCK_LAYERS, MOCK_MATERIALS } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { MOCK_RENOVATION_STATUS, MOCK_RENOVATION_STATUSES } from "./RenovationStatus";
import { MOCK_REVEAL_PARAMETERS } from "./Reveal";
import { MOCK_SHAPE_PARAMETERS, shapeErrors, shapeValues } from "./WindowShape";

/** The code of the error „Öffnung berührt ihre Wand nicht“, as the kernel gives it. */
export const SUBBLOCK_DETACHED = "subblockDetached";

/** The code of the Validation Error „Öffnungen überschneiden sich“, as the kernel gives it. */
export const OPENINGS_OVERLAP = "openingsOverlap";

/**
 * An opening reaches beyond its wall, and does not touch it, only by more than this many
 * metres, as in the core.
 */
const FIT_TOLERANCE = 1e-9;

/** The parameter values of a window in the mock, by key of {@link MOCK_WINDOW_PARAMETERS}. */
export type MockWindowParameters = Record<string, ParameterValue | null>;

/** Key of the kind of the window, `standard` or `empty` (#333). */
const WINDOW_KIND = "windowKind";

/** Key of the choice between one width of the frame and one per side (#333). */
const FRAME_SIDES = "frame.sides";

/** The sides of the frame, seen from outside, in the core's order. */
const FRAME_SIDE_KEYS = ["top", "bottom", "left", "right"] as const;

/** Key of the division of the window (#341), on while its record has it. */
const DIVISION = "division";

/** The tables of the mullions and of the transoms of the division, rows `{position, width}`. */
const BARS = ["division.mullions", "division.transoms"] as const;

/**
 * The table of the fields of the division, one row `{operation, hinge}` per field, row by row
 * from the bottom; the mock keeps them flat, as many to a row as there are places between the
 * mullions, `null` for none (every field fixed).
 */
const FIELDS = "division.fields";

/** The fields of the division of the second leg, which the kernel names in its messages. */
const CORNER_FIELDS = "corner.division.fields";

/** Key of the corner of a corner window (#440), on while its record has it. */
const CORNER = "corner";

/** Key of the division of the second leg of a corner window (#441), `corner.division`. */
const CORNER_DIVISION = "corner.division";

/** The tables of the mullions and of the transoms of the division of the second leg. */
const CORNER_BARS = ["corner.division.mullions", "corner.division.transoms"] as const;

/** Width of the second leg and of the corner post of a corner window without one (metres). */
const STANDARD_LEG_WIDTH = 1;
const STANDARD_POST_WIDTH = 0.1;

/** A field of a division that does not open. */
const FIXED_FIELD: ParameterSetting[] = [{ key: "operation", value: "fixed" }];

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
  const cornerBars = (key: string, label: string, position: string) =>
    parameter(key, label, "corner", "table", {
      ...onlyWith(CORNER_DIVISION, true),
      rowLabel: label,
      columns: [
        parameter("position", position, "corner", "length"),
        parameter("width", "Breite", "corner", "length", greaterThanZero),
      ],
    });
  const divided = onlyWith(DIVISION, true);
  const bars = (key: string, label: string, position: string) =>
    parameter(key, label, "division", "table", {
      ...divided,
      rowLabel: label,
      columns: [
        parameter("position", position, "division", "length"),
        parameter("width", "Breite", "division", "length", greaterThanZero),
      ],
    });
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
    ...MOCK_SHAPE_PARAMETERS,
    parameter("heightReference", "Bezug der Höhe", "height", "choice", {
      options: [
        { value: "wallBase", label: "Wandunterkante" },
        { value: "storey", label: "Geschoss" },
        { value: "projectZero", label: "Projektnull" },
        { value: "slabTop", label: "Oberkante der Decke" },
      ],
    }),
    parameter("heightAnchor", "Anker der Höhe", "height", "choice", {
      options: [
        { value: "bottom", label: "Unterkante fest" },
        { value: "top", label: "Oberkante fest" },
      ],
    }),
    parameter("sillHeight", "Brüstungshöhe", "height", "length", {
      condition: { key: "heightAnchor", values: ["top"], negated: true },
    }),
    parameter("headHeight", "Sturzhöhe", "height", "length", {
      condition: { key: "heightAnchor", values: ["top"], negated: false },
    }),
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
    parameter(DIVISION, "Teilung", "division", "switch", standardWindow),
    bars(BARS[0], "Pfosten", "Lage von links"),
    bars(BARS[1], "Kämpfer", "Lage von unten"),
    parameter(FIELDS, "Felder", "division", "table", {
      ...divided,
      rowLabel: "Feld",
      columns: [
        parameter("operation", "Öffnungsart", "division", "choice", {
          options: [
            { value: "fixed", label: "Fest" },
            { value: "turn", label: "Dreh" },
            { value: "tiltTurn", label: "Drehkipp" },
            { value: "tilt", label: "Kipp" },
          ],
        }),
        parameter("hinge", "Anschlag", "division", "choice", {
          optional: true,
          options: [
            { value: "left", label: "Links" },
            { value: "right", label: "Rechts" },
          ],
        }),
      ],
    }),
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
    parameter(CORNER, "Eckfenster", "corner", "switch"),
    parameter("corner.end", "Ecke am Wandende", "corner", "choice", {
      options: [
        { value: "start", label: "Anfang" },
        { value: "end", label: "Ende" },
      ],
      ...onlyWith(CORNER, true),
    }),
    parameter("corner.legWidth", "Breite Schenkel Partnerwand", "corner", "length", {
      ...greaterThanZero,
      ...onlyWith(CORNER, true),
    }),
    parameter("corner.post", "Eckpfosten", "corner", "switch", onlyWith(CORNER, true)),
    parameter("corner.post.width", "Breite Eckpfosten", "corner", "length", {
      ...greaterThanZero,
      ...onlyWith("corner.post", true),
    }),
    parameter(CORNER_DIVISION, "Teilung zweiter Schenkel", "corner", "switch", onlyWith(CORNER, true)),
    cornerBars(CORNER_BARS[0], "Pfosten zweiter Schenkel", "Lage von links"),
    cornerBars(CORNER_BARS[1], "Kämpfer zweiter Schenkel", "Lage von unten"),
    parameter("layerRef", "Layer", "display", "cadAttribute", {
      attributeKind: "layer",
      options: MOCK_LAYERS,
    }),
    // The Window Type (#344); the types of the project as options (`toolParameterList`).
    parameter("typeRef", "Typ", "structure", "cadAttribute", {
      attributeKind: "windowType",
      optional: true,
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
  shape: "rectangle",
  archRise: null,
  heightReference: "wallBase",
  heightAnchor: "bottom",
  // The straight reveal a new opening reads without one; the dialog needs a value (#446).
  interiorAngle: 0,
  exteriorAngle: 0,
  headAngle: 0,
  sillAngle: 0,
  rebateDepth: 0,
  sillHeight: 0.9,
  headHeight: null,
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
  [DIVISION]: false,
  [BARS[0]]: [],
  [BARS[1]]: [],
  [FIELDS]: [],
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
  [CORNER]: false,
  [CORNER_DIVISION]: false,
  [CORNER_BARS[0]]: [],
  [CORNER_BARS[1]]: [],
  layerRef: MOCK_LAYERS[0].value,
  typeRef: null,
  [MOCK_RENOVATION_STATUS]: "new",
};

/**
 * The values of a window as the core reads them (#333): those of `values`, the widths of the
 * sides from the coupled one while they are coupled, and the computed frame
 * size (rough opening less the installation gap on every side, of a corner window none at the
 * corner); an empty window has no choice
 * of its frame widths.
 */
export function windowValues(values: MockWindowParameters): MockWindowParameters {
  const read: MockWindowParameters = {
    ...values,
    ...shapeValues(values),
    heightReference: values.heightReference ?? "wallBase",
    heightAnchor: values.heightAnchor ?? "bottom",
  };
  // The top edge as the core reads it: its value, else the bottom edge plus the height (#334).
  read.headHeight =
    values.headHeight ?? roundCoordinate(Number(values.sillHeight) + Number(values.height));
  for (const side of FRAME_SIDE_KEYS) {
    const own = values[FRAME_SIDES] === "perSide" ? values[`frame.widths.${side}`] : undefined;
    read[`frame.widths.${side}`] = own ?? values["frame.width"] ?? 0.07;
  }
  const gap = Number(values.installationGap ?? 0.01);
  read.frameWidth = roundCoordinate(Number(values.width) - (values[CORNER] === true ? 1 : 2) * gap);
  read.frameHeight = roundCoordinate(Number(values.height) - 2 * gap);
  if (values[WINDOW_KIND] === "empty") {
    read[FRAME_SIDES] = null;
  }
  // The division (#341): each row with its position, as the core reads a table; without
  // fields of its own a fixed field for each place.
  const [rows, perRow] = gridSize(values);
  const fields = storedFields(values) ?? Array.from({ length: rows * perRow }, () => FIXED_FIELD);
  read[DIVISION] = values[DIVISION] === true;
  for (const key of BARS) {
    read[key] = withPositions(
      barsOf(values, key).map(([position, width]) => [
        { key: "position", value: position },
        { key: "width", value: width },
      ]),
    );
  }
  // The corner (#441): standard values where the record has none, read only while it has one.
  const corner = values[CORNER] === true;
  read[CORNER] = corner;
  read["corner.end"] = values["corner.end"] ?? "end";
  read["corner.legWidth"] = values["corner.legWidth"] ?? STANDARD_LEG_WIDTH;
  read["corner.post"] = corner ? values["corner.post"] !== false : null;
  read["corner.post.width"] = values["corner.post.width"] ?? STANDARD_POST_WIDTH;
  read[CORNER_DIVISION] = corner && values[CORNER_DIVISION] === true;
  for (const key of CORNER_BARS) {
    read[key] = withPositions(
      barsOf(values, key, CORNER_DIVISION).map(([position, width]) => [
        { key: "position", value: position },
        { key: "width", value: width },
      ]),
    );
  }
  read[FIELDS] = withPositions(
    fields.map((field) =>
      ["operation", "hinge"].map((key) => ({
        key,
        value: field.find((cell) => cell.key === key)?.value ?? null,
      })),
    ),
  );
  return read;
}

/**
 * `settings` in the order of the parameter list of the window, as the core writes them: the
 * mullions and transoms of a division before its fields (#341).
 */
export function inFieldOrder<T extends { readonly key: string }>(settings: readonly T[]): T[] {
  return inOrderOf(MOCK_WINDOW_PARAMETERS, settings);
}

/**
 * `settings` in the order of the parameter list `list` of a window or door, those of no
 * parameter at the end, like `ParameterSchema::in_field_order` of the core (#302).
 */
export function inOrderOf<T extends { readonly key: string }>(
  list: readonly { readonly key: string }[],
  settings: readonly T[],
): T[] {
  const place = (key: string) => {
    const index = list.findIndex((parameter) => parameter.key === key);
    return index === -1 ? list.length : index;
  };
  return [...settings].sort((a, b) => place(a.key) - place(b.key));
}

/** `rows` each with the cell `row`, its position, after its columns, as the core reads them. */
function withPositions(rows: ParameterSetting[][]): ParameterSetting[][] {
  return rows.map((row, position) => [...row, { key: "row", value: position }]);
}

/** The rows `[position, width]` of the mullions or transoms `key` of `values`, none if off. */
function barsOf(
  values: MockWindowParameters,
  key: string,
  on: string = DIVISION,
): [number, number][] {
  const rows = values[on] === true && (on === DIVISION || values[CORNER] === true) ? values[key] : null;
  return (Array.isArray(rows) ? rows : []).map((row) =>
    (["position", "width"] as const).map((column) => {
      const value = row.find((cell) => cell.key === column)?.value;
      return typeof value === "number" ? value : 0;
    }) as [number, number],
  );
}

/** How many rows of fields the division of `values` has, and how many fields per row. */
function gridSize(values: MockWindowParameters): [number, number] {
  return [barsOf(values, BARS[1]).length + 1, barsOf(values, BARS[0]).length + 1];
}

/** The fields of the division of `values` as they stand in its record, flat; `null` for none. */
function storedFields(values: MockWindowParameters): ParameterSetting[][] | null {
  const fields = values[DIVISION] === true ? values[FIELDS] : null;
  return Array.isArray(fields) && fields.length > 0 ? fields : null;
}

/** The cells of `rows` with a value that are columns, as the core writes a table. */
function cellsOf(rows: ParameterSetting[][], columns: readonly string[]): ParameterSetting[][] {
  return rows.map((row) =>
    row.filter(({ key, value }) => columns.includes(key) && value !== null),
  );
}

/** `fields` flat in rows of `perRow`, each row and then the grid filled with fixed fields. */
function fittedFields(fields: ParameterSetting[][], rows: number, perRow: number): ParameterSetting[][] {
  const length = Math.max(rows, Math.ceil(fields.length / perRow)) * perRow;
  return Array.from({ length }, (_, place) => fields[place] ?? FIXED_FIELD);
}

/**
 * `values` with the table `key` of the division set to `rows` as the core writes it (#341),
 * while the division is on: the mullions or transoms with the fields fitted to their places,
 * the fields as many to a row as there are places between the mullions.
 */
function withDivisionTable(
  values: MockWindowParameters,
  key: string,
  rows: ParameterSetting[][],
): MockWindowParameters {
  if (values[DIVISION] !== true) {
    return values;
  }
  const next: MockWindowParameters = { ...values };
  if (key === FIELDS) {
    const [count, perRow] = gridSize(values);
    const fields = cellsOf(rows, ["operation", "hinge"]);
    next[FIELDS] = fields.length === 0 ? null : fittedFields(fields, count, perRow);
    return next;
  }
  const [rowsBefore, perRowBefore] = gridSize(values);
  next[key] = cellsOf(rows, ["position", "width"]);
  const fields = storedFields(values);
  if (fields !== null) {
    const [count, perRow] = gridSize(next);
    const grid = Array.from({ length: rowsBefore }, (_, row) =>
      fields.slice(row * perRowBefore, (row + 1) * perRowBefore),
    );
    next[FIELDS] = Array.from({ length: count }, (_, row) =>
      Array.from({ length: perRow }, (_, place) => grid[row]?.[place] ?? FIXED_FIELD),
    ).flat();
  }
  return next;
}

/** The side the end `end` of an opening lies on, seen from outside on `exteriorSide` of its wall. */
function sideOfEnd(end: WallEnd, exteriorSide: WallSide): WallSide {
  return (end === "end") === (exteriorSide === "left") ? "left" : "right";
}

/**
 * The kernel's messages of what the division of `values` holds that does not fit its frame
 * (#341), after the window: mullions and transoms without width or outside the frame, fields
 * not wider (higher) than zero, a grid that does not fit them. The frame of a leg of a corner
 * window has its installation gap at the far end only and ends at the corner, on its side
 * `cornerSide` seen from outside, with half the corner post, or with nothing for one all of glass.
 */
function divisionErrors(
  values: MockWindowParameters,
  cornerSide: WallSide | null,
  secondLeg = false,
): string[] {
  const on = secondLeg ? CORNER_DIVISION : DIVISION;
  if (values[on] !== true || (secondLeg && values[CORNER] !== true) || values[WINDOW_KIND] === "empty") {
    return [];
  }
  const read = windowValues(values);
  const post = read["corner.post"] === true ? Number(read["corner.post.width"]) : 0;
  const width = (side: string) =>
    side === cornerSide ? post / 2 : Number(read[`frame.widths.${side}`]);
  // The second leg is as wide as its leg, not as the rough opening of the window.
  const gap = Number(values.installationGap ?? 0.01);
  const frameWidth =
    cornerSide === null
      ? Number(read.frameWidth)
      : roundCoordinate(Number(secondLeg ? read["corner.legWidth"] : values.width) - gap);
  const clear: [number, number][] = [
    [width("left"), frameWidth - width("right")],
    [width("bottom"), Number(read.frameHeight) - width("top")],
  ].map(([from, to]) => [roundCoordinate(from), roundCoordinate(to)]);
  const messages: string[] = [];
  (secondLeg ? CORNER_BARS : BARS).forEach((key, axis) => {
    const [from, to] = clear[axis];
    const [place, wide] = axis === 0 ? ["column", "wider"] : ["row", "higher"];
    const extents = barsOf(values, key, on).map(([position, barWidth]) => [
      roundCoordinate(position - barWidth / 2),
      roundCoordinate(position + barWidth / 2),
      barWidth,
    ]);
    let inside = true;
    extents.forEach(([start, end, barWidth], index) => {
      if (barWidth <= 0) {
        messages.push(`${key} ${index + 1} width must be greater than zero`);
        inside = false;
      } else if (start < from || end > to) {
        messages.push(`${key} ${index + 1} must lie inside the frame from ${from} to ${to}`);
        inside = false;
      }
    });
    if (!inside) {
      return;
    }
    let edge = from;
    [...extents, [to, to]].forEach(([start, end], index) => {
      if (roundCoordinate(start - edge) <= 0) {
        messages.push(
          `${secondLeg ? CORNER_FIELDS : FIELDS} ${place} ${index + 1} must be ${wide} than zero`,
        );
      }
      edge = end;
    });
  });
  if (secondLeg) {
    return messages;
  }
  const fields = storedFields(values);
  const [rows, perRow] = gridSize(values);
  if (fields !== null && fields.length !== rows * perRow) {
    messages.push(`${FIELDS} must be a grid of ${rows} × ${perRow} fields (rows × columns)`);
  }
  return messages;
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
  } else if (
    ["sillInterior", "sillExterior", DIVISION, CORNER, CORNER_DIVISION, "corner.post"].includes(
      key,
    ) &&
    value !== true
  ) {
    // The corner and its division take their values with them; a corner post that is off has
    // no width (the record has `null` for it, #441).
    for (const field of Object.keys(next).filter((other) => other.startsWith(`${key}.`))) {
      delete next[field];
    }
  } else if (([...BARS, FIELDS] as string[]).includes(key)) {
    return withDivisionTable(next, key, Array.isArray(value) ? value : []);
  } else if ((CORNER_BARS as readonly string[]).includes(key)) {
    // Only while the division of the second leg is on, without a grid of fields: they are fixed.
    if (next[CORNER] === true && next[CORNER_DIVISION] === true) {
      next[key] = cellsOf(Array.isArray(value) ? value : [], ["position", "width"]);
    }
    return next;
  }
  // A width of a side only while they are per side, a value of a sill only while it is on.
  const [owner] = key.split(".");
  const intoExisting =
    key.startsWith("frame.widths.")
      ? next[FRAME_SIDES] === "perSide"
      : key === "corner.post.width"
        ? next[CORNER] === true && next["corner.post"] !== false
        : key === CORNER_DIVISION
          ? next[CORNER] === true
          : ["sillInterior", "sillExterior", DIVISION, CORNER].includes(owner) && key !== owner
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
 * value outside the bounds of its field (not the rough opening and the rise of an arch, which
 * have their own), then each width of the frame of a standard window that is not less than
 * half the frame size across it, then what its division holds that does not fit the frame
 * (#341), then what its shape does not allow (#439, with their codes).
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
        : key.startsWith("corner.")
          ? values[CORNER] === true && (key !== "corner.post.width" || values["corner.post"] !== false)
          : true;
  for (const parameter of MOCK_WINDOW_PARAMETERS) {
    const value = values[parameter.key];
    if (
      !inRecord(parameter.key) ||
      // The rise of an arch has its own messages (#439).
      ["width", "height", "archRise"].includes(parameter.key) ||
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
  const cornerEnd = values["corner.end"] === "start" ? "start" : "end";
  messages.push(
    ...divisionErrors(
      values,
      values[CORNER] === true ? sideOfEnd(cornerEnd, opening.exteriorSide ?? "left") : null,
    ),
  );
  return [
    ...messages.map(
      (message): ProjectDiagnostic => ({
        severity: "error",
        entityId: opening.entityId,
        recordPath: openingRecordPath(opening),
        message: `window opening ${opening.entityId} ${message}`,
      }),
    ),
    ...shapeErrors(opening, values, openingRecordPath(opening)),
  ];
}

/**
 * The kernel's Validation Errors of the corner of the window `opening` with the values `values`
 * in the walls `walls` (#441), after those of its fields: a corner on a window that is no
 * standard window, no L corner with a straight wall at the end it names
 * (`cornerWithoutConnection`), the own leg not ending at the crossing of the axes
 * (`cornerWindowNotAtCorner`), and what the division of the second leg holds that does not fit
 * its frame. None for a window without a corner.
 */
export function cornerErrors(
  opening: SceneOpening,
  values: MockWindowParameters,
  walls: readonly SceneWall[],
): ProjectDiagnostic[] {
  if (values[CORNER] !== true) {
    return [];
  }
  const read = windowValues(values);
  const id = opening.entityId;
  const end = read["corner.end"] === "start" ? "start" : "end";
  const found: { message: string; code?: string }[] = [];
  if (values[WINDOW_KIND] === "empty") {
    found.push({ message: `with a corner must be a window of the kind standard` });
  }
  const wall = walls.find(({ entityId }) => entityId === opening.hostId);
  const geometry =
    wall === undefined
      ? null
      : cornerGeometry(wall, walls, end, Number(read["corner.legWidth"]));
  if (geometry === null) {
    found.push({
      message: `has no L corner with a straight wall at the ${end} of its wall ${opening.hostId}`,
      code: CORNER_WITHOUT_CONNECTION,
    });
  } else {
    const [from, to] = alongWall(opening);
    if (Math.abs((end === "start" ? from : to) - geometry.along) > AT_CORNER_TOLERANCE) {
      found.push({
        message: `does not end at the corner of its wall ${opening.hostId} with ${geometry.partner.entityId} at ${roundCoordinate(geometry.along)}`,
        code: CORNER_WINDOW_NOT_AT_CORNER,
      });
    }
    const cornerSide = sideOfEnd(
      geometry.partnerEnd,
      geometry.partnerExterior(opening.exteriorSide ?? "left"),
    );
    found.push(...divisionErrors(values, cornerSide, true).map((message) => ({ message })));
  }
  return found.map(({ message, code }) => ({
    severity: "error",
    entityId: id,
    recordPath: openingRecordPath(opening),
    message: `window opening ${id} ${message}`,
    ...(code === undefined ? {} : { code }),
  }));
}

/** The openings of `scene`; none where it has none. */
export function openingsOf(scene: StoreyScene): readonly SceneOpening[] {
  return scene.openings ?? [];
}

/** `openings` as the kernel lists them, by file `objects/<wall>/<id>.json`: by wall, then by ID. */
export function inRecordOrder(openings: readonly SceneOpening[]): SceneOpening[] {
  return [...openings].sort(
    (a, b) => a.hostId.localeCompare(b.hostId) || a.entityId.localeCompare(b.entityId),
  );
}

/**
 * `scene` with the windows and doors of the wall `wallId` kept in place in plan when its start
 * moves `by` metres along the axis, like the kernel (`shift_openings`, „Stutzen“ and
 * „Anpassen“): their centre shrinks by `by`, rounded to 1e-9 m. Their ends and warnings follow
 * from the wall (see {@link withOpenings}).
 */
export function withShiftedOpenings<Scene extends StoreyScene>(
  scene: Scene,
  wallId: string,
  by: number,
): Scene {
  if (!openingsOf(scene).some((opening) => opening.hostId === wallId)) {
    return scene;
  }
  return {
    ...scene,
    openings: openingsOf(scene).map((opening) =>
      opening.hostId === wallId
        ? { ...opening, centerDistance: roundCoordinate(opening.centerDistance - by) }
        : opening,
    ),
  };
}

/**
 * `scene` with the windows and doors of the wall `wallId` given to the new walls of `parts`,
 * each `[distance, new ID]` with the distance from the start of the axis at which that part
 * begins, in increasing order, like the kernel (`move_openings_into_parts`, „Wand teilen“,
 * „Stutzen“ of a middle piece and „Teilen“): an opening whose centre lies at the distance of a
 * part or beyond, up to the next one, goes into it with its centre from where the part begins,
 * rounded to 1e-9 m; one before the first part stays.
 */
export function withOpeningsInParts<Scene extends StoreyScene>(
  scene: Scene,
  wallId: string,
  parts: readonly (readonly [number, string])[],
): Scene {
  if (!openingsOf(scene).some((opening) => opening.hostId === wallId)) {
    return scene;
  }
  const moved = openingsOf(scene).map((opening) => {
    const part =
      opening.hostId === wallId
        ? [...parts].reverse().find(([distance]) => opening.centerDistance >= distance)
        : undefined;
    return part === undefined
      ? opening
      : {
          ...opening,
          hostId: part[1],
          centerDistance: roundCoordinate(opening.centerDistance - part[0]),
        };
  });
  return {
    ...scene,
    openings: inRecordOrder(moved),
  };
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

/** Where `opening` lies along the axis of its wall: from and to (metres). */
function alongWall(opening: SceneOpening): [number, number] {
  return [opening.centerDistance - opening.width / 2, opening.centerDistance + opening.width / 2];
}

/**
 * The directions in which `opening` reaches beyond `wall`, like the kernel derives them (ADR
 * 0018): in the order top, bottom, start, end; empty for one that lies whole in it.
 */
function protrusions(
  opening: SceneOpening,
  wall: SceneWall,
  pocket?: [number, number],
): Protrusion[] {
  // The pocket of a pocket door reaches beyond the wall like the door (#443).
  const [from, to] =
    pocket === undefined
      ? alongWall(opening)
      : [Math.min(alongWall(opening)[0], pocket[0]), Math.max(alongWall(opening)[1], pocket[1])];
  const beyond: [boolean, Protrusion][] = [
    [opening.top > wall.height + FIT_TOLERANCE, "top"],
    [opening.bottom < -FIT_TOLERANCE, "bottom"],
    [from < -FIT_TOLERANCE, "start"],
    [to > wallLength(wall) + FIT_TOLERANCE, "end"],
  ];
  return beyond.filter(([is]) => is).map(([, direction]) => direction);
}

/**
 * The kernel's error „Öffnung berührt ihre Wand nicht“ of `opening` in `wall` (ADR 0018): its
 * rough opening has no point in common with the wall, touching at an edge or a corner is
 * enough; none for one that touches it.
 */
function detachedMessages(
  opening: SceneOpening,
  wall: SceneWall,
  walls: readonly SceneWall[] = [],
): string[] {
  const common = (a: number, b: number, extent: number) =>
    a <= extent + FIT_TOLERANCE && b >= -FIT_TOLERANCE;
  const touches = (part: SceneOpening, host: SceneWall) => {
    const [from, to] = alongWall(part);
    return common(from, to, wallLength(host)) && common(part.bottom, part.top, host.height);
  };
  // A corner window touches as a whole, by either leg (#440).
  const leg = legOf(opening, walls);
  const legWall =
    leg === null ? undefined : walls.find(({ entityId }) => entityId === leg.hostId);
  return touches(opening, wall) || (leg !== null && legWall !== undefined && touches(leg, legWall))
    ? []
    : [
        `${typeOf(opening)} opening ${opening.entityId} does not touch its host wall ${wall.entityId}`,
      ];
}

/** The record path of `opening`, in the folder of its wall. */
export function openingRecordPath(opening: Pick<SceneOpening, "entityId" | "hostId">): string {
  return `objects/${opening.hostId}/${opening.entityId}.json`;
}

/** Every opening of the project of `state` with its wall, in the order of the scenes. */
function openingsWithWalls(
  state: MockProjectState,
): { opening: SceneOpening; wall: SceneWall; walls: readonly SceneWall[] }[] {
  return state.project.scenes.flatMap((scene) =>
    openingsOf(scene).flatMap((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      return wall === undefined ? [] : [{ opening, wall, walls: scene.walls }];
    }),
  );
}

/**
 * The kernel's Validation Errors „Öffnung berührt ihre Wand nicht“ of every opening of `state`
 * (ADR 0018), as it validates the project anew after every change.
 */
export function detachedErrors(state: MockProjectState): ProjectDiagnostic[] {
  return openingsWithWalls(state).flatMap(({ opening, wall, walls }) =>
    detachedMessages(opening, wall, walls).map(
      (message): ProjectDiagnostic => ({
        severity: "error",
        entityId: opening.entityId,
        recordPath: openingRecordPath(opening),
        message,
        code: SUBBLOCK_DETACHED,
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
  walls: readonly SceneWall[] = [],
): ProjectDiagnostic[] {
  const overlap = (a: [number, number], b: [number, number]) =>
    a[0] < b[1] - 1e-9 && b[0] < a[1] - 1e-9;
  const along = alongWall;
  // A corner window is checked by each leg in its wall, and the second legs of the corner
  // windows of the walls it is connected to count among the openings of a wall (#440).
  const errors: ProjectDiagnostic[] = [];
  const parts = [added, legOf(added, walls)].filter((part) => part !== null);
  for (const part of parts) {
    const others = openings.filter((other) => other.entityId !== added.entityId);
    const candidates = [
      ...others.map((other) => ({ real: other, area: other })),
      ...others.flatMap((other) => {
        const leg = legOf(other, walls);
        return leg === null ? [] : [{ real: other, area: leg }];
      }),
    ];
    for (const { real, area } of candidates) {
      if (
        area.hostId === part.hostId &&
        overlap(along(part), along(area)) &&
        overlap([part.bottom, part.top], [area.bottom, area.top])
      ) {
        const [larger, smaller] = added.entityId > real.entityId ? [added, real] : [real, added];
        errors.push({
          severity: "error",
          entityId: larger.entityId,
          recordPath: openingRecordPath(larger),
          message: `${typeOf(larger)} opening ${larger.entityId} overlaps ${typeOf(smaller)} opening ${smaller.entityId}`,
          code: OPENINGS_OVERLAP,
        });
      }
    }
  }
  return errors;
}

/**
 * `scene` of the open project in `state` with each opening where its wall puts it now, like
 * the kernel derives it after every change: its ends from the axis of the wall, and the
 * directions in which it reaches beyond it (`protrudes`, ADR 0018), left out while it lies
 * whole in it, with the pocket of a pocket door where `pocketOf` gives it (#443). An opening
 * without its wall stays as it is.
 */
export function withOpenings<Scene extends StoreyScene>(
  scene: Scene,
  pocketOf: (opening: SceneOpening) => [number, number] | undefined = () => undefined,
): Scene {
  if (scene.openings === undefined || scene.openings === null) {
    return scene;
  }
  return {
    ...scene,
    openings: scene.openings.map((opening) => {
      const wall = scene.walls.find((candidate) => candidate.entityId === opening.hostId);
      if (wall === undefined) {
        return opening;
      }
      const { protrudes: _, ...rest } = opening;
      const directions = protrusions(opening, wall, pocketOf(opening));
      return withCorner(
        {
          ...rest,
          ends: openingEnds(wall, opening.centerDistance, opening.width),
          ...(directions.length > 0 ? { protrudes: directions } : {}),
        },
        scene.walls,
      );
    }),
  };
}
