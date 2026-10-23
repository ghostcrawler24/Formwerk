/** The keys of a title like „Rückgängig (Strg+Z)“: one key after any of Strg, Shift, Alt. */
const KEYS_IN_TITLE =
  /\(((?:(?:Strg|Shift|Alt)\+)*(?:[A-Z0-9]|F\d{1,2}|Entf|Pos1|Esc|Enter|Backspace))\)$/;

/** How the UI writes a key, as `aria-keyshortcuts` (WAI-ARIA) writes it. */
const ARIA_KEYS: Readonly<Record<string, string>> = {
  Strg: "Control",
  Entf: "Delete",
  Pos1: "Home",
  Esc: "Escape",
};

/**
 * The shortcut of an action as `aria-keyshortcuts` writes it (#215), e.g. `Control+Z` for the
 * title „Rückgängig (Strg+Z)“, `Delete` for „Löschen (Entf)“; `undefined` for a title without a
 * key. The one place that turns the key of a tooltip into the ARIA format.
 */
export function ariaKeyShortcuts(title: string | undefined): string | undefined {
  const keys = title?.match(KEYS_IN_TITLE)?.[1];
  return keys?.split("+").map((key) => ARIA_KEYS[key] ?? key).join("+");
}
