/**
 * End-to-end test of the „Fertig, wenn“ demo of M4L (Minimal-Shell) in the running desktop
 * app (ADR 0001, Seam D): new project → hide and show the side panels with the toggles at
 * the top right → insert a Storey in the popup „Geschosse“, OK: the tab of its floor plan
 * is there → close the tab of the floor plan of the Erdgeschoss and open it again through
 * the Storey switcher → draw a wall with „Wand“ from the toolbar → change its height in the
 * infobox → delete it through the right-click menu › „Löschen“ → take back two steps at
 * once through the list of „Rückgängig“ → change the thickness of the wall in the settings
 * dialog of M3, opened through the right-click menu › „Eigenschaften“ → the input aids of
 * M3.1 and M3.2 in the shell (#132): a second wall parallel to the first, „Messen“ from the
 * toolbar between both, at two references switched in the field „Bezug“ of the infobox;
 * „Raster“ and „Rasterfang“ from the snap palette, a third wall drawn onto the grid;
 * „Benutzerursprung setzen“ and „zurücksetzen“ by their symbols, read in the coordinates of
 * the status bar; the Assembly of the second wall changed in the infobox. Outside the app it
 * reads the height of the wall in its file, after the change and after taking it back, the
 * two Storeys, its thickness after the settings dialog, the ends of the wall drawn with
 * „Rasterfang“ and the Assembly of the second wall. Each step fails the test if it does
 * not work.
 *
 * Deviations from the demo in the spec (#81):
 * - Since #174 the left panel shows „Ebenen“ (before, it was empty and its toggle greyed
 *   out); the test hides and shows it and the right panel („Prüfung“).
 * - The Storey switcher lives in the floor plan. With the one Storey of a new project,
 *   closing its tab leaves no floor plan and so no switcher; the test first inserts a
 *   second Storey and closes and reopens the tab of the Erdgeschoss from the floor plan of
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
import {
  chooseRightTab,
  commandButton,
  measureReference,
  snapButton,
  toolButton,
  type ToolName,
} from "./shellButtons";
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
const DRAWN_THICKNESS = 0.24;
const NEW_THICKNESS = 0.3;

/**
 * The second wall, for the input aids of M3.1 and M3.2: parallel to the first, 2 m above
 * it, from (-2 m, 2 m) to (2 m, 2 m), drawn with the thickness of 0.24 m.
 */
const PARALLEL_WALL = "wall-002";
const PARALLEL_START = { x: -100, y: -100 };
const PARALLEL_END = { x: 100, y: -100 };

/**
 * „Messen“ clicks on the bodies 0.1 m beside the axes, 0.6 m right of their middles, without
 * Alt: at 50 px per metre the axis lies within the 10 px of the snap from everywhere on the
 * body, but a click into the body goes before the snap on the reference line and measures
 * the wall (#135).
 */
const ON_FIRST_BODY = { x: 30, y: 5 };
const ON_PARALLEL_BODY = { x: 30, y: -95 };

/**
 * The third wall, drawn with „Rasterfang“, clicked at about (-1.26 m, -2.02 m) and (0.74 m,
 * -2.02 m), between the lines of the grid (0.1 m apart, 5 px at 50 px per metre). It lies
 * 2 m below the first wall as the second lies above it, within the length of both: the
 * floor plan opened again shows all walls with the first in its middle.
 */
const GRID_WALL = "wall-003";
const OFF_GRID_START = { x: -63, y: 101 };
const OFF_GRID_END = { x: 37, y: 101 };
const OFF_GRID_POINTER = { x: 63, y: 157 };
/** The finest spacing of the construction grid of a new project. */
const GRID_SPACING = 0.1;

/**
 * „Benutzerursprung setzen“ clicks 2 px beside the start of the second wall; the status bar
 * shows the coordinates of a point away from all walls.
 */
const BESIDE_PARALLEL_START = { x: -98, y: -98 };
const BESIDE_WALLS = { x: -60, y: 60 };

/** Two Assemblies of the standard set of a new project, 0.36 m and 0.135 m in all. */
const OUTER_ASSEMBLY = "Außenwand verputzt";
const INNER_ASSEMBLY = "Innenwand";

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

test("the demo of M4L: panels hidden and shown, a Storey inserted, a closed floor plan opened again through the Storey switcher, a wall drawn from the toolbar, its height changed in the infobox, deleted through the right-click menu, two steps taken back through the list, its thickness changed in the settings dialog from the right-click menu, „Messen“ with its reference in the infobox, grid and grid snap from the snap palette, the user origin set and reset, an Assembly changed in the infobox", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Grundriss Erdgeschoss", "3D"]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the left panel shows „Ebenen“ (#174), its toggle hides and shows it; the toggle of the right panel hides and shows „Prüfung“", async () => {
    const left = panelToggle("Linkes Panel");
    const leftPanel = browser().$("aside.shell-left");
    expect(await left.getAttribute("aria-pressed")).toBe("true");
    expect(await leftPanel.$("h2=Ebenen").isDisplayed()).toBe(true);
    await left.click();
    await leftPanel.waitForDisplayed({ reverse: true });
    await left.click();
    await leftPanel.waitForDisplayed();

    const right = panelToggle("Rechtes Panel");
    const panel = browser().$("aside.shell-right");
    expect(await right.getAttribute("aria-pressed")).toBe("true");
    // The right side has the tabs „KI“ and „Panels“ (#235); „Prüfung“ is in the second.
    await chooseRightTab(browser(), "Panels");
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
      "Geschosse ändern",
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

  await step("„Wand“ from the toolbar draws a second wall, parallel to the first, 2 m above it", async () => {
    const plan = await floorPlan("Erdgeschoss");
    await chooseTool("Wand");
    await plan.click(PARALLEL_START);
    await plan.click(PARALLEL_END);
    await expectWallCount(2);
    await chooseTool("Auswahl");
    await expectHistory({ undo: "Wand anlegen", redo: null });
    expect(axisOf(PARALLEL_WALL)[0][1]).toBeCloseTo(axisOf(PARALLEL_WALL)[1][1], 9);
  });

  await step("„Messen“ from the toolbar shows the field „Bezug“ in the infobox; clicks on both walls measure the distance of their reference lines, and after „Bezug weiterschalten“ the clear width between their inner edges, in the status bar and the tracker without a dimension line, without an Undo Step", async () => {
    const plan = await floorPlan("Erdgeschoss");
    const reference = measureReference(browser());
    expect(await reference.value.isExisting()).toBe(false);
    await chooseTool("Messen");
    await expect.poll(() => reference.value.getText(), { timeout: WAIT_TIMEOUT_MS }).toBe("Bezugslinie");
    // From the axis of the first wall to the one of the second, both drawn without a snap.
    const axes = Math.abs(axisOf(PARALLEL_WALL)[0][1] - axisOf(WALL)[0][1]);
    await plan.click(ON_FIRST_BODY);
    await plan.click(ON_PARALLEL_BODY);
    await expectMeasurement(`Abstand ${axes.toFixed(2)} m · Winkel 0.0°`);
    // Without a dimension line (#163): the values and the reference stand in the tracker.
    expect(await trackerReadout("Bezug")).toBe("BL");
    expect(await trackerReadout("Abstand")).toBe(axes.toFixed(2));
    expect(await browser().$(".viewport-dimension-label").isExisting()).toBe(false);

    await reference.next.click();
    await expect.poll(() => reference.value.getText(), { timeout: WAIT_TIMEOUT_MS }).toBe("Innenkante");
    // The axes lie in the middle of the bodies: half of 0.30 m and half of 0.24 m less.
    await plan.click(ON_FIRST_BODY);
    await plan.click(ON_PARALLEL_BODY);
    await expectMeasurement(`Abstand ${(axes - NEW_THICKNESS / 2 - DRAWN_THICKNESS / 2).toFixed(2)} m · Winkel 0.0°`);
    expect(await trackerReadout("Bezug")).toBe("IK");

    await chooseTool("Auswahl");
    await reference.value.waitForExist({ reverse: true });
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("„Raster“ in the snap palette hides and shows the construction grid in the floor plan", async () => {
    const plan = await floorPlan("Erdgeschoss");
    const grid = snapButton(browser(), "Raster");
    // A new project shows the grid.
    expect(await grid.getAttribute("aria-pressed")).toBe("true");
    await grid.click();
    expect(await grid.getAttribute("aria-pressed")).toBe("false");
    // The pointer stays on the button, outside the plan, from here on.
    const without = await settledPicture(plan);
    await grid.click();
    expect(await grid.getAttribute("aria-pressed")).toBe("true");
    await expect
      .poll(() => picture(plan), { timeout: WAIT_TIMEOUT_MS, message: "the plan looks the same with the grid" })
      .not.toBe(without);
  });

  await step("„Rasterfang“ in the snap palette: the pointer snaps onto a crossing of the grid, and a wall drawn with it starts and ends on the grid", async () => {
    const plan = await floorPlan("Erdgeschoss");
    const gridSnap = snapButton(browser(), "Rasterfang");
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("false");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");

    await chooseTool("Wand");
    // Each click at once, without resting there: a grid crossing the pointer rests on for
    // 0.5 s becomes a point of the track, and a track line through it wins over the grid.
    await plan.click(OFF_GRID_START);
    await plan.click(OFF_GRID_END);
    await expectWallCount(3);
    for (const [x, y] of axisOf(GRID_WALL)) {
      expectOnGrid(x);
      expectOnGrid(y);
    }
    // Between two crossings, the marker shows the one the pointer snaps to.
    await movePointer(plan, OFF_GRID_POINTER);
    await expectSnapLabel("Rasterpunkt");
    await chooseTool("Auswahl");

    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("false");
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("„Benutzerursprung setzen“ in the snap palette at the start of the second wall: the status bar shows the coordinates from there; „Benutzerursprung zurücksetzen“ shows them from the project origin again", async () => {
    const plan = await floorPlan("Erdgeschoss");
    const reset = snapButton(browser(), "Benutzerursprung zurücksetzen");
    expect(await reset.isEnabled()).toBe(false);
    await movePointer(plan, BESIDE_WALLS);
    const fromProjectOrigin = await coordinates();

    await snapButton(browser(), "Benutzerursprung setzen").click();
    await expectHint("Benutzerursprung klicken, Escape bricht ab.");
    await movePointer(plan, BESIDE_PARALLEL_START);
    await expectSnapLabel("Endpunkt");
    await plan.click(BESIDE_PARALLEL_START);
    await expect.poll(() => reset.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);

    await movePointer(plan, BESIDE_WALLS);
    const fromUserOrigin = await coordinates();
    const [originX, originY] = axisOf(PARALLEL_WALL)[0];
    // Both written to 2 decimals.
    expect(Math.abs(fromUserOrigin.x - (fromProjectOrigin.x - originX))).toBeLessThan(0.011);
    expect(Math.abs(fromUserOrigin.y - (fromProjectOrigin.y - originY))).toBeLessThan(0.011);

    await reset.click();
    await expect.poll(() => reset.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    await movePointer(plan, BESIDE_WALLS);
    expect(await coordinates()).toEqual(fromProjectOrigin);
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("the second wall gets the Assembly „Außenwand verputzt“ in the settings dialog; the field „Aufbau“ of the infobox changes it to „Innenwand“, and its file has it", async () => {
    const plan = await floorPlan("Erdgeschoss");
    await selectAt(plan, ON_PARALLEL_BODY, PARALLEL_WALL);
    const assembly = browser().$('[role="group"][aria-label="Infobox"] select[aria-label="Aufbau"]');
    // A wall with a thickness of its own has no Assembly to choose.
    expect(await assembly.isExisting()).toBe(false);

    await plan.click({ button: "right", ...ON_PARALLEL_BODY });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Eigenschaften").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    const structure = dialog.$('select[aria-label="Dicke oder Aufbau"]');
    await structure.selectByAttribute("value", "assembly");
    await dialog.$('select[aria-label="Aufbau"]').selectByVisibleText(OUTER_ASSEMBLY);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: CHANGE_SETTINGS, redo: null });

    await expect.poll(() => assembly.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(cadId(OUTER_ASSEMBLY));
    const thickness = infoboxField("Dicke");
    expect(await thickness.getValue()).toBe("0.36");
    expect(await thickness.getAttribute("readonly")).not.toBeNull();

    await assembly.selectByVisibleText(INNER_ASSEMBLY);
    await expect
      .poll(() => wallRecord(PARALLEL_WALL).parameters.assemblyRef, { timeout: WAIT_TIMEOUT_MS })
      .toBe(cadId(INNER_ASSEMBLY));
    await expect.poll(() => assembly.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(cadId(INNER_ASSEMBLY));
    // „Innenwand“ is 0.135 m in all.
    await expect.poll(() => thickness.getValue(), { timeout: WAIT_TIMEOUT_MS }).not.toBe("0.36");
    expect(Number(await thickness.getValue())).toBeCloseTo(0.135, 1);
    await expectHistory({ undo: CHANGE_SETTINGS, redo: null });
    await chooseTool("Auswahl");
  });

  await step("the files: the wall with the height it was drawn with and the thickness of the settings dialog, the second wall with the Assembly of the infobox, two Storeys", () => {
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
    expect(wallThickness()).toBeCloseTo(NEW_THICKNESS, 9);
    // With an Assembly, a wall has no thickness of its own.
    const parameters = wallRecord(PARALLEL_WALL).parameters;
    expect(parameters.assemblyRef).toBe(cadId(INNER_ASSEMBLY));
    expect(parameters).not.toHaveProperty("thickness");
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
  return browser().$$("button.shell-tab").map((tab) => tab.getText());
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
  await selectAt(plan, undefined, entityId);
}

/**
 * Clicks `offset` px from the middle of `plan` (into the middle without one) with „Auswahl“
 * until the hint text shows `entityId`, the component selected.
 */
async function selectAt(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number } | undefined,
  entityId: string,
): Promise<void> {
  const hint = browser().$(".statusbar-hint");
  await browser().waitUntil(
    async () => {
      await plan.click(offset);
      return (await hint.getText()) === entityId;
    },
    { timeoutMsg: `a click into the floor plan does not show ${entityId} in the status bar` },
  );
}

/**
 * Moves the pointer without a click `offset` px from the middle of `plan`, and waits until
 * the coordinates in the status bar follow it (as in the demo of M3.2).
 */
async function movePointer(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<void> {
  const shown = browser().$(".statusbar-coordinates");
  const before = await shown.getText();
  // A move one pixel aside first, so the status bar changes even at the same place.
  await browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x + 1, y: offset.y })
    .pause(50)
    .move({ origin: plan, x: offset.x, y: offset.y })
    .perform();
  let last = before;
  let reads = 0;
  await browser().waitUntil(
    async () => {
      const text = await shown.getText();
      reads += 1;
      const settled = text === last && (text !== before || reads > 2);
      last = text;
      return settled;
    },
    { interval: 100, timeoutMsg: "the status bar does not show where the pointer is" },
  );
}

/** The coordinates of the pointer in the status bar, „x 1.00 m · y -2.00 m“, in metres. */
async function coordinates(): Promise<{ x: number; y: number }> {
  const text = await browser().$(".statusbar-coordinates").getText();
  const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
  if (match === null) {
    throw new Error(`the status bar shows no coordinates but „${text}“`);
  }
  return { x: Number(match[1]), y: Number(match[2]) };
}

/** Waits until the hint texts beside the pointer (e.g. the snap marker) are just `text`. */
async function expectSnapLabel(text: string): Promise<void> {
  await expect
    .poll(async () => browser().$$(".viewport-snap-label").map((label) => label.getText()), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual([text]);
}

async function expectHint(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-hint").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
}

/** The value of the read-only field `name` of the tracker of „Messen“. */
async function trackerReadout(name: string): Promise<string> {
  return browser().$(`.pointer-input input[aria-label="${name}"]`).getValue();
}

/** Waits until the field „Messung“ of the status bar shows `text`. */
async function expectMeasurement(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-measurement").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
}

/** What `plan` shows, as a PNG in base64. */
async function picture(plan: WebdriverIO.Element): Promise<string> {
  return browser().takeElementScreenshot(plan.elementId);
}

/** What `plan` shows once it is drawn: the same picture twice in a row. */
async function settledPicture(plan: WebdriverIO.Element): Promise<string> {
  let last = await picture(plan);
  await browser().waitUntil(
    async () => {
      const next = await picture(plan);
      const settled = next === last;
      last = next;
      return settled;
    },
    { interval: 200, timeoutMsg: "the floor plan does not settle" },
  );
  return last;
}

/** `value` is a whole multiple of the spacing of the grid, up to rounding. */
function expectOnGrid(value: number): void {
  const lines = value / GRID_SPACING;
  expect(Math.abs(lines - Math.round(lines)), `${value} on the grid`).toBeLessThan(1e-6);
}

/** Waits until the project has `count` walls, by the counter in `id-counters.json`. */
async function expectWallCount(count: number): Promise<void> {
  await expect
    .poll(
      () => {
        try {
          return readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall;
        } catch {
          return undefined;
        }
      },
      { timeout: WAIT_TIMEOUT_MS },
    )
    .toBe(count);
}

/**
 * Waits until „Rückgängig“ and „Wiederholen“ name the next Undo Steps `undo` and `redo`,
 * greyed out without one (as in the demo of M2).
 */
async function expectHistory({ undo, redo }: { undo: string | null; redo: string | null }): Promise<void> {
  const shown = async (label: string) => {
    const button = commandButton(browser(), label);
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

interface WallRecord {
  placement: { axis: [number, number, number][] };
  parameters: Record<string, unknown>;
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

/** The axis of the wall `entityId` from its file, start and end. */
function axisOf(entityId: string): [number, number, number][] {
  return wallRecord(entityId).placement.axis;
}

/** The ID of the Assembly named `name` in `cad/assemblies.json`. */
function cadId(name: string): string {
  const entry = readRecord<{ entries: { id: string; name: string }[] }>(
    path.join("cad", "assemblies.json"),
  ).entries.find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/assemblies.json has no entry „${name}“`);
  }
  return entry.id;
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
