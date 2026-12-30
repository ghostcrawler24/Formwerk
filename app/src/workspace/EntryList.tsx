import { useId, type KeyboardEvent, type ReactNode } from "react";

import "./AttributeList.css";

/**
 * The list of the entries of an editor, named `label`, to choose one: with a click, or with the
 * arrow keys, Pos1 and Ende while the list has the focus. `selected` is the key of the one chosen,
 * another goes to `onSelect`; `children` draws an entry.
 */
export function EntryList<Entry extends { readonly key: string | number }>({
  label,
  entries,
  selected,
  onSelect,
  children,
}: {
  label: string;
  entries: readonly Entry[];
  selected: Entry["key"] | null;
  onSelect: (key: Entry["key"]) => void;
  children: (entry: Entry) => ReactNode;
}) {
  const listId = useId();
  const optionId = (index: number) => `${listId}-${index}`;
  const chosen = entries.findIndex(({ key }) => key === selected);

  const onKeyDown = (event: KeyboardEvent) => {
    const last = entries.length - 1;
    const moves: Readonly<Record<string, number>> = {
      ArrowDown: Math.min(chosen + 1, last),
      ArrowUp: Math.max(chosen - 1, 0),
      Home: 0,
      End: last,
    };
    if (!(event.key in moves) || last < 0) {
      return;
    }
    // Pos1 is a shortcut of the plan too.
    event.preventDefault();
    event.stopPropagation();
    const next = moves[event.key];
    onSelect(entries[next].key);
    document.getElementById(optionId(next))?.scrollIntoView?.({ block: "nearest" });
  };

  return (
    <ul
      className="attribute-list"
      role="listbox"
      aria-label={label}
      tabIndex={0}
      aria-activedescendant={chosen < 0 ? undefined : optionId(chosen)}
      onKeyDown={onKeyDown}
    >
      {entries.map((entry, index) => (
        <li
          key={entry.key}
          id={optionId(index)}
          role="option"
          aria-selected={index === chosen}
          className="attribute-item"
          onClick={() => onSelect(entry.key)}
        >
          {children(entry)}
        </li>
      ))}
    </ul>
  );
}
