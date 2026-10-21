/**
 * Where the shell shows the buttons of the offered actions, for the end-to-end tests: the
 * only place they know it (like `tests/shellButtons.ts` for the unit tests). When an action
 * moves, e.g. the reference of „Messen“ into the infobox, only these helpers change.
 */

/** The tools of the floor plan. */
export type ToolName = "Auswahl" | "Wand" | "Messen";

/** The input aids of M3.2: snapping, grid and user origin. */
export type SnapName =
  | "Fang"
  | "Raster"
  | "Rasterfang"
  | "Sonderfang"
  | "Benutzerursprung setzen"
  | "Benutzerursprung zurücksetzen";

/**
 * The button of the tool `name` in the toolbar „Werkzeuge“ left of the middle: a symbol,
 * found by its accessible name.
 */
export function toolButton(browser: WebdriverIO.Browser, name: ToolName) {
  return browser.$(`[role="toolbar"][aria-label="Werkzeuge"] button[aria-label="${name}"]`);
}

/**
 * The button of the input aid `name` in the snap palette „Fang-Palette“ below the tools: a
 * symbol, found by its accessible name.
 */
export function snapButton(browser: WebdriverIO.Browser, name: SnapName) {
  return browser.$(`[role="toolbar"][aria-label="Fang-Palette"] button[aria-label="${name}"]`);
}

/**
 * The field „Bezug“ of the tool „Messen“ in the infobox, there while the tool is on: its
 * value, the name of the reference (e.g. „Bezugslinie“), and its button „Bezug
 * weiterschalten“.
 */
export function measureReference(browser: WebdriverIO.Browser) {
  const field =
    '[role="group"][aria-label="Infobox"] .infobox-field:has(> button[aria-label="Bezug weiterschalten"])';
  return { value: browser.$(`${field} > output`), next: browser.$(`${field} > button`) };
}
