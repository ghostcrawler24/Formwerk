import { useEffect, useMemo, useState } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  ProjectUnits,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField, type LengthFormat } from "../layout/contract";
import { roundCoordinate } from "../plan/WallPlan";
import { useProjectFields } from "./ReadOnlyField";
import { appearanceFields } from "./AppearanceInfobox";
import { attributePreview, useCadAttributeLists } from "./AttributePreviews";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import type { Selection } from "./Selection";
import { WALL_METHODS, type WallMethod } from "./WallMethods";
import type { WallPresets, WallTool } from "./WallTool";
import { lengthSymbol, lengthText, parseLength, useUnits } from "./Units";

/**
 * The infobox of a view while the calling component is mounted. With `wallTool` (while the
 * tool „Wand“ is on), even without a selection, first the field „Methode“ (a choice of the
 * Konstruktionsmethoden, see {@link methodField}), then the fields of {@link wallFields} for
 * the next wall it draws, from its Werkzeug-Voreinstellungen (see {@link presetSource}); a change
 * there saves the presets (`saveToolPresets`), changes nothing in the project and is no Undo
 * Step, and an error of the backend goes to `handleChange`; while the next wall takes the
 * active Layer (#177), last the field „Layer“ with it, read only (see {@link activeLayerField}).
 * Otherwise, with exactly one component
 * selected and that one a wall of `walls`, the fields of {@link wallFields} for it, in the
 * units of the project; otherwise nothing. Its values come from the parameter list of the
 * wall and from `objectParameters`, loaded anew for every new scene, so the infobox follows
 * Rückgängig, Wiederholen and every other change; so do the CAD Attributes of the project
 * (`cadAttributes`), for the previews of „Aufbau“ (#186) and the total thickness of an Assembly
 * of the presets. „Aufbau“, „Dicke“ and „Höhe“ go to the
 * core as `changeObjectParameters` (the Undo Step „Einstellungen ändern“); before it the
 * infobox calls `onChange`, so an input begun on the selection stops, and the answer of the
 * backend goes to `handleChange`. „Bezugsseite“ runs `switchReferenceSide`, the run of the
 * action „Bezugsseite“ (`switchReferenceSides`, „Bezugsseite ändern“).
 */
export function useWallInfobox({
  selection,
  walls,
  wallTool,
  onChange,
  switchReferenceSide,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  wallTool: Pick<
    WallTool,
    "presets" | "savePresets" | "method" | "chooseMethod" | "activeLayer"
  > | null;
  onChange: () => void;
  switchReferenceSide: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const wall = walls.find((candidate) => candidate.entityId === selectedId);
  const loaded = useWallParameters(wall === undefined ? null : wall.entityId, walls);
  const presets = wallTool?.presets ?? null;
  const attributes = useCadAttributeLists(wall !== undefined || presets !== null, walls);
  const assemblies =
    presets !== null && withAssembly(presets) && attributes !== null
      ? totalThicknesses(attributes)
      : null;
  const fields =
    wallTool !== null
      ? presets === null
        ? [methodField(wallTool.method, wallTool.chooseMethod)]
        : [methodField(wallTool.method, wallTool.chooseMethod), ...wallFields({ ...presetSource(presets, assemblies), attributes }, format, {
            parameter: async (key, value) => {
              const saved = await wallTool.savePresets([{ key, value }]);
              if (saved.status === "error") {
                handleChange(saved);
              }
            },
            referenceSide: async () => {
              const side = presets.parameters.find(
                (setting) => setting.key === "referenceSide",
              )?.value;
              const saved = await wallTool.savePresets([
                { key: "referenceSide", value: NEXT_REFERENCE_SIDE[String(side)] ?? "left" },
              ]);
              if (saved.status === "error") {
                handleChange(saved);
              }
            },
          }), ...activeLayerField(presets, wallTool.activeLayer)]
      : wall === undefined || loaded === null
        ? []
        : wallFields({ thickness: wall.thickness, height: wall.height, ...loaded, attributes }, format, {
          parameter: async (key, value) => {
            onChange();
            handleChange(await backend.changeObjectParameters([wall.entityId], [{ key, value }]));
          },
          referenceSide: switchReferenceSide,
        });
  // The presets of the next wall are no change of the project.
  const projectFields = useProjectFields(fields);
  useInfobox(wallTool === null ? projectFields : fields);
}

/**
 * The field „Methode“ of the wall tool: a choice of the Konstruktionsmethoden in the order of
 * the palette at the pointer, `method` chosen; a new one goes to `onChoose`, for the session,
 * not to the project.
 */
function methodField(method: WallMethod, onChoose: (method: WallMethod) => void): InfoboxField {
  return {
    kind: "choice",
    id: "method",
    label: "Methode",
    value: method,
    options: WALL_METHODS.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: (value) => {
      const chosen = WALL_METHODS.find((rule) => rule.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/**
 * The field „Layer“ of the next wall while it takes the active Layer `activeLayer` (#177):
 * read only, the Layers of the project from the parameter list of `presets` as options (one
 * the project lacks shows as an empty entry, the core falls back); none with `null`.
 */
function activeLayerField(presets: WallPresets, activeLayer: string | null): InfoboxField[] {
  const layer = valueOf(presets.list, "layerRef");
  if (activeLayer === null || layer === undefined) {
    return [];
  }
  return [
    {
      kind: "choice",
      id: "layer",
      label: layer.label,
      value: activeLayer,
      options: layer.options,
      readOnly: true,
      note: "Aktive Ebene: im Panel „Ebenen“ wählen",
      onChoose: () => undefined,
    },
  ];
}

/** The parameter list of the wall and the values of one wall, from the backend. */
interface WallParameters {
  readonly parameters: readonly ParameterDefinition[];
  readonly values: readonly ObjectParameter[];
}

/**
 * The parameter list of the wall and the values of the wall `wallId`, loaded anew whenever
 * `scene` (the walls of the view) is a new one; `null` without a wall and until loaded. While
 * the same wall is loaded anew, the values loaded before stay, so the fields do not vanish.
 */
function useWallParameters(
  wallId: string | null,
  scene: readonly SceneWall[],
): WallParameters | null {
  const backend = useBackend();
  const [loaded, setLoaded] = useState<(WallParameters & { wallId: string }) | null>(null);
  useEffect(() => {
    if (wallId === null) {
      return;
    }
    let current = true;
    void Promise.all([backend.parameterList("wall"), backend.objectParameters([wallId])]).then(
      ([parameters, values]) => {
        if (!current) {
          return;
        }
        setLoaded(
          parameters.status === "ok" && values.status === "ok"
            ? { wallId, parameters: parameters.data, values: values.data }
            : null,
        );
      },
    );
    return () => {
      current = false;
    };
  }, [backend, wallId, scene]);
  return loaded !== null && loaded.wallId === wallId ? loaded : null;
}

/**
 * The Reference Side after the one named, as the infobox switches that of the next wall:
 * links → Mitte → rechts → links; Schicht and Frei go to links. It mirrors the rule of the
 * core for placed walls (`next_side` of `switch_reference_sides` in
 * crates/project-kernel/src/reference_side_switch.rs, the command `switchReferenceSides`)
 * for the Werkzeug-Voreinstellungen, which never go through that command: a change of the
 * rule there belongs here too.
 */
const NEXT_REFERENCE_SIDE: Readonly<Record<string, string>> = {
  left: "center",
  center: "right",
  right: "left",
};

/** Whether the Werkzeug-Voreinstellungen `presets` give the next wall an Assembly. */
function withAssembly(presets: WallPresets): boolean {
  return presets.parameters.some(({ key, value }) => key === "structure" && value === "assembly");
}

/** The sum of the thicknesses of the layers of each Assembly of `attributes`, by its ID. */
function totalThicknesses(attributes: readonly CadAttributeList[]): Map<string, number> {
  const thicknesses = new Map<string, number>();
  for (const entry of attributes.find((list) => list.kind === "assembly")?.entries ?? []) {
    const layers = valueOf(entry.values, "layers")?.value;
    if (!Array.isArray(layers)) {
      continue;
    }
    const sum = layers.reduce((total, row) => {
      const thickness = valueOf(row, "thickness")?.value;
      return total + (typeof thickness === "number" ? thickness : 0);
    }, 0);
    // Rounded to a nanometre, so that 0.015 + 0.3 + 0.05 is 0.365.
    thicknesses.set(entry.id, roundCoordinate(sum));
  }
  return thicknesses;
}

/**
 * The next wall of the wall tool as the infobox shows it, from the Werkzeug-Voreinstellungen
 * `presets`: their thickness, or with an Assembly its total thickness from `assemblies` (until
 * known the infobox leaves „Dicke“ out), and their height (read only with a Top Storey, as
 * the parameter list says).
 */
function presetSource(
  presets: WallPresets,
  assemblies: ReadonlyMap<string, number> | null,
): Omit<WallSource, "attributes"> {
  const value = (key: string) => valueOf(presets.parameters, key)?.value;
  const length = (key: string) => {
    const metres = value(key);
    return typeof metres === "number" ? metres : null;
  };
  return {
    thickness:
      value("structure") === "assembly"
        ? (assemblies?.get(String(value("assemblyRef"))) ?? null)
        : length("thickness"),
    height: length("height"),
    parameters: presets.list,
    values: presets.parameters.map(({ key, value }) => ({ key, value, varied: false })),
  };
}

/** The lengths of the infobox in the units of the project `units`, e.g. „24.0“ cm. */
export function infoboxLengthFormat(units: ProjectUnits): LengthFormat {
  return {
    symbol: lengthSymbol(units),
    text: (metres) => lengthText(metres, units),
    parse: (text) => parseLength(text, units),
  };
}

/**
 * What the infobox shows of a wall, drawn or (with the tool „Wand“) the next one: its
 * resolved total thickness, its resolved height, the parameter list of the wall and the
 * values of its parameters, and the CAD Attributes of the project for the previews (`null`
 * until loaded). A length that is `null` (e.g. the thickness of an Assembly of the presets)
 * leaves its field out.
 */
export interface WallSource extends WallParameters {
  readonly thickness: number | null;
  readonly height: number | null;
  readonly attributes: readonly CadAttributeList[] | null;
}

/** What changing each field does; the source decides (the project or the presets). */
export interface WallFieldChanges {
  /** Gives the parameter `key` the value `value`. */
  readonly parameter: (key: string, value: ParameterValue | null) => void | Promise<void>;
  /** Switches the Reference Side on: links → Mitte → rechts → links. */
  readonly referenceSide: () => void | Promise<void>;
}

/**
 * The fields of the infobox for the wall `source`, in their order: „Aufbau“ (a choice of
 * the Assemblies of the project with their previews, only while the parameter list says the
 * Assembly applies),
 * „Dicke“ (a length, read only while the parameter list says the thickness does not apply,
 * i.e. with an Assembly, then the total thickness of the Assembly), „Höhe“ (a length, read
 * only while the height does not apply, i.e. with a Top Storey, then the resolved height up
 * to it), „Bezugsseite“ (the label of its option, with the button to switch on), „Bezugsgeschoss“
 * (a choice of the Storeys, not for the presets, #324), „Konturstift“ and „Oberfläche“ (see
 * {@link appearanceFields}) and „Umbau-Status“. Each
 * field but „Oberfläche“ takes its label from the parameter list; one whose parameter the list lacks, or
 * whose length `source` lacks, is left out. Further fields come in here.
 */
export function wallFields(
  source: WallSource,
  format: LengthFormat,
  change: WallFieldChanges,
): InfoboxField[] {
  const fields: InfoboxField[] = [];
  const assembly = parameterOf(source, "assemblyRef");
  if (assembly !== undefined && applies(source, assembly)) {
    const value = sourceValue(source, "assemblyRef");
    fields.push({
      kind: "choice",
      id: "assembly",
      label: assembly.label,
      value: typeof value === "string" ? value : "",
      options: assembly.options.map((option) => ({
        ...option,
        preview:
          source.attributes === null
            ? null
            : attributePreview(source.attributes, "assembly", option.value),
      })),
      onChoose: (id) => change.parameter("assemblyRef", id),
    });
  }
  const thickness = parameterOf(source, "thickness");
  if (thickness !== undefined && source.thickness !== null) {
    const readOnly = !applies(source, thickness);
    fields.push({
      kind: "length",
      id: "thickness",
      label: thickness.label,
      value: source.thickness,
      format,
      readOnly,
      note: readOnly ? "Dicke aus dem Aufbau" : undefined,
      onCommit: (metres) => change.parameter("thickness", metres),
    });
  }
  const height = parameterOf(source, "height");
  if (height !== undefined && source.height !== null) {
    const readOnly = !applies(source, height);
    fields.push({
      kind: "length",
      id: "height",
      label: height.label,
      value: source.height,
      format,
      readOnly,
      note: readOnly ? "Höhe bis zum oberen Geschoss" : undefined,
      onCommit: (metres) => change.parameter("height", metres),
    });
  }
  const side = parameterOf(source, "referenceSide");
  if (side !== undefined) {
    const value = sourceValue(source, "referenceSide");
    fields.push({
      kind: "cycle",
      id: "reference-side",
      label: side.label,
      value: side.options.find((option) => option.value === value)?.label ?? String(value ?? ""),
      onNext: change.referenceSide,
    });
  }
  // The Base Storey of a wall of the project (#324); the presets have none.
  const baseStorey = parameterOf(source, "baseStorey");
  if (baseStorey !== undefined && valueOf(source.values, "baseStorey") !== undefined) {
    const value = sourceValue(source, "baseStorey");
    fields.push({
      kind: "choice",
      id: "base-storey",
      label: baseStorey.label,
      value: typeof value === "string" ? value : "",
      options: baseStorey.options.map(({ value: option, label }) => ({ value: option, label })),
      onChoose: (chosen) => change.parameter("baseStorey", chosen),
    });
  }
  fields.push(
    ...appearanceFields("", source.parameters, source.values, source.attributes, change.parameter),
  );
  // The Renovation Status of every component (#319), after the fields of the wall.
  const status = parameterOf(source, "renovationStatus");
  if (status !== undefined) {
    const value = sourceValue(source, "renovationStatus");
    fields.push({
      kind: "choice",
      id: "renovation-status",
      label: status.label,
      value: typeof value === "string" ? value : "",
      options: status.options.map(({ value: option, label }) => ({ value: option, label })),
      onChoose: (chosen) => change.parameter("renovationStatus", chosen),
    });
  }
  return fields;
}

function parameterOf(source: WallSource, key: string): ParameterDefinition | undefined {
  return valueOf(source.parameters, key);
}

function sourceValue(source: WallSource, key: string): ParameterValue | null {
  return valueOf(source.values, key)?.value ?? null;
}

/**
 * Whether `parameter` applies to the wall `source`: always without a condition, otherwise
 * while the parameter it names has one of its values (`null` for none), or with `negated`
 * none of them.
 */
function applies(source: WallSource, parameter: ParameterDefinition): boolean {
  const condition = parameter.condition;
  return (
    condition === null ||
    condition.values.includes(sourceValue(source, condition.key)) !== condition.negated
  );
}
