import { useShortcuts, type KeyCombination, type Shortcuts } from "../shortcuts/useShortcuts";
import "./PetPalette.css";

/** An entry of the {@link PetPalette}: an Edit Action offered on the hotspot clicked. */
export interface PetPaletteEntry {
  /** Its name, e.g. „Verschieben“. */
  readonly name: string;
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
 * {@link PetPaletteEntry}), each with its name and its shortcut, the one on highlighted
 * (`aria-pressed`), one not possible greyed out with the reason in its title. A click on an
 * entry, or its shortcut while the palette is open, switches to it; the shortcuts of the
 * palette come before every other use of the same keys (see {@link useShortcuts}). The
 * palette catches no click beside its entries and takes no focus, so the pointer, the snap
 * and the next click of the action go on in the plan below it.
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
      className="pet-palette"
      role="toolbar"
      aria-label="Pet Palette"
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
    >
      {entries.map((entry) => (
        <button
          key={entry.name}
          type="button"
          className="pet-palette-entry"
          aria-label={entry.name}
          aria-pressed={entry.active}
          aria-disabled={entry.possible ? undefined : "true"}
          aria-keyshortcuts={entry.shortcut === null ? undefined : ariaShortcut(entry.shortcut)}
          title={entryTitle(entry)}
          // A click on an entry leaves the focus where it is, e.g. for typing a distance.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => entry.possible && entry.choose()}
        >
          {entry.name}
          {entry.shortcut !== null && (
            <kbd className="pet-palette-shortcut">{shortcutText(entry.shortcut)}</kbd>
          )}
        </button>
      ))}
    </div>
  );
}

/**
 * The title of `entry`: its name with its shortcut, e.g. „Drehen (Strg+E)“, or, if not
 * possible, with the reason, e.g. „Versetzen: Nur eine Wand auf einmal lässt sich versetzen.“.
 */
function entryTitle(entry: PetPaletteEntry): string {
  if (!entry.possible) {
    return `${entry.name}: ${entry.reason ?? "nicht möglich"}`;
  }
  return entry.shortcut === null ? entry.name : `${entry.name} (${shortcutText(entry.shortcut)})`;
}

/** `shortcut` as the UI writes it, e.g. „Strg+E“ for `"Ctrl+E"`. */
function shortcutText(shortcut: KeyCombination): string {
  return shortcut.replace(/^Ctrl\+/, "Strg+");
}

/** `shortcut` as `aria-keyshortcuts` writes it, e.g. „Control+E“ for `"Ctrl+E"`. */
function ariaShortcut(shortcut: KeyCombination): string {
  return shortcut.replace(/^Ctrl\+/, "Control+");
}
