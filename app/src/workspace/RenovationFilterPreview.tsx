import type { ParameterDefinition } from "../backend/BackendClient";
import { PreviewPicture, type StatusLinePreview } from "../preview";
import { previewOptions, useCadAttributeLists } from "./AttributePreviews";
import type { ParameterForm } from "./ParameterForm";
import "./RenovationFilterPreview.css";

/** The Renovation Statuses with their labels, in the order of the fields. */
const STATUSES = [
  ["existing", "Bestand"],
  ["demolish", "Abbruch"],
  ["new", "Neu"],
] as const;

/**
 * The previews of the editor „Umbau-Filter“ (#587): per Renovation Status a piece of the line
 * as the fields `form` draw it, the pen as in the first Stiftset; a colour goes before that of
 * the pen. Empty for a status that is not shown.
 */
export function RenovationFilterPreview({
  parameters,
  form,
}: {
  parameters: readonly ParameterDefinition[];
  form: ParameterForm;
}) {
  const attributes = useCadAttributeLists(true);

  // What the choice of the field `key` previews for the chosen value.
  const chosen = (key: string) => {
    const parameter = parameters.find((candidate) => candidate.key === key);
    return parameter === undefined
      ? null
      : (previewOptions(parameter, attributes).find(({ value }) => value === form[key])?.preview ??
          null);
  };

  const lineOf = (status: string): StatusLinePreview | null => {
    if (form[`${status}.visible`] === "false") {
      return null;
    }
    const pen = chosen(`${status}.pen`);
    const lineType = chosen(`${status}.lineTypeRef`);
    const color = form[`${status}.color`] ?? "";
    return {
      kind: "statusLine",
      color: color !== "" ? color : pen?.kind === "pen" ? pen.color : null,
      width: pen?.kind === "pen" ? pen.width : null,
      dashes: lineType?.kind === "lineType" ? lineType.dashes : [],
      scale: lineType?.kind === "lineType" ? lineType.scale : "paper",
    };
  };

  return (
    <fieldset className="renovation-filter-preview">
      <legend>Vorschau</legend>
      {STATUSES.map(([status, label]) => (
        <div key={status} role="group" aria-label={`Vorschau ${label}`}>
          <span>{label}</span>
          <PreviewPicture preview={lineOf(status)} />
        </div>
      ))}
    </fieldset>
  );
}
