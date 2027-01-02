/*
 * The Window and Door Types of the mock (#344), like the kernel's `component/types.rs` and
 * `component/opening/standard_types.rs` (ADR 0015): an entry has a code, a name and the values
 * of a window or door without its position, size, side and height, the fields of its parameter
 * list but those of the groups Lage, Maße, Höhe, Darstellung and Eckfenster, its sides and what
 * is computed. A window that names its type in `typeRef` takes from it every value it has none
 * of its own: its own value before the value of the type before the standard value. Mock-Grenze:
 * a change to a type does not renew the reveal of its openings in the scene (the mock keeps the
 * reveal there); the core builds them anew.
 */

import type {
  CadAttributeKind,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  SceneOpening,
} from "../BackendClient";
import {
  MOCK_ATTRIBUTE_KINDS,
  mockAttributeParameters,
  mockNewAttributeValues,
  mockRecordPath,
  mockSettingProblem,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import { MOCK_DOOR_PARAMETERS, MOCK_DOOR_PRESETS } from "./Doors";
import type { MockProjectState } from "./MockProject";
import {
  MOCK_WINDOW_PARAMETERS,
  MOCK_WINDOW_PRESETS,
  openingRecordPath,
  type MockWindowParameters,
} from "./Openings";

/** The key of the type of a window or door. */
export const TYPE_REF = "typeRef";

/**
 * The Window and Door Types of the standard set of a new project (#346), like the kernel's
 * `component/opening/standard_types.rs`: the codes F01 to F03 and T01 to T03 with their names
 * and values. An existing project does not get them.
 */
export const MOCK_STANDARD_TYPES: Pick<MockAttributes, "windowType" | "doorType"> = (() => {
  const row = (cells: Record<string, ParameterValue>): ParameterSetting[] =>
    Object.entries(cells).map(([key, value]) => ({ key, value }));
  const window = (number: number, name: string, values: MockAttributeEntry["values"]) => ({
    id: `window-type-${String(number).padStart(3, "0")}`,
    values: { code: `F${String(number).padStart(2, "0")}`, name, ...values },
  });
  const sills = {
    sillExterior: true,
    "sillExterior.projection": 0.05,
    sillInterior: true,
    "sillInterior.projection": 0.03,
  };
  const glazing = (thickness: number) => ({
    "glazing.thickness": thickness,
    "glazing.panes": 2,
  });
  const door = (
    number: number,
    name: string,
    leaf: string,
    thickness: number,
    frame: string,
    frameWidth: number,
  ) => ({
    id: `door-type-${String(number).padStart(3, "0")}`,
    values: {
      code: `T${String(number).padStart(2, "0")}`,
      name,
      doorKind: "single",
      "leaf.kind": leaf,
      "leaf.thickness": thickness,
      "doorFrame.kind": frame,
      "doorFrame.width": frameWidth,
      undercut: 0.01,
      handle: true,
    },
  });
  return {
    windowType: [
      window(1, "Holz-Metall 1-flüglig", {
        "frame.width": 0.07,
        "frame.depth": 0.08,
        ...glazing(0.028),
        ...sills,
        division: true,
        "division.fields": [row({ operation: "tiltTurn", hinge: "left" })],
      }),
      window(2, "Holz-Metall 2-flüglig", {
        "frame.width": 0.07,
        "frame.depth": 0.08,
        ...glazing(0.028),
        ...sills,
        division: true,
        "division.mullions": [row({ position: 0.6, width: 0.08 })],
        "division.fields": [
          row({ operation: "turn", hinge: "left" }),
          row({ operation: "tiltTurn", hinge: "right" }),
        ],
      }),
      window(3, "Festverglasung", {
        "frame.width": 0.05,
        "frame.depth": 0.08,
        ...glazing(0.032),
      }),
    ],
    doorType: [
      door(1, "Innentür 80/200", "plain", 0.04, "wraparound", 0.05),
      door(2, "Wohnungseingang 90/210", "plain", 0.068, "block", 0.07),
      door(3, "Glastür", "allGlass", 0.012, "block", 0.04),
    ],
  };
})();

/** The kinds of the types and the kind of opening of each. */
const TYPE_KINDS = { windowType: "window", doorType: "door" } as const;

/** The pattern of the codes of each kind of type: its prefix and how many digits. */
const CODE_PATTERNS = { windowType: ["F", 2], doorType: ["T", 2] } as const;

/** The groups of the fields that stay with the window or door, the corner of a window too. */
const OWN_GROUPS: readonly ParameterDefinition["group"][] = [
  "placement",
  "dimensions",
  "height",
  "display",
  "general",
  "corner",
];

/** The sides of a window or door, which stay with it. */
const SIDES = ["exteriorSide", "hingeSide", "swingSide", "slideTo"];

/** Whether `kind` is a Window or Door Type. */
export function isTypeKind(kind: CadAttributeKind): kind is keyof typeof TYPE_KINDS {
  return kind in TYPE_KINDS;
}

/** The kind of type a window or door names: a Window Type, a Door Type. */
export function typeKindOf(opening: "window" | "door"): keyof typeof TYPE_KINDS {
  return opening === "door" ? "doorType" : "windowType";
}

function openingParametersOf(kind: keyof typeof TYPE_KINDS): readonly ParameterDefinition[] {
  return TYPE_KINDS[kind] === "door" ? MOCK_DOOR_PARAMETERS : MOCK_WINDOW_PARAMETERS;
}

/** Whether the field `parameter` of a window or door is a value of its type. */
function isTypeValue(parameter: ParameterDefinition): boolean {
  return (
    parameter.readOnly !== true &&
    !OWN_GROUPS.includes(parameter.group) &&
    !SIDES.includes(parameter.key) &&
    parameter.key !== TYPE_REF
  );
}

/** The keys of the values of a type of `kind`, in the order of the parameter list. */
export function typeKeys(kind: keyof typeof TYPE_KINDS): string[] {
  return openingParametersOf(kind)
    .filter(isTypeValue)
    .map(({ key }) => key);
}

/**
 * The parameter list of an entry of `kind`, like the kernel's: for a Window or Door Type its
 * code, its name and the values of a window or door, each optional; else the mock's list.
 */
export function mockKindParameters(
  kind: CadAttributeKind,
  attributes: MockAttributes,
): ParameterDefinition[] {
  const list = mockAttributeParameters(kind, attributes);
  if (!isTypeKind(kind)) {
    return list;
  }
  return [
    ...list,
    ...openingParametersOf(kind)
      .filter(isTypeValue)
      .map((parameter) => ({ ...parameter, optional: true })),
  ];
}

/**
 * The kernel's error for the first of `settings` that no entry of `kind` can have, each in its
 * order: its key and the kind of its value; `null` if they fit.
 */
export function mockSettingsProblem(
  kind: CadAttributeKind,
  settings: readonly ParameterSetting[],
  attributes: MockAttributes,
): string | null {
  const list = mockKindParameters(kind, attributes);
  const label = MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
  const owner = `${kind === "assembly" || kind === "overrideRule" ? "an" : "a"} ${label}`;
  for (const setting of settings) {
    const problem = mockSettingProblem(list, setting, owner);
    if (problem !== null) {
      return `invalid change: ${problem}`;
    }
  }
  return null;
}

/** The values of a new entry of `kind`: of a type its next code, its name and the presets. */
export function mockNewKindValues(
  kind: CadAttributeKind,
  attributes: MockAttributes,
): Record<string, ParameterValue | null> {
  const values = mockNewAttributeValues(kind, attributes);
  if (!isTypeKind(kind)) {
    return values;
  }
  const presets = TYPE_KINDS[kind] === "door" ? MOCK_DOOR_PRESETS : MOCK_WINDOW_PRESETS;
  return {
    code: nextTypeCode(kind, attributes[kind]),
    ...values,
    ...Object.fromEntries(typeKeys(kind).map((key) => [key, presets[key] ?? null])),
  };
}

/**
 * The values of the type `entry` of `kind` as the core reads them: its own, else the standard
 * values of the window or door.
 */
export function mockTypeEntryValues(
  kind: CadAttributeKind,
  entry: MockAttributeEntry,
): MockAttributeEntry["values"] {
  if (!isTypeKind(kind)) {
    return entry.values;
  }
  const presets = TYPE_KINDS[kind] === "door" ? MOCK_DOOR_PRESETS : MOCK_WINDOW_PRESETS;
  return {
    ...Object.fromEntries(typeKeys(kind).map((key) => [key, presets[key] ?? null])),
    ...entry.values,
  };
}

/** The next free code of a type of `kind` among `entries`: after the highest of its pattern. */
export function nextTypeCode(
  kind: keyof typeof TYPE_KINDS,
  entries: readonly MockAttributeEntry[],
): string {
  const [prefix, digits] = CODE_PATTERNS[kind];
  const pattern = new RegExp(`^${prefix}(\\d+)$`);
  const highest = Math.max(
    0,
    ...entries.map((entry) => Number(pattern.exec(String(entry.values.code ?? ""))?.[1] ?? 0)),
  );
  return `${prefix}${String(highest + 1).padStart(digits, "0")}`;
}

/** The values the type `typeRef` of `attributes` gives a window or door of `opening`. */
export function typeValues(
  attributes: MockAttributes,
  opening: "window" | "door",
  typeRef: ParameterValue | null | undefined,
): MockWindowParameters {
  const kind = typeKindOf(opening);
  const entry = attributes[kind].find(({ id }) => id === typeRef);
  if (entry === undefined) {
    return {};
  }
  const keys = typeKeys(kind);
  return Object.fromEntries(Object.entries(entry.values).filter(([key]) => keys.includes(key)));
}

/**
 * The parameters of the windows and doors of `state` when the types `deleted` go (#346): each
 * that names one gets the values it resolved to into its own and loses `typeRef`, as „Kein
 * Typ“ does. The map of `state` itself when no deleted ID is a type any opening names.
 */
export function withoutDeletedTypes(
  state: MockProjectState,
  deleted: readonly string[],
): MockProjectState["parameters"] {
  const gone = (id: unknown) => typeof id === "string" && deleted.includes(id);
  if (![...state.parameters.values()].some((own) => gone(own.typeRef))) {
    return state.parameters;
  }
  return new Map(
    [...state.parameters].map(([entityId, own]) => {
      if (!gone(own.typeRef)) {
        return [entityId, own];
      }
      const kind = state.attributes.doorType.some(({ id }) => id === own.typeRef) ? "door" : "window";
      const { typeRef: _typeRef, ...rest } = own;
      return [entityId, { ...typeValues(state.attributes, kind, own.typeRef), ...rest }];
    }),
  );
}

/** How many windows and doors of `state` name the type `id` (`typeRef`, #344). */
export function typeUsages(state: MockProjectState, id: string): number {
  return [...state.parameters.values()].filter((own) => own.typeRef === id).length;
}

/**
 * The Building Materials `values` name for the parts of a window or door whose types are of
 * `kind`, each with its key, e.g. `frame.materialRef` (#638).
 */
function materialReferences(
  kind: keyof typeof TYPE_KINDS,
  values: MockWindowParameters,
): (readonly [key: string, id: string])[] {
  return openingParametersOf(kind).flatMap((parameter) => {
    const id = values[parameter.key];
    return parameter.attributeKind === "buildingMaterial" && typeof id === "string" && id !== ""
      ? [[parameter.key, id] as const]
      : [];
  });
}

/**
 * The kernel's errors of the Building Materials `own`, what the record of `opening` keeps of its
 * values, names for its parts and `attributes` lack (#638).
 */
export function partMaterialErrors(
  attributes: MockAttributes,
  opening: Pick<SceneOpening, "entityId" | "hostId" | "kind">,
  own: MockWindowParameters,
): ProjectDiagnostic[] {
  return materialReferences(typeKindOf(opening.kind), own)
    .filter(([, material]) => !attributes.buildingMaterial.some(({ id }) => id === material))
    .map(([key, material]) => ({
      severity: "error",
      entityId: opening.entityId,
      recordPath: openingRecordPath(opening),
      message: `${opening.kind} ${opening.entityId} parameters.${key} references missing Building Material ${material}`,
    }));
}

/** `values` of a window or door of `opening` without the values a type holds. */
export function withoutTypeValues(
  values: MockWindowParameters,
  opening: "window" | "door",
): MockWindowParameters {
  const keys = typeKeys(typeKindOf(opening));
  return Object.fromEntries(Object.entries(values).filter(([key]) => !keys.includes(key)));
}

/**
 * The kernel's error of a window or door that names a type `attributes` lack, e.g. `window
 * window-001 references.typeRef references missing Window Type window-type-009`; `null` for
 * none.
 */
export function typeRefError(
  attributes: MockAttributes,
  opening: { readonly entityId: string; readonly kind: "window" | "door" },
  typeRef: ParameterValue | null | undefined,
  recordPath: string,
): ProjectDiagnostic | null {
  if (typeRef === null || typeRef === undefined) {
    return null;
  }
  const kind = typeKindOf(opening.kind);
  if (attributes[kind].some(({ id }) => id === typeRef)) {
    return null;
  }
  const label = kind === "doorType" ? "Door Type" : "Window Type";
  return {
    severity: "error",
    entityId: opening.entityId,
    recordPath,
    message: `${opening.kind} ${opening.entityId} references.typeRef references missing ${label} ${String(typeRef)}`,
  };
}

/**
 * The kernel's errors of the types of `attributes`: a code twice in a kind, a Building Material
 * of a part the project lacks (#638).
 */
export function typeErrors(attributes: MockAttributes): ProjectDiagnostic[] {
  return (["windowType", "doorType"] as const).flatMap((kind) => {
    const label = kind === "doorType" ? "Door Type" : "Window Type";
    const entries = attributes[kind];
    return entries.flatMap((entry, index) => {
      const error = (message: string): ProjectDiagnostic => ({
        severity: "error",
        entityId: entry.id,
        recordPath: mockRecordPath(kind),
        message: `${label} ${entry.id} ${message}`,
      });
      const first = entries.find(({ values }) => values.code === entry.values.code);
      const codeTwice = first !== undefined && entries.indexOf(first) < index;
      return [
        ...(codeTwice
          ? [error(`code ${String(entry.values.code)} is already used by ${first.id}`)]
          : []),
        ...materialReferences(kind, entry.values)
          .filter(([, id]) => !attributes.buildingMaterial.some((material) => material.id === id))
          .map(([key, id]) => error(`values.${key} references missing Building Material ${id}`)),
      ];
    });
  });
}
