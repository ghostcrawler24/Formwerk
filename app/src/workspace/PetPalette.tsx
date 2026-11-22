import type { ActionIcon } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { useShortcuts, type KeyCombination, type Shortcuts } from "../shortcuts/useShortcuts";
import "./PetPalette.css";

/** An entry of the {@link PetPalette}: an Edit Action offered on the hotspot clicked. */
export interface PetPaletteEntry {
  /** Its name, e.g. „Verschieben“. */
  readonly name: string;
  /** Its symbol, which is all the palette shows of it; name and shortcut stand in its tooltip. */
  readonly icon: ActionIcon;
  /** The key combination that starts it, e.g. `"Ctrl+E"`; `null` without one. */
  readonly shortcut: KeyCombination | null;
  /** Whether the action is possible on the hotspot with the selection. */
  readonly possible: boolean;
  /** Why it is not possible; `null` if it is. */
  readonly reason: string | null;
  /** Whether it is the action on, which the palette shows highlighted. */
  readonly active: boolean;
  /**
   * Switches to it, from the click that opened the palette as its reference point; does
   * nothing if it is on already or not possible.
   */
  readonly choose: () => void;
}

/**
 * The Pet Palette at `at` in px from the top left corner of the plan, beside the click that
 * opened it, like in ArchiCAD: a row of the actions on the hotspot clicked (see
 * {@link PetPaletteEntry}), each only a symbol with its name and its shortcut in the tooltip
 * (#271), the one on highlighted (`aria-pressed`), one not possible greyed out with the
 * reason in its title. A click on an entry, or its shortcut while the palette is open,
 * switches to it; the shortcuts of the palette come before every other use of the same keys
 * (see {@link useShortcuts}). The palette catches no click beside its entries and takes no
 * focus, so the pointer, the snap and the next click of the action go on in the plan below
 * it.
 */
export function PetPalette({
  entries,
  at,
}: {
  entries: readonly PetPaletteEntry[];
  at: { readonly left: number; readonly top: number } | null;
}) {
  const shortcuts: Partial<Record<KeyCombination, () => void>> = {};
  for (const entry of entries) {
    if (entry.shortcut !== null) {
      shortcuts[entry.shortcut] = () => entry.possible && entry.choose();
    }
  }
  useShortcuts(shortcuts as Shortcuts, { overriding: true });

  return (
    <div
      className="pet-palette popup"
      role="toolbar"
      aria-label="Pet Palette"
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
    >
      {entries.map((entry) => (
        <SymbolButton
          key={entry.name}
          icon={entry.icon}
          name={entry.name}
          shortcut={entry.shortcut}
          pressed={entry.active}
          impossible={entry.possible ? null : (entry.reason ?? "nicht möglich")}
          size={16}
          // A click on an entry leaves the focus where it is, e.g. for typing a distance.
          keepFocus
          className="pet-palette-entry"
          onClick={entry.choose}
        />
      ))}
    </div>
  );
}
