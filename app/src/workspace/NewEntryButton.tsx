import { useRef, useState } from "react";

import type { CadAttributeList, ObjectParameter } from "../backend/BackendClient";
import { ContextMenu } from "./ContextMenu";

/**
 * „Neu“ of the attribute editor, greyed out until `list` is loaded. Without supplied
 * entries it hands `onNew` the values a new entry of the kind starts with; with them (the
 * Pen Sets „Standard“, „Graustufen“ and „Entwurf“, #184) it opens the menu „Neu aus
 * mitgeliefertem Set“ below itself, and the chosen entry gives the values. Without
 * `offersSupplied` it ignores them (the Surfaces, whose supplied entries are the
 * Oberflächen-Katalog, #189).
 */
export function NewEntryButton({
  list,
  onNew,
  offersSupplied = true,
}: {
  list: CadAttributeList | null;
  onNew: (values: readonly ObjectParameter[]) => void;
  offersSupplied?: boolean;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const supplied = offersSupplied ? (list?.supplied ?? []) : [];
  const offers = supplied.length > 0;

  return (
    <>
      <button
        ref={button}
        type="button"
        className="btn"
        disabled={list === null}
        aria-haspopup={offers ? "menu" : undefined}
        aria-expanded={offers ? menuAt !== null : undefined}
        onClick={() => {
          if (list === null) {
            return;
          }
          if (!offers) {
            onNew(list.newValues);
            return;
          }
          const box = button.current?.getBoundingClientRect();
          setMenuAt({ x: box?.left ?? 0, y: box?.bottom ?? 0 });
        }}
      >
        Neu
      </button>
      {menuAt === null ? null : (
        <ContextMenu
          x={menuAt.x}
          y={menuAt.y}
          label="Neu aus mitgeliefertem Set"
          items={supplied.map((entry, index) => ({
            id: `supplied-${index}`,
            label: entry.name,
            run: () => onNew(entry.values),
          }))}
          onClose={() => setMenuAt(null)}
        />
      )}
    </>
  );
}
