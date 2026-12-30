/*
 * What a new wall, slab, window, door or stair gets from the Werkzeug-Voreinstellungen in the mock,
 * as in the core's `tool_presets.rs`: a reference the project lacks falls back, with a notice
 * for the UI, and only the settings that apply with the others stay.
 */

import type {
  CadAttributeKind,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
} from "../BackendClient";
import { isMockUsedWith } from "./Attributes";
import { applicableSettings } from "./Conditions";
import { lineTypeFallback } from "./Contour";
import type { MockProjectState } from "./MockProject";

/** What the fallbacks of a kind need to know of it. */
interface PresetKind {
  /** Its name in the middle of a sentence, e.g. „die Wand“. */
  readonly subject: string;
  /** Its name in the genitive, e.g. „der Wand“. */
  readonly genitive: string;
  /**
   * For a kind with an Assembly: its plural, its thickness without Werkzeug-Voreinstellungen
   * (metres), and whether an Assembly that is not for it leaves the thickness of the presets.
   */
  readonly assembly?: {
    readonly use: "wall" | "slab";
    readonly plural: string;
    readonly thickness: number;
    readonly keepsThickness: boolean;
  };
  /** Whether a Building Material the project lacks falls back to none; else it stays. */
  readonly dropsMissingMaterial: boolean;
  /** The kind of its types, for one that has them. */
  readonly typeKind?: CadAttributeKind;
}

const KINDS = {
  wall: {
    subject: "die Wand",
    genitive: "der Wand",
    assembly: { use: "wall", plural: "Wände", thickness: 0.24, keepsThickness: true },
    dropsMissingMaterial: true,
  },
  slab: {
    subject: "die Decke",
    genitive: "der Decke",
    assembly: { use: "slab", plural: "Decken", thickness: 0.25, keepsThickness: false },
    dropsMissingMaterial: true,
  },
  window: {
    subject: "das Fenster",
    genitive: "des Fensters",
    dropsMissingMaterial: false,
    typeKind: "windowType",
  },
  door: {
    subject: "die Tür",
    genitive: "der Tür",
    dropsMissingMaterial: false,
    typeKind: "doorType",
  },
  stair: {
    subject: "die Treppe",
    genitive: "der Treppe",
    dropsMissingMaterial: true,
  },
} as const satisfies Record<string, PresetKind>;

/**
 * The settings of a new component of `tool` with the parameter list `list` from `parameters`,
 * and the notice in the core's words if one of them fell back, because the project in `state`
 * lacks what it names: a Top Storey to none, a Layer to the first one, an Assembly to the
 * standard thickness without Building Material (one that is not for walls to the thickness of
 * `parameters`), a Building Material of a wall, slab or part of a stair (#604) and the Surface of
 * a side to none, a
 * Line Type as {@link lineTypeFallback} says, a type to none, so that the opening carries the
 * values of the presets itself (#344). The Building Material of a part of a window or door
 * stays as it is, without a notice, and so does that of a part the stair does not have.
 */
export function newParameters(
  tool: keyof typeof KINDS,
  list: readonly ParameterDefinition[],
  parameters: readonly ParameterSetting[],
  { attributes, project }: MockProjectState,
): { settings: ParameterSetting[]; notice: string | null } {
  const { subject, genitive, assembly, dropsMissingMaterial, typeKind }: PresetKind = KINDS[tool];
  let settings = parameters.map((setting) => ({ ...setting }));
  const notices: string[] = [];
  for (let index = 0; index < settings.length; index += 1) {
    const { key, value: id } = settings[index];
    const definition = list.find((parameter) => parameter.key === key);
    if (definition === undefined || typeof id !== "string") {
      continue;
    }
    const missing = (what: string) => `${what} „${id}“ der Voreinstellung gibt es im Projekt nicht`;
    if (
      definition.kind === "storey" &&
      definition.optional &&
      !project.storeys.some((storey) => storey.id === id)
    ) {
      notices.push(`${missing("Das Geschoss")}; ${subject} hat kein oberes Geschoss.`);
      settings[index] = { key, value: null };
      continue;
    }
    const kind = definition.attributeKind;
    if (kind === null) {
      continue;
    }
    const found = attributes[kind].find((entry) => entry.id === id);
    if (
      kind === "assembly" &&
      assembly !== undefined &&
      (found === undefined || !isMockUsedWith(found, assembly.use))
    ) {
      const given = settings.find((setting) => setting.key === "thickness")?.value;
      const thickness =
        found !== undefined && assembly.keepsThickness && typeof given === "number"
          ? given
          : assembly.thickness;
      const reason =
        found === undefined
          ? missing("Den Aufbau")
          : `Der Aufbau „${id}“ der Voreinstellung ist nicht für ${assembly.plural}`;
      const metres = thickness.toFixed(2).replace(".", ",");
      notices.push(`${reason}; ${subject} hat die Dicke ${metres} m ohne Baustoff.`);
      settings = withoutAssembly(settings, index, thickness);
      // From the start again, like the core; what fell back before is there now.
      index = -1;
      continue;
    }
    if (found !== undefined) {
      continue;
    }
    let value: ParameterValue | null = null;
    if (kind === "layer") {
      const first = attributes.layer[0];
      if (first === undefined) {
        continue;
      }
      notices.push(`${missing("Den Layer")}; ${subject} liegt auf „${String(first.values.name)}“.`);
      value = first.id;
    } else if (kind === "buildingMaterial" && dropsMissingMaterial) {
      const { label } = definition;
      if (label === "Baustoff") {
        notices.push(`${missing("Den Baustoff")}; ${subject} hat keinen Baustoff.`);
      } else if (applicableSettings(list, settings).some((setting) => setting.key === key)) {
        notices.push(`${missing("Den Baustoff")}; ${subject} hat keinen „${label}“.`);
      } else {
        continue;
      }
    } else if (kind === "surface") {
      notices.push(`${missing("Die Oberfläche")}; die Seite zeigt die Oberfläche des Baustoffs.`);
    } else if (kind === "lineType") {
      const fallback = lineTypeFallback(attributes, genitive, key);
      notices.push(`${missing("Den Linientyp")}; ${fallback.line}.`);
      value = fallback.value;
    } else if (kind === typeKind) {
      notices.push(`${missing("Den Typ")}; ${subject} trägt seine Werte selbst.`);
    } else {
      continue;
    }
    settings[index] = { key, value };
  }
  return {
    settings: applicableSettings(list, settings),
    notice: notices.length === 0 ? null : notices.join(" "),
  };
}

/**
 * `settings` with `thickness` in place of the Assembly at `index`, without another thickness
 * and without Building Material, like the core's `without_assembly`.
 */
function withoutAssembly(
  settings: readonly ParameterSetting[],
  index: number,
  thickness: number,
): ParameterSetting[] {
  return [
    ...settings.flatMap((setting, position) => {
      if (position === index) {
        return [{ key: "thickness", value: thickness }];
      }
      if (setting.key === "thickness" || setting.key === "materialRef") {
        return [];
      }
      return [setting.key === "structure" ? { key: "structure", value: "thickness" } : setting];
    }),
    { key: "materialRef", value: null },
  ];
}
