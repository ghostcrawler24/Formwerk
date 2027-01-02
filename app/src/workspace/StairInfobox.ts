import { useState } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  ProjectUnits,
  SceneStair,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField, type LengthFormat } from "../layout/contract";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { parameterListOf } from "../project/questions";
import { appearanceFields } from "./AppearanceInfobox";
import { useCadAttributeLists } from "./AttributePreviews";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import { useProjectFields } from "./ReadOnlyField";
import type { Selection } from "./Selection";
import { angleText, lengthSymbol, lengthText, parseNumber, useUnits } from "./Units";
import { infoboxLengthFormat } from "./WallInfobox";

/** The parameter list of the stair and the values of one stair or of the presets. */
export interface StairSource {
  readonly parameters: readonly ParameterDefinition[];
  /** Without the computed ones in the presets; a stair that cannot be laid out has none either. */
  readonly values: readonly ObjectParameter[];
  /** The CAD Attributes for the previews; `null` or missing until loaded. */
  readonly attributes?: readonly CadAttributeList[] | null;
}

/** What changing each field does; the source decides (the project or the presets). */
export interface StairFieldChanges {
  /** Gives the parameter `key` the value `value`. */
  readonly parameter: (key: string, value: ParameterValue | null) => void | Promise<void>;
}

/** The lengths and choices the infobox shows, in its order; the settings dialog has them all. */
const FIELDS: readonly { readonly key: string; readonly signed?: boolean }[] = [
  { key: "form" },
  { key: "walkingLineSide" },
  { key: "width" },
  { key: "spiral.turn" },
  { key: "spiral.angle" },
  { key: "baseStorey" },
  { key: "baseOffset", signed: true },
  { key: "topStorey" },
  { key: "topOffset", signed: true },
  { key: "riserMode" },
  { key: "targetRiser" },
  { key: "stepRule" },
];

/** The choices after the computed values. */
const LAST_FIELDS: readonly { readonly key: string }[] = [{ key: "construction" }];

/**
 * The fields of the infobox for the stair `source`, in their order: „Form“, „Lage der
 * Lauflinie“, „Laufbreite“, of a spiral stair „Drehsinn“ and „Drehwinkel“, the Storeys with
 * their offsets, „Steigung nach“ with its length, the computed
 * values („Steigungen“ as number and height, „Auftritt“, „Gesamthöhe“, „Lauflänge“; only for a
 * stair of the project, and only to read: the settings dialog overrides number and going),
 * „Konstruktionsart“, „Konturstift“, „Layer“ and „Umbau-Status“. A field whose condition does not
 * hold and one whose parameter or value `source` lacks are left out, e.g. the Base Storey of the
 * presets.
 */
export function stairFields(
  source: StairSource,
  units: ProjectUnits,
  change: StairFieldChanges,
): InfoboxField[] {
  const format = infoboxLengthFormat(units);
  const value = (key: string): ParameterValue | null => valueOf(source.values, key)?.value ?? null;
  const field = ({ key, signed }: { key: string; signed?: boolean }): InfoboxField[] => {
    const parameter = valueOf(source.parameters, key);
    const current = value(key);
    if (
      parameter === undefined ||
      current === null ||
      (parameter.condition !== null &&
        parameter.condition.values.includes(value(parameter.condition.key)) ===
          parameter.condition.negated)
    ) {
      return [];
    }
    const id = `stair-${key}`;
    const { label } = parameter;
    if (parameter.kind === "length" || parameter.kind === "angle") {
      return typeof current !== "number"
        ? []
        : [
            {
              kind: "length",
              id,
              label,
              value: current,
              format: parameter.kind === "length" ? format : angleFormat(units),
              signed,
              onCommit: (metres) => change.parameter(key, metres),
            },
          ];
    }
    return [
      {
        kind: "choice",
        id,
        label,
        value: String(current),
        options: parameter.options.map(({ value: option, label: name }) => ({
          value: option,
          label: name,
        })),
        onChoose: (next) => change.parameter(key, next),
      },
    ];
  };
  return [
    ...FIELDS.flatMap(field),
    ...computedFields(value, units),
    ...LAST_FIELDS.flatMap(field),
    ...appearanceFields(
      "stair-",
      source.parameters,
      source.values,
      source.attributes ?? null,
      change.parameter,
    ),
    ...[{ key: "layerRef" }, { key: "renovationStatus" }].flatMap(field),
  ];
}

/** An angle in a field of the infobox, typed like a length: in degrees. */
function angleFormat(units: ProjectUnits): LengthFormat {
  return { symbol: "°", text: (degrees) => angleText(degrees, units), parse: parseNumber };
}

/** The computed values of the stair with the values `value`, none for one without them. */
function computedFields(
  value: (key: string) => ParameterValue | null,
  units: ProjectUnits,
): InfoboxField[] {
  const [count, riser, going, height, run] = [
    "riserCount",
    "riserHeight",
    "going",
    "totalHeight",
    "runLength",
  ].map(value);
  if (
    typeof count !== "number" ||
    typeof riser !== "number" ||
    typeof going !== "number" ||
    typeof height !== "number" ||
    typeof run !== "number"
  ) {
    return [];
  }
  const shown = (key: string, label: string, text: string, override?: string): InfoboxField => {
    const overridden = override !== undefined && value(override) !== null;
    return {
      kind: "text",
      id: `stair-${key}`,
      label,
      value: overridden ? `${text} (überschrieben)` : text,
      note:
        override === undefined
          ? "Berechnet"
          : overridden
            ? "Überschrieben: im Einstellungsdialog das Feld leeren setzt den berechneten Wert zurück"
            : "Berechnet; im Einstellungsdialog überschreibbar",
    };
  };
  return [
    shown("riser-count", "Steigungen", risersText(count, riser, units), "riserCountOverride"),
    shown("going", "Auftritt", stepText(going, units), "goingOverride"),
    shown("total-height", "Gesamthöhe", stepText(height, units)),
    shown("run-length", "Lauflänge", stepText(run, units)),
  ];
}

/** `count` risers of the height `riser`, e.g. „16 × 17.5 cm“. */
export function risersText(count: number, riser: number, units: ProjectUnits): string {
  return `${count} × ${stepText(riser, units)}`;
}

/** Decimals of each unit down to the millimetre, which a riser and a going need. */
const MILLIMETRE_DECIMALS: Readonly<Record<ProjectUnits["length"], number>> = { m: 3, cm: 1, mm: 0 };

/** The length `metres` of a stair in the unit of `units`, to the millimetre at least. */
export function stepText(metres: number, units: ProjectUnits): string {
  const lengthDecimals = Math.max(units.lengthDecimals, MILLIMETRE_DECIMALS[units.length]);
  return `${lengthText(metres, { ...units, lengthDecimals })} ${lengthSymbol(units)}`;
}

/**
 * The fields of the infobox for the selected stair (#609): with exactly one component selected
 * and that one a stair of `stairs`, the fields of {@link stairFields} for it, loaded anew
 * whenever they may have changed; a change goes to the core as `changeObjectParameters` (the Undo Step
 * „Einstellungen ändern“), after `onChange`, and the answer to `handleChange`. Otherwise nothing,
 * and nothing while `hidden` (the tool „Treppe“ is on and shows the next one).
 */
export function useStairInfobox({
  selection,
  stairs,
  hidden,
  onChange,
  handleChange,
}: {
  selection: Selection;
  stairs: readonly SceneStair[] | null | undefined;
  hidden: boolean;
  onChange: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const load = useLoad();
  const units = useUnits();
  const [selectedId] = !hidden && selection.ids.size === 1 ? selection.ids : [];
  const stairId = stairs?.find((candidate) => candidate.entityId === selectedId)?.entityId ?? null;
  const [loaded, setLoaded] = useState<(StairSource & { readonly stairId: string }) | null>(null);
  useAnswerEffect(["components"], (failed) => {
    if (stairId === null) {
      return;
    }
    let current = true;
    void Promise.all([load(parameterListOf("stair")), backend.objectParameters([stairId])]).then(
      ([parameters, values]) => {
        if (current) {
          setLoaded(
            parameters.status === "ok" && values.status === "ok"
              ? { stairId, parameters: parameters.data, values: values.data }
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
  }, [backend, load, stairId]);
  const attributes = useCadAttributeLists(stairId !== null);
  const fields =
    stairId === null || loaded === null || loaded.stairId !== stairId
      ? []
      : stairFields({ ...loaded, attributes }, units, {
          parameter: async (key, value) => {
            onChange();
            handleChange(await backend.changeObjectParameters([stairId], [{ key, value }]));
          },
        });
  useInfobox(useProjectFields(fields));
}
