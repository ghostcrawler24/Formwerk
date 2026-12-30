/**
 * Where the shell shows the buttons of the offered actions, for the end-to-end tests: the
 * only place they know it (like `tests/shellButtons.ts` for the unit tests). When an action
 * moves, e.g. the reference of „Messen“ into the infobox, only these helpers change.
 */

/**
 * The tools of the floor plan, by the names of their actions in the Tool Registry (`TOOLS` in
 * `src/workspace/ToolRegistry.ts`), in its order. The end-to-end tests cannot import the app;
 * `tests/tool-registry.test.tsx` checks that this list is the same.
 */
export type ToolName =
  | "Auswahl"
  | "Wand"
  | "Decke"
  | "Fenster"
  | "Tür"
  | "Treppe"
  | "Messen"
  | "Markierungsbereich";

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
 * The entry `name` of the palette „Segment“ of a Polywand: a symbol, found by its accessible
 * name (the name of the Segmentart, e.g. „Bogen: tangential“).
 */
export function segmentButton(browser: WebdriverIO.Browser, name: string) {
  return browser.$(`[role="toolbar"][aria-label="Segment"] button[aria-label="${name}"]`);
}

/**
 * The button of the Konstruktionsmethode `name` (e.g. „Rechteck“) in the group „Methode“ of
 * the infobox: a symbol, found by its accessible name; `aria-pressed` is "true" on the
 * chosen one (#273).
 */
export function methodButton(browser: WebdriverIO.Browser, name: string) {
  return browser.$(`[role="group"][aria-label="Infobox"] [role="group"][aria-label="Methode"] button[aria-label="${name}"]`);
}

/** The group „Methode“ of the infobox, there while the wall tool is on. */
export function methodGroup(browser: WebdriverIO.Browser) {
  return browser.$('[role="group"][aria-label="Infobox"] [role="group"][aria-label="Methode"]');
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

/**
 * The command `name` as a symbol in the topbar (#207), found by its accessible name: e.g.
 * „Rückgängig“, „Model Commit“ or „Löschen“. The switches of the panels stand in the title
 * bar ({@link panelSwitch}), which is part of the topbar, so they are found here as well.
 */
export function commandButton(browser: WebdriverIO.Browser, name: string) {
  return browser.$(`header.shell-topbar button[aria-label="${name}"]`);
}

/**
 * The switch of the panel `name` (e.g. „Ebenen“, „Prüfung“, „KI“, „Bauteile“) or of a side
 * („Linkes Panel“, „Rechtes Panel“) in the title bar (#235): `aria-pressed` tells whether it
 * is shown.
 */
export function panelSwitch(browser: WebdriverIO.Browser, name: string) {
  return browser.$(`header.shell-topbar .shell-panel-toggles button[aria-label="${name}"]`);
}

/**
 * Chooses the tab `name` of the right side (#235): „KI“ with the chat and the Bauteil-Liste
 * (shown first) or „Panels“ with the other panels (Prüfung, Suchen & Auswählen, …).
 */
export async function chooseRightTab(
  browser: WebdriverIO.Browser,
  name: "KI" | "Panels",
): Promise<void> {
  const tab = browser.$("aside.shell-right").$(`button.shell-side-tab=${name}`);
  if ((await tab.getAttribute("aria-selected")) !== "true") {
    await tab.click();
  }
}

/**
 * Chooses the tab `name` of the left side (#357): „Git“ with the panel Git (shown first),
 * „Issues“ with the issues of the repository on GitHub (#411), „Merge“ with the list of a
 * merge while it runs (#377) or „Panels“ with the other panels (Ebenen).
 */
export async function chooseLeftTab(
  browser: WebdriverIO.Browser,
  name: "Git" | "Issues" | "Merge" | "Panels",
): Promise<void> {
  const tab = browser.$("aside.shell-left").$(`button.shell-side-tab=${name}`);
  if ((await tab.getAttribute("aria-selected")) !== "true") {
    await tab.click();
  }
}

/** The menus in the title bar at the top of the window (#206). */
export type MenuName = "Projekt" | "Bearbeiten" | "Attribute" | "Einstellungen";

/** The title bar at the top of the window, with the menus and the window buttons (#206). */
export function titleBar(browser: WebdriverIO.Browser) {
  return browser.$('[role="group"][aria-label="Titelleiste"]');
}

/** The button of the menu `name` in the title bar. */
export function menuButton(browser: WebdriverIO.Browser, name: MenuName) {
  return titleBar(browser).$(`button[aria-haspopup="menu"]=${name}`);
}

/** Opens the menu `menu` in the title bar and chooses its entry `entry`. */
export async function chooseFromMenu(
  browser: WebdriverIO.Browser,
  menu: MenuName,
  entry: string,
): Promise<void> {
  await menuButton(browser, menu).click();
  await browser.$(`[role="menu"][aria-label="${menu}"]`).$(`button=${entry}`).click();
}
