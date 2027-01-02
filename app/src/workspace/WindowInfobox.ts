import { useMemo, useState } from "react";

import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  SceneOpening,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { parameterListOf } from "../project/questions";
import {
  useInfobox,
  type InfoboxField,
  type InfoboxOverride,
  type LengthFormat,
} from "../layout/contract";
import { useProjectFields } from "./ReadOnlyField";
import { hasPreviews, previewOptions, useCadAttributeLists } from "./AttributePreviews";
import type { ChangeHandler } from "./Changes";
import { valueOf, withinBounds } from "./ParameterForm";
import type { Selection } from "./Selection";
import { infoboxLengthFormat } from "./WallInfobox";
import { useUnits } from "./Units";

/**
 * The fields of the infobox for a window with the parameter list `parameters` and the values
 * `values` (#332), in the order of the list: each length as a length (within the bounds
 * of its definition, so the sill height also 0 and less, which the check of the kernel only warns), each choice and each Layer as a choice,
 * of those whose condition holds. The description, fields of other kinds and computed lengths
 * (the frame size, #333) are left out; the dialog has them. A computed choice, the direction
 * of rotation after DIN of a door (#335), shows greyed out. The type (#344) is a choice with
 * preview from `attributes` (none until loaded), with „Kein Typ“ first. `parameter` gives the
 * parameter `key` the value `value`. A door has its fields the same way. A value that
 * overrides the type (#345) is marked, with „In Typ übernehmen“ and „Auf Typ zurücksetzen“ from
 * `typeValues` beside it.
 */
export function windowFields(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  format: LengthFormat,
  parameter: (key: string, value: ParameterValue | null) => void | Promise<void>,
  attributes: readonly CadAttributeList[] | null = null,
  typeValues: InfoboxTypeValues | null = null,
): InfoboxField[] {
  const value = (key: string): ParameterValue | null => valueOf(values, key)?.value ?? null;
  const overridden = (key: string): { override?: InfoboxOverride } =>
    typeValues === null || valueOf(values, key)?.origin !== "override"
      ? {}
      : {
          override: {
            onTakeIntoType: () => typeValues.take(key),
            onResetToType: () => typeValues.reset(key),
          },
        };
  return parameters
    .filter(
      ({ condition, readOnly, kind }) =>
        (readOnly !== true || kind === "choice") &&
        (condition === null ||
          condition.values.includes(value(condition.key)) !== condition.negated),
    )
    .flatMap((definition): InfoboxField[] => {
      const { key, label, kind, options, readOnly } = definition;
      const current = value(key);
      if (kind === "length" && typeof current === "number") {
        return [
          {
            kind: "length",
            id: `window-${key}`,
            label,
            value: current,
            format,
            allows: (metres) => withinBounds(definition, metres),
            onCommit: (metres) => parameter(key, metres),
            ...overridden(key),
          },
        ];
      }
      const corner = CORNER_SWITCHES[key];
      if (kind === "switch" && corner !== undefined && typeof current === "boolean") {
        return [
          {
            kind: "choice",
            id: `window-${key}`,
            label,
            value: current ? corner.on.value : corner.off.value,
            options: [corner.on, corner.off],
            onChoose: (next) => parameter(key, next === corner.on.value),
            ...overridden(key),
          },
        ];
      }
      if (kind === "cadAttribute" && hasPreviews(definition)) {
        const empty = key === "typeRef" ? "Kein Typ" : "–";
        const none = definition.optional ? [{ value: "", label: empty, preview: null }] : [];
        return [
          {
            kind: "choice",
            id: `window-${key}`,
            label,
            value: typeof current === "string" ? current : "",
            options: [...none, ...previewOptions(definition, attributes)],
            onChoose: (next) => parameter(key, next === "" ? null : next),
            ...overridden(key),
          },
        ];
      }
      if (kind === "choice" || kind === "cadAttribute") {
        return [
          {
            kind: "choice",
            id: `window-${key}`,
            label,
            value: typeof current === "string" ? current : "",
            options: options.map(({ value: optionValue, label: optionLabel }) => ({
              value: optionValue,
              label: optionLabel,
            })),
            onChoose: (next) => parameter(key, next),
            ...(readOnly === true ? { readOnly } : {}),
            ...overridden(key),
          },
        ];
      }
      return [];
    });
}

/**
 * The switches of a corner window (#441) the infobox shows as a choice of two, like the tool:
 * the corner post or all of glass, and whether the second leg has a division.
 */
const CORNER_SWITCHES: Partial<
  Record<
    string,
    {
      readonly on: { readonly value: string; readonly label: string };
      readonly off: { readonly value: string; readonly label: string };
    }
  >
> = {
  "corner.post": {
    on: { value: "post", label: "Eckpfosten" },
    off: { value: "glass", label: "Ganzglasecke" },
  },
  "corner.division": {
    on: { value: "divided", label: "Geteilt" },
    off: { value: "none", label: "Keine" },
  },
};

/** „In Typ übernehmen“ and „Auf Typ zurücksetzen“ of a value `key` of the window (#345). */
export interface InfoboxTypeValues {
  readonly take: (key: string) => void | Promise<void>;
  readonly reset: (key: string) => void | Promise<void>;
}

/**
 * The fields of the infobox for the selected window (#332) or door (#335): with exactly one
 * component selected and that one an opening of `openings`, the fields of {@link windowFields}
 * for it by the parameter list of its kind, in the units of the project, loaded anew whenever they
 * may have changed; a change goes to the core as `changeObjectParameters` (the Undo Step
 * „Einstellungen ändern“), after `onChange`, and the answer to `handleChange`; „In Typ übernehmen“ and „Auf Typ zurücksetzen“ at a value the
 * opening overrides (#345) likewise. Otherwise nothing, and nothing while `hidden` (the tool
 * „Fenster“ or „Tür“ is on and shows the next one, see `useOpeningTool`).
 */
export function useWindowInfobox({
  selection,
  openings,
  hidden,
  onChange,
  handleChange,
}: {
  selection: Selection;
  openings: readonly SceneOpening[] | null | undefined;
  hidden: boolean;
  onChange: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const load = useLoad();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = !hidden && selection.ids.size === 1 ? selection.ids : [];
  const selected = openings?.find((candidate) => candidate.entityId === selectedId);
  const windowId = selected === undefined ? null : selected.entityId;
  const kind = selected?.kind ?? "window";
  const [loaded, setLoaded] = useState<{
    windowId: string;
    parameters: ParameterDefinition[];
    values: ObjectParameter[];
  } | null>(null);
  const loadWindow = async (id: string) => {
    const [parameters, values] = await Promise.all([
      load(parameterListOf(kind)),
      backend.objectParameters([id]),
    ]);
    if (parameters.status === "error" || values.status === "error") {
      failed();
    }
    return parameters.status === "ok" && values.status === "ok"
      ? { windowId: id, parameters: parameters.data, values: values.data }
      : null;
  };
  const failed = useAnswerEffect(["components"], () => {
    if (windowId === null) {
      return;
    }
    let current = true;
    void loadWindow(windowId).then((next) => {
      if (current) {
        setLoaded(next);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, load, windowId, kind]);
  // The types to choose with their previews (#344), anew whenever they may have changed.
  const attributes = useCadAttributeLists(windowId !== null);
  const fields =
    windowId === null || loaded === null || loaded.windowId !== windowId
      ? []
      : windowFields(
          loaded.parameters,
          loaded.values,
          format,
          async (key, value) => {
            onChange();
            handleChange(await backend.changeObjectParameters([windowId], [{ key, value }]));
            // A field keeps what was typed until this settles: then the new values are there (#652).
            const next = await loadWindow(windowId);
            setLoaded((shown) => (shown?.windowId === windowId ? next : shown));
          },
          attributes,
          {
            take: async (key) => {
              onChange();
              handleChange(await backend.takeIntoType({ entityId: windowId, key }));
            },
            reset: async (key) => {
              onChange();
              handleChange(await backend.resetToType({ entityId: windowId, key }));
            },
          },
        );
  useInfobox(useProjectFields(fields));
}
