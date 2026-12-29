/*
 * What a new wall, slab, window or door gets from the Werkzeug-Voreinstellungen in the mock, as in the core's
 * `tool_presets.rs`: a reference the project lacks falls back, with a notice for the UI, and
 * only the settings that apply with the others stay.
 */

import type { ParameterDefinition, ParameterSetting, ParameterValue } from "../BackendClient";
import { isMockUsedWith } from "./Attributes";
import { applicableSettings } from "./Conditions";
import { lineTypeFallback } from "./Contour";
import type { MockProjectState } from "./MockProject";

/** How the notices name each kind, and its thickness without Werkzeug-Voreinstellungen (metres). */
const KINDS = {
  wall: { name: "Wand", plural: "Wände", thickness: 0.24 },
  slab: { name: "Decke", plural: "Decken", thickness: 0.25 },
} as const;

/**
 * The settings of a new component of `tool` with the parameter list `list` from `parameters`,
 * and the notice in the core's words if one of them fell back, because the project in `state`
 * lacks what it names: a Top Storey to none, a Layer to the first one, an Assembly to the
 * standard thickness without Building Material (one that is not for walls to the thickness of
 * `parameters`), a Building Material and the Surface of a side to none, a Line Type as
 * {@link lineTypeFallback} says.
 */
export function newParameters(
  tool: keyof typeof KINDS,
  list: readonly ParameterDefinition[],
  parameters: readonly ParameterSetting[],
  { attributes, project }: MockProjectState,
): { settings: ParameterSetting[]; notice: string | null } {
  const { name, plural, thickness: standard } = KINDS[tool];
  let settings = parameters.map((setting) => ({ ...setting }));
  const notices: string[] = [];
  for (let index = 0; index < settings.length; index += 1) {
    const { key, value: id } = settings[index];
    const definition = list.find((parameter) => parameter.key === key);
    if (
      definition?.kind === "storey" &&
      definition.optional &&
      typeof id === "string" &&
      !project.storeys.some((storey) => storey.id === id)
    ) {
      notices.push(
        `Das Geschoss „${id}“ der Voreinstellung gibt es im Projekt nicht; die ${name} hat kein oberes Geschoss.`,
      );
      settings[index] = { key, value: null };
      continue;
    }
    const kind = definition?.attributeKind ?? null;
    if (kind === null || typeof id !== "string") {
      continue;
    }
    const found = attributes[kind].find((entry) => entry.id === id);
    if (kind === "assembly" && (found === undefined || !isMockUsedWith(found, tool))) {
      const given = settings.find((setting) => setting.key === "thickness")?.value;
      const thickness =
        found !== undefined && tool === "wall" && typeof given === "number" ? given : standard;
      const reason =
        found === undefined
          ? `Den Aufbau „${id}“ der Voreinstellung gibt es im Projekt nicht`
          : `Der Aufbau „${id}“ der Voreinstellung ist nicht für ${plural}`;
      const metres = thickness.toFixed(2).replace(".", ",");
      notices.push(`${reason}; die ${name} hat die Dicke ${metres} m ohne Baustoff.`);
      settings = withoutAssembly(settings, index, thickness);
      // From the start again, like the core; what fell back before is there now.
      index = -1;
      continue;
    }
    if (found !== undefined) {
      continue;
    }
    const missing = (article: string, noun: string, consequence: string) =>
      `${article} ${noun} „${id}“ der Voreinstellung gibt es im Projekt nicht; ${consequence}.`;
    let value: ParameterValue | null = null;
    if (kind === "layer") {
      const first = attributes.layer[0];
      if (first === undefined) {
        continue;
      }
      notices.push(missing("Den", "Layer", `die ${name} liegt auf „${String(first.values.name)}“`));
      value = first.id;
    } else if (kind === "buildingMaterial") {
      notices.push(missing("Den", "Baustoff", `die ${name} hat keinen Baustoff`));
    } else if (kind === "surface") {
      notices.push(missing("Die", "Oberfläche", "die Seite zeigt die Oberfläche des Baustoffs"));
    } else if (kind === "lineType") {
      const fallback = lineTypeFallback(attributes, name, key, id);
      notices.push(fallback.notice);
      value = fallback.value;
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

/** How the notices name a new window or door. */
const OPENINGS = { window: "das Fenster", door: "die Tür" } as const;

/**
 * The settings of a new window or door of `tool` with the parameter list `list` from
 * `parameters`, and the notice, like the core's `new_opening_parameters`: a type the project in
 * `state` lacks to none, so that the opening carries the values of the presets itself (#344), a
 * Layer it lacks to the first one; only the settings that apply with the others stay.
 */
export function newOpeningParameters(
  tool: keyof typeof OPENINGS,
  list: readonly ParameterDefinition[],
  parameters: readonly ParameterSetting[],
  { attributes }: MockProjectState,
): { settings: ParameterSetting[]; notice: string | null } {
  const subject = OPENINGS[tool];
  const types = tool === "door" ? attributes.doorType : attributes.windowType;
  const notices: string[] = [];
  const settings = parameters.map((setting): ParameterSetting => {
    const { key, value: id } = setting;
    if (key === "typeRef" && typeof id === "string" && !types.some((type) => type.id === id)) {
      notices.push(
        `Den Typ „${id}“ der Voreinstellung gibt es im Projekt nicht; ${subject} trägt seine Werte selbst.`,
      );
      return { key, value: null };
    }
    const [first] = attributes.layer;
    if (
      key === "layerRef" &&
      typeof id === "string" &&
      first !== undefined &&
      !attributes.layer.some((layer) => layer.id === id)
    ) {
      notices.push(
        `Den Layer „${id}“ der Voreinstellung gibt es im Projekt nicht; ${subject} liegt auf „${String(first.values.name)}“.`,
      );
      return { key, value: first.id };
    }
    return setting;
  });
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
