import { useMemo, useState } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  SceneSlab,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField, type LengthFormat } from "../layout/contract";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { parameterListOf } from "../project/questions";
import { useProjectFields } from "./ReadOnlyField";
import { appearanceFields } from "./AppearanceInfobox";
import { attributePreview, useCadAttributeLists } from "./AttributePreviews";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import type { Selection } from "./Selection";
import { infoboxLengthFormat } from "./WallInfobox";
import { useUnits } from "./Units";

/** The parameter list of the slab and the values of one slab or of the presets. */
export interface SlabSource {
  readonly parameters: readonly ParameterDefinition[];
  readonly values: readonly ObjectParameter[];
  /** The total thickness of the slab (of an Assembly), `null` until known. */
  readonly thickness: number | null;
  /** The height of the top face above the project zero (Projektnull), `null` for presets. */
  readonly top: number | null;
  readonly attributes: readonly CadAttributeList[] | null;
}

/** What changing each field does; the source decides (the project or the presets). */
export interface SlabFieldChanges {
  /** Gives the parameter `key` the value `value`. */
  readonly parameter: (key: string, value: ParameterValue | null) => void | Promise<void>;
}

/**
 * The Reference Side after the one named, as the infobox switches it: oben → unten → Mitte →
 * oben; Schicht and Frei go to oben (they need a boundary or offset, which the dialog sets).
 */
const NEXT_REFERENCE_SIDE: Readonly<Record<string, string>> = {
  top: "bottom",
  bottom: "center",
  center: "top",
};

/**
 * The fields of the infobox for the slab `source`, in their order: „Aufbau“ (a choice of the
 * Assemblies for slabs with their previews, while the parameter list says it applies), „Dicke“
 * (read only with an Assembly), „Bezugsseite“ (the label of its option, with the button to
 * switch on), „Bezugsgeschoss“ (a choice of the Storeys, not for the presets, #324), „Versatz“ (to the Storey, also 0 and less), „Funktion“, „Oberkante“ (the height
 * of the top above the project zero, read only, only for a slab of the project),
 * „Konturstift“ and „Oberfläche“ (see {@link appearanceFields}), „Layer“ and „Umbau-Status“. A field whose parameter the list lacks is left out.
 */
export function slabFields(
  source: SlabSource,
  format: LengthFormat,
  change: SlabFieldChanges,
): InfoboxField[] {
  const fields: InfoboxField[] = [];
  const value = (key: string): ParameterValue | null =>
    valueOf(source.values, key)?.value ?? null;
  const applies = (parameter: ParameterDefinition) =>
    parameter.condition === null ||
    parameter.condition.values.includes(value(parameter.condition.key)) !==
      parameter.condition.negated;
  const assembly = valueOf(source.parameters, "assemblyRef");
  if (assembly !== undefined && applies(assembly)) {
    const chosen = value("assemblyRef");
    fields.push({
      kind: "choice",
      id: "slab-assembly",
      label: assembly.label,
      value: typeof chosen === "string" ? chosen : "",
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
  const thickness = valueOf(source.parameters, "thickness");
  if (thickness !== undefined && source.thickness !== null) {
    const readOnly = !applies(thickness);
    fields.push({
      kind: "length",
      id: "slab-thickness",
      label: thickness.label,
      value: source.thickness,
      format,
      readOnly,
      note: readOnly ? "Dicke aus dem Aufbau" : undefined,
      onCommit: (metres) => change.parameter("thickness", metres),
    });
  }
  const side = valueOf(source.parameters, "referenceSide");
  if (side !== undefined) {
    const current = value("referenceSide");
    fields.push({
      kind: "cycle",
      id: "slab-reference-side",
      label: side.label,
      value: side.options.find((option) => option.value === current)?.label ?? String(current ?? ""),
      onNext: () => change.parameter("referenceSide", NEXT_REFERENCE_SIDE[String(current)] ?? "top"),
    });
  }
  // The Base Storey of a slab of the project (#324); the presets have none.
  const baseStorey = valueOf(source.parameters, "baseStorey");
  if (baseStorey !== undefined && valueOf(source.values, "baseStorey") !== undefined) {
    const chosen = value("baseStorey");
    fields.push({
      kind: "choice",
      id: "slab-base-storey",
      label: baseStorey.label,
      value: typeof chosen === "string" ? chosen : "",
      options: baseStorey.options.map(({ value: optionValue, label }) => ({
        value: optionValue,
        label,
      })),
      onChoose: (next) => change.parameter("baseStorey", next),
    });
  }
  const offset = valueOf(source.parameters, "baseOffset");
  const offsetValue = value("baseOffset");
  if (offset !== undefined && typeof offsetValue === "number") {
    fields.push({
      kind: "length",
      id: "slab-base-offset",
      label: offset.label,
      value: offsetValue,
      format,
      signed: true,
      onCommit: (metres) => change.parameter("baseOffset", metres),
    });
  }
  const functionParameter = valueOf(source.parameters, "function");
  if (functionParameter !== undefined) {
    const chosen = value("function");
    fields.push({
      kind: "choice",
      id: "slab-function",
      label: functionParameter.label,
      value: typeof chosen === "string" ? chosen : "",
      options: functionParameter.options.map(({ value: optionValue, label }) => ({
        value: optionValue,
        label,
      })),
      onChoose: (next) => change.parameter("function", next),
    });
  }
  if (source.top !== null) {
    fields.push({
      kind: "length",
      id: "slab-top",
      label: "Oberkante",
      value: source.top,
      format,
      readOnly: true,
      note: "Höhe der Oberkante über Projektnull",
      onCommit: () => undefined,
    });
  }
  fields.push(
    ...appearanceFields(
      "slab-",
      source.parameters,
      source.values,
      source.attributes,
      change.parameter,
    ),
  );
  for (const [key, id] of [
    ["layerRef", "slab-layer"],
    ["renovationStatus", "slab-renovation-status"],
  ] as const) {
    const parameter = valueOf(source.parameters, key);
    if (parameter !== undefined) {
      const chosen = value(key);
      fields.push({
        kind: "choice",
        id,
        label: parameter.label,
        value: typeof chosen === "string" ? chosen : "",
        options: parameter.options.map(({ value: optionValue, label }) => ({
          value: optionValue,
          label,
        })),
        onChoose: (next) => change.parameter(key, next),
      });
    }
  }
  return fields;
}

/**
 * The parameter list of the slab and the values of `slabId`, loaded anew whenever they may have
 * changed.
 */
function useSlabParameters(
  slabId: string | null,
): { parameters: readonly ParameterDefinition[]; values: readonly ObjectParameter[] } | null {
  const backend = useBackend();
  const load = useLoad();
  const [loaded, setLoaded] = useState<{
    slabId: string;
    parameters: ParameterDefinition[];
    values: ObjectParameter[];
  } | null>(null);
  useAnswerEffect(["components"], (failed) => {
    if (slabId === null) {
      return;
    }
    let current = true;
    void Promise.all([load(parameterListOf("slab")), backend.objectParameters([slabId])]).then(
      ([parameters, values]) => {
        if (current) {
          setLoaded(
            parameters.status === "ok" && values.status === "ok"
              ? { slabId, parameters: parameters.data, values: values.data }
              : null,
          );
          if (parameters.status === "error" || values.status === "error") {
            failed();
          }
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend, load, slabId]);
  return loaded !== null && loaded.slabId === slabId ? loaded : null;
}

/**
 * The fields of the infobox for the selected slab (#305): with exactly one component selected
 * and that one a slab of `slabs`, the fields of {@link slabFields} for it, in the units of the
 * project, loaded anew whenever they may have changed; a change goes to the core as
 * `changeObjectParameters` (the Undo Step „Einstellungen ändern“), after `onChange`, and the
 * answer to `handleChange`. Otherwise nothing. The fields of the tool *Decke* for the next
 * slab come from the tool itself, which offers none over a selected slab.
 */
export function useSlabInfobox({
  selection,
  slabs,
  onChange,
  handleChange,
}: {
  selection: Selection;
  slabs: readonly SceneSlab[] | null | undefined;
  onChange: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const slab = slabs?.find((candidate) => candidate.entityId === selectedId);
  const loaded = useSlabParameters(slab === undefined ? null : slab.entityId);
  const attributes = useCadAttributeLists(slab !== undefined);
  const fields =
    slab === undefined || loaded === null
      ? []
      : slabFields({ ...loaded, thickness: slab.thickness, top: slab.top, attributes }, format, {
          parameter: async (key, value) => {
            onChange();
            handleChange(await backend.changeObjectParameters([slab.entityId], [{ key, value }]));
          },
        });
  useInfobox(useProjectFields(fields));
}
