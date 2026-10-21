/**
 * End-to-end test of the „Fertig, wenn“ demo of M4L (Minimal-Shell) in the running desktop
 * app (ADR 0001, Seam D): new project → hide and show the side panels with the toggles at
 * the top right → draw a wall with „Wand“ from the toolbar → change its height in the
 * infobox → delete it through the right-click menu › „Löschen“ → take back two steps at
 * once through the list of „Rückgängig“ → change the thickness of the wall in the settings
 * dialog of M3, opened through the right-click menu › „Eigenschaften“ → insert a Storey in
 * the popup „Geschosse“, OK: the tab of its floor plan is there → close the tab of the
 * floor plan of the Erdgeschoss and open it again through the Storey switcher. Outside the
 * app it reads the height of the wall in its file, after the change and after taking it
 * back, and its thickness after the settings dialog. Each step fails the test if it does
 * not work.
 *
 * Deviations from the demo in the spec (#81):
 * - The open project has no component in the left panel, so its toggle is greyed out; the
 *   test checks that and hides and shows the right panel („Prüfung“).
 * - The Storey switcher lives in the floor plan. With the one Storey of a new project,
 *   closing its tab leaves no floor plan and so no switcher; the test closes and reopens
 *   the tab of the Erdgeschoss after inserting the second Storey, from the floor plan of
 *   that one.
 * - The infobox changes the height through the parameters of the wall, so its Undo Step is
 *   „Einstellungen ändern“ (as in the dialog of M3), not „Höhe ändern“.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demos of M1 and M2, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { toolButton, type ToolName } from "./shellButtons";
import { step } from "./step";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt";

/** The one wall of the demo. */
const WALL = "wall-001";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demo of M1). The wall goes from 100 px left to 100 px right of the middle.
 */
const WALL_START = { x: -100, y: 0 };
const WALL_END = { x: 100, y: 0 };

/** The height the wall tool gives a new wall, and the one the infobox gives it. */
const DRAWN_HEIGHT = 2.8;
const NEW_HEIGHT = 3.2;

/** The thickness the settings dialog gives the wall, after the 0.24 m it is drawn with. */
const NEW_THICKNESS = 0.3;

/** The Undo Step of a change in the infobox: it changes the parameters of the wall. */
const CHANGE_SETTINGS = "Einstellungen ändern";

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m4l-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
  });
});

afterAll(async () => {
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M4L: panels hidden and shown, a wall drawn from the toolbar, its height changed in the infobox, deleted through the right-click menu, two steps taken back through the list, its thickness changed in the settings dialog from the right-click menu, a Storey inserted, a closed floor plan opened again through the Storey switcher", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Grundriss Erdgeschoss", "3D"]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the left panel is empty, so its toggle is greyed out; the toggle of the right panel hides and shows „Prüfung“", async () => {
    const left = panelToggle("Linkes Panel");
    expect(await left.isEnabled()).toBe(false);
    expect(await browser().$("aside.shell-left").isDisplayed()).toBe(false);

    const right = panelToggle("Rechtes Panel");
    const panel = browser().$("aside.shell-right");
    expect(await right.getAttribute("aria-pressed")).toBe("true");
    expect(await panel.$("h2=Prüfung").isDisplayed()).toBe(true);
    await right.click();
    await panel.waitForDisplayed({ reverse: true });
    expect(await right.getAttribute("aria-pressed")).toBe("false");
    await right.click();
    await panel.waitForDisplayed();
    expect(await right.getAttribute("aria-pressed")).toBe("true");
    expect(await panel.$("h2=Prüfung").isDisplayed()).toBe(true);
    // The floor plan stays where it was.
    await floorPlan("Erdgeschoss").waitForDisplayed();
  });

  await step("„Wand“ from the toolbar draws a wall in the floor plan of the Erdgeschoss", async () => {
    const plan = await floorPlan("Erdgeschoss");
    await chooseTool("Wand");
    await plan.click(WALL_START);
    await plan.click(WALL_END);
    await chooseTool("Auswahl");
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await selectInMiddle(plan, WALL);
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
  });

  await step("the infobox shows the height of the selected wall and changes it; its file has the new height", async () => {
    const field = infoboxField("Höhe");
    await expect.poll(() => field.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe("2.80");
    await typeOver(field, "3.20");
    await browser().keys(Key.Enter);
    await expectHistory({ undo: CHANGE_SETTINGS, redo: null });
    await expect.poll(() => field.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe("3.20");
    expect(wallHeight()).toBeCloseTo(NEW_HEIGHT, 9);
  });

  await step("a right click on the wall and „Löschen“ in the menu at the pointer delete it", async () => {
    const plan = await floorPlan("Erdgeschoss");
    await plan.click({ button: "right" });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Löschen").click();
    await menu.waitForExist({ reverse: true });
    await expectHistory({ undo: "Löschen", redo: null });
    expect(existsSync(wallFolder())).toBe(false);
  });

  await step("the list of „Rückgängig“ names the steps, the newest first; its second entry takes back „Löschen“ and „Einstellungen ändern“ at once", async () => {
    await browser().$('button[aria-label="Rückgängig-Verlauf"]').click();
    const list = browser().$('[role="menu"][aria-label="Rückgängig-Verlauf"]');
    await list.waitForDisplayed();
    const entries = list.$$('[role="menuitem"]');
    expect(await entries.map((entry) => entry.getText())).toEqual([
      "Löschen",
      CHANGE_SETTINGS,
      "Wand anlegen",
    ]);
    await entries[1].click();
    await list.waitForExist({ reverse: true });
    // The steps taken back are next for „Wiederholen“, the oldest first.
    await expectHistory({ undo: "Wand anlegen", redo: CHANGE_SETTINGS });
    expect(existsSync(wallFile())).toBe(true);
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
    await selectInMiddle(await floorPlan("Erdgeschoss"), WALL);
  });

  await step("a right click on the wall and „Eigenschaften“ open the settings dialog of M3 with its values; a new thickness, OK, and its file has it", async () => {
    const plan = await floorPlan("Erdgeschoss");
    await plan.click({ button: "right" });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Eigenschaften").click();
    await menu.waitForExist({ reverse: true });
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    expect(await dialog.$("h3").getText()).toBe("Einstellungen");
    const height = dialog.$('input[aria-label^="Höhe"]');
    await height.waitForDisplayed();
    expect(await height.getValue()).toBe("2.80");
    const thickness = dialog.$('input[aria-label^="Dicke"]');
    expect(await thickness.getValue()).toBe("0.24");
    await typeOver(thickness, "0.30");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: CHANGE_SETTINGS, redo: null });
    expect(wallThickness()).toBeCloseTo(NEW_THICKNESS, 9);
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
  });

  await step("the popup „Geschosse“ inserts „Obergeschoss“ above the Erdgeschoss; OK, and the tab of its floor plan is there", async () => {
    await openStoreys();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The one Storey is marked at first.
    await dialog.$("button=Darüber einfügen").click();
    await typeOver(dialog.$('tbody tr:nth-child(1) input[aria-label="Name"]'), "Obergeschoss");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expect
      .poll(tabTitles, { timeout: WAIT_TIMEOUT_MS })
      .toEqual(["Grundriss Erdgeschoss", "Grundriss Obergeschoss", "3D"]);
    await expectHistory({ undo: "Geschosse ändern", redo: null });
  });

  await step("the × of the tab „Grundriss Erdgeschoss“ closes it; the Storey switcher in the floor plan of the Obergeschoss opens it again", async () => {
    await browser().$('button[aria-label="Grundriss Erdgeschoss schließen"]').click();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Grundriss Obergeschoss", "3D"]);
    await floorPlan("Obergeschoss").waitForDisplayed();
    const switcher = browser().$('nav[aria-label="Geschoss wechseln"]');
    expect(await switcher.$$("button").map((button) => button.getText())).toEqual([
      "Obergeschoss",
      "Erdgeschoss",
    ]);
    expect(await switcher.$("button=Obergeschoss").getAttribute("aria-current")).toBe("true");
    await switcher.$("button=Erdgeschoss").click();
    await expect
      .poll(tabTitles, { timeout: WAIT_TIMEOUT_MS })
      .toEqual(["Grundriss Erdgeschoss", "Grundriss Obergeschoss", "3D"]);
    const tab = browser().$("button.shell-tab=Grundriss Erdgeschoss");
    expect(await tab.getAttribute("aria-selected")).toBe("true");
    const plan = await floorPlan("Erdgeschoss");
    await plan.waitForDisplayed();
    // The wall taken back is in it.
    await selectInMiddle(plan, WALL);
  });

  await step("the files: the wall with the height it was drawn with and the thickness of the settings dialog, two Storeys", () => {
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
    expect(wallThickness()).toBeCloseTo(NEW_THICKNESS, 9);
    const storeys = readRecord<{ storeys: { name: string; elevation: number }[] }>("storeys.json");
    expect(storeys.storeys.map((storey) => [storey.name, storey.elevation])).toEqual([
      ["Erdgeschoss", 0],
      ["Obergeschoss", 3],
    ]);
    return Promise.resolve();
  });

  passed = true;
});

/** The window of the running app. */
function browser(): WebdriverIO.Browser {
  if (app === undefined) {
    throw new Error("the app is not running");
  }
  return app.browser;
}

/** The titles of the tabs in the middle, from left to right. */
async function tabTitles(): Promise<string[]> {
  return browser().$$("[role=tab]").map((tab) => tab.getText());
}

/** The floor plan of the Storey `storey`: the viewport, named by the title of its tab. */
function floorPlan(storey: string): ChainablePromiseElement {
  return browser().$(`[role="img"][aria-label="Grundriss ${storey}"]`);
}

/** The toggle `label` („Linkes Panel“ or „Rechtes Panel“) at the top right. */
function panelToggle(label: string): ChainablePromiseElement {
  return browser().$(`.shell-panel-toggles button[aria-label="${label}"]`);
}

/** The length field `label` of the infobox in the topbar. */
function infoboxField(label: string): ChainablePromiseElement {
  return browser().$(`[role="group"][aria-label="Infobox"] input[aria-label="${label}"]`);
}

/** Chooses the tool `label` in the toolbar at the left edge of the middle. */
async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/** Opens the popup „Geschosse“ from the menu „Projekt“ of the topbar. */
async function openStoreys(): Promise<void> {
  await browser().$("button=Projekt").click();
  await browser().$('[role="menuitem"]=Geschosse').click();
}

/**
 * Clicks into the middle of `plan` with „Auswahl“ until the hint text shows `entityId`,
 * the component selected: the new scene comes from the backend a moment after a change.
 */
async function selectInMiddle(plan: WebdriverIO.Element, entityId: string): Promise<void> {
  const hint = browser().$(".statusbar-hint");
  await browser().waitUntil(
    async () => {
      await plan.click();
      return (await hint.getText()) === entityId;
    },
    { timeoutMsg: `a click into the middle of the floor plan does not show ${entityId} in the status bar` },
  );
}

/**
 * Waits until „Rückgängig“ and „Wiederholen“ name the next Undo Steps `undo` and `redo`,
 * greyed out without one (as in the demo of M2).
 */
async function expectHistory({ undo, redo }: { undo: string | null; redo: string | null }): Promise<void> {
  const shown = async (label: string) => {
    const button = browser().$(`button=${label}`);
    const title = await button.getAttribute("title");
    return (await button.isEnabled()) ? title : `${title}, greyed out`;
  };
  const expected = (label: string, next: string | null, keys: string) =>
    next === null ? `${label} (${keys}), greyed out` : `${label}: ${next} (${keys})`;
  await expect
    .poll(async () => [await shown("Rückgängig"), await shown("Wiederholen")], {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual([expected("Rückgängig", undo, "Strg+Z"), expected("Wiederholen", redo, "Strg+Shift+Z")]);
}

/**
 * Replaces the text of `field` with `text`, typed as a user does. `setValue` of WebdriverIO
 * does not replace the text of a filled field.
 */
async function typeOver(field: ChainablePromiseElement, text: string): Promise<void> {
  await field.click();
  await browser().keys([Key.Ctrl, "a"]);
  await browser().keys(text);
  expect(await field.getValue()).toBe(text);
}

function wallFolder(): string {
  return path.join(projectFolder, "objects", WALL);
}

function wallFile(): string {
  return path.join(wallFolder(), "object.json");
}

/** `parameters.height` of the wall, from its file. */
function wallHeight(): number {
  return (JSON.parse(readFileSync(wallFile(), "utf8")) as { parameters: { height: number } })
    .parameters.height;
}

/** `parameters.thickness` of the wall, from its file. */
function wallThickness(): number {
  return (JSON.parse(readFileSync(wallFile(), "utf8")) as { parameters: { thickness: number } })
    .parameters.thickness;
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
