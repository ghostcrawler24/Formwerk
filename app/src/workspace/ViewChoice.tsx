import { useLockReason } from "../backend/BackendContext";

/** The name of the choice while a Saved View has own values instead of an entry (#594). */
export const OWN_SETTINGS = "Eigene Einstellungen";

/** Its value, which no ID of an entry is. */
export const OWN = "own";

/**
 * A choice at a view, e.g. „Umbau-Filter“ (#326) or „Modellansichtsoptionen“ (#588): the `entries`
 * of the project by name, `chosen` the one that applies; another goes to `onChoose`. `label` names
 * it, `title` says as a tooltip what it does. While the view has `own` values instead (#594), it
 * shows „Eigene Einstellungen“, and an entry chosen takes their place. Greyed out while a long
 * action runs, with the reason.
 */
export function ViewChoice<Id extends string>({
  label,
  title,
  entries,
  chosen,
  own = false,
  onChoose,
}: {
  label: string;
  title: string;
  entries: readonly { readonly id: Id; readonly name: string }[];
  chosen: Id;
  own?: boolean;
  onChoose: (id: Id) => void;
}) {
  const locked = useLockReason();
  return (
    <select
      className="field-input"
      aria-label={label}
      title={locked ?? title}
      disabled={locked !== null}
      value={own ? OWN : chosen}
      onChange={(event) => onChoose(event.target.value as Id)}
    >
      {own ? <option value={OWN}>{OWN_SETTINGS}</option> : null}
      {entries.map((entry) => (
        <option key={entry.id} value={entry.id}>
          {entry.name}
        </option>
      ))}
    </select>
  );
}
