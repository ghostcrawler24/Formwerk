/**
 * A choice at a view, e.g. „Umbau-Filter“ (#326) or „Modellansichtsoptionen“ (#588): the `entries`
 * of the project by name, `chosen` the one that applies; another goes to `onChoose`. `label` names
 * it, `title` says as a tooltip what it does.
 */
export function ViewChoice<Id extends string>({
  label,
  title,
  entries,
  chosen,
  onChoose,
}: {
  label: string;
  title: string;
  entries: readonly { readonly id: Id; readonly name: string }[];
  chosen: Id;
  onChoose: (id: Id) => void;
}) {
  return (
    <select
      className="field-input"
      aria-label={label}
      title={title}
      value={chosen}
      onChange={(event) => onChoose(event.target.value as Id)}
    >
      {entries.map((entry) => (
        <option key={entry.id} value={entry.id}>
          {entry.name}
        </option>
      ))}
    </select>
  );
}
