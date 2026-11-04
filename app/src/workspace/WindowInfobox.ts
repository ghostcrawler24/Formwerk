import { useEffect, useMemo, useState } from "react";

import type {
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  SceneOpening,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useInfobox, type InfoboxField, type LengthFormat } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import type { Selection } from "./Selection";
import { infoboxLengthFormat } from "./WallInfobox";
import { useUnits } from "./Units";

/**
 * The fields of the infobox for a window with the parameter list `parameters` and the values
 * `values` (#332), in the order of the list: each length as a length (the sill height also 0
 * and less, which the check of the kernel only warns), each choice and each Layer as a choice,
 * of those whose condition holds. The description, fields of other kinds and computed values
 * (the frame size, #333) are left out; the dialog has them. `parameter` gives the parameter
 * `key` the value `value`.
 */
export function windowFields(
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  format: LengthFormat,
  parameter: (key: string, value: ParameterValue) => void | Promise<void>,
): InfoboxField[] {
  const value = (key: string): ParameterValue | null => valueOf(values, key)?.value ?? null;
  return parameters
    .filter(
      ({ condition, readOnly }) =>
        readOnly !== true &&
        (condition === null ||
          condition.values.includes(value(condition.key)) !== condition.negated),
    )
    .flatMap(({ key, label, kind, options }): InfoboxField[] => {
      const current = value(key);
      if (kind === "length" && typeof current === "number") {
        return [
          {
            kind: "length",
            id: `window-${key}`,
            label,
            value: current,
            format,
            signed: key === "sillHeight",
            onCommit: (metres) => parameter(key, metres),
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
          },
        ];
      }
      return [];
    });
}

/**
 * The fields of the infobox for the selected window (#332): with exactly one component
 * selected and that one a window of `openings`, the fields of {@link windowFields} for it, in
 * the units of the project, loaded anew with every new scene; a change goes to the core as
 * `changeObjectParameters` (the Undo Step „Einstellungen ändern“), after `onChange`, and the
 * answer to `handleChange`. Otherwise nothing.
 */
export function useWindowInfobox({
  selection,
  openings,
  onChange,
  handleChange,
}: {
  selection: Selection;
  openings: readonly SceneOpening[] | null | undefined;
  onChange: () => void;
  handleChange: ChangeHandler;
}): void {
  const backend = useBackend();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const selected = openings?.find(
    (candidate) => candidate.entityId === selectedId && candidate.kind === "window",
  );
  const windowId = selected === undefined ? null : selected.entityId;
  const [loaded, setLoaded] = useState<{
    windowId: string;
    parameters: ParameterDefinition[];
    values: ObjectParameter[];
  } | null>(null);
  useEffect(() => {
    if (windowId === null) {
      return;
    }
    let current = true;
    void Promise.all([backend.parameterList("window"), backend.objectParameters([windowId])]).then(
      ([parameters, values]) => {
        if (current) {
          setLoaded(
            parameters.status === "ok" && values.status === "ok"
              ? { windowId, parameters: parameters.data, values: values.data }
              : null,
          );
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend, windowId, openings]);
  const fields =
    windowId === null || loaded === null || loaded.windowId !== windowId
      ? []
      : windowFields(loaded.parameters, loaded.values, format, async (key, value) => {
          onChange();
          handleChange(await backend.changeObjectParameters([windowId], [{ key, value }]));
        });
  useInfobox(fields);
}
