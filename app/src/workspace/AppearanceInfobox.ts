import type {
  CadAttributeList,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
} from "../backend/BackendClient";
import type { InfoboxChoiceField } from "../layout/contract";
import { previewOptions } from "./AttributePreviews";
import { valueOf } from "./ParameterForm";

/** The entry for none of an optional field, as in the settings dialog. */
const NONE = { value: "", label: "–", preview: null };

/**
 * The fields „Konturstift“ and „Oberfläche“ (that of all sides) of the infobox of a wall or a
 * slab (#479), each a choice with preview from `attributes`, its IDs beginning with `prefix`.
 * With „Seiten einzeln“ „Oberfläche“ only says so, read only (the sides are set in the
 * settings dialog). A field whose parameter the list `parameters` lacks is left out.
 */
export function appearanceFields(
  prefix: string,
  parameters: readonly ParameterDefinition[],
  values: readonly ObjectParameter[],
  attributes: readonly CadAttributeList[] | null,
  onChange: (key: string, value: ParameterValue | null) => void | Promise<void>,
): InfoboxChoiceField[] {
  const value = (key: string) => valueOf(values, key)?.value ?? null;
  const choice = (id: string, key: string, label: string): InfoboxChoiceField[] => {
    const parameter = valueOf(parameters, key);
    if (parameter === undefined) {
      return [];
    }
    const options = previewOptions(parameter, attributes);
    const chosen = value(key);
    return [
      {
        kind: "choice",
        id: `${prefix}${id}`,
        label,
        value: chosen === null ? "" : String(chosen),
        options: parameter.optional ? [NONE, ...options] : options,
        onChoose: (next) =>
          onChange(key, next === "" ? null : parameter.kind === "pen" ? Number(next) : next),
      },
    ];
  };
  const surface = choice("surface", "surface", "Oberfläche");
  return [
    ...choice("cut-contour-pen", "cutContourPen", "Konturstift"),
    // Without previews the field is a plain list, which can be read only.
    ...(value("separateSides") === true
      ? surface.map((field) => ({
          ...field,
          value: "",
          options: [{ value: "", label: "Seiten einzeln" }],
          readOnly: true,
          note: "Seiten einzeln: im Einstellungsdialog ändern",
        }))
      : surface),
  ];
}
