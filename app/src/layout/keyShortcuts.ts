/** The keys of a title like „Rückgängig (Strg+Z)“: one key after any of Strg, Shift, Alt. */
const KEYS_IN_TITLE =
  /\(((?:(?:Strg|Shift|Alt)\+)*(?:[A-Z0-9]|F\d{1,2}|Entf|Pos1|Esc|Enter|Backspace))\)$/;

/** How the UI writes a key, as `aria-keyshortcuts` (WAI-ARIA) writes it. */
const ARIA_KEYS: Readonly<Record<string, string>> = {
  Ctrl: "Control",
  Strg: "Control",
  Entf: "Delete",
  Pos1: "Home",
  Esc: "Escape",
};

/** `shortcut` with every key of it rewritten by `keys`. */
function rewrite(shortcut: string, keys: Readonly<Record<string, string>>): string {
  return shortcut
    .split("+")
    .map((key) => keys[key] ?? key)
    .join("+");
}

/**
 * The shortcut as the UI writes it in text, e.g. „Strg+E“ for `"Ctrl+E"` (or already `"Strg+E"`).
 * The one place that turns a shortcut into the text of a tooltip.
 */
export function shortcutText(shortcut: string): string {
  return shortcut.replace(/Ctrl/g, "Strg");
}

/**
 * The shortcut as `aria-keyshortcuts` writes it (#215), e.g. `Control+Z` for `"Strg+Z"` or
 * `"Ctrl+Z"`, `Delete` for `"Entf"`; `undefined` without a shortcut. The one place that turns a
 * shortcut into the ARIA format.
 */
export function ariaKeyShortcuts(shortcut: string | null | undefined): string | undefined {
  return shortcut === null || shortcut === undefined ? undefined : rewrite(shortcut, ARIA_KEYS);
}

/**
 * The shortcut at the end of a title like „Rückgängig (Strg+Z)“, here `"Strg+Z"`; `undefined`
 * for a title without one.
 */
export function shortcutInTitle(title: string | undefined): string | undefined {
  return title?.match(KEYS_IN_TITLE)?.[1];
}

/** `aria-keyshortcuts` for the shortcut at the end of `title` (see {@link shortcutInTitle}). */
export function ariaKeyShortcutsInTitle(title: string | undefined): string | undefined {
  return ariaKeyShortcuts(shortcutInTitle(title));
}
