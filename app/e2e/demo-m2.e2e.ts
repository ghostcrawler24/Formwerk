/**
 * End-to-end test of the „Fertig, wenn“ demo of M2 in the running desktop app (ADR 0001,
 * Seam D): new project → in the popup „Geschosse“ insert „Obergeschoss“ above and
 * „Untergeschoss“ below the Erdgeschoss → draw a wall on each → grab the selected one in the
 * Obergeschoss directly, without a Pet Palette: a click on its body and the target point
 * move it, a click on its end point and the new end move that corner, a click on its
 * reference line and the new place of the point there split it into two connected walls
 * → in the popup give the Erdgeschoss a Storey height of 3.5 m (the Obergeschoss rises
 * with it) → delete the wall in the Untergeschoss → Strg+Z five times, Strg+Shift+Z five
 * times → quit the app and start it again → open the project through „Zuletzt verwendet“:
 * three Storeys with the Storey heights, the two walls of the split at their places, the
 * deleted one gone, „Rückgängig“ greyed out. Outside the app it reads `storeys.json` with
 * the heights, the axes and connections of the two walls, the folder of the deleted one
 * and `id-counters.json`. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demo of M1 (demo.e2e.ts), everything lives in a temporary folder; the app
 * started again gets the same user-local data, so it lists the project as recently used.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp, type DesktopAppOptions } from "./desktopApp";
import { step } from "./step";
import { commandButton, toolButton, type ToolName } from "./shellButtons";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt";

/** The wall drawn first, in the Untergeschoss; it is deleted. */
const LOWER_WALL = "wall-001";
/** The wall drawn second, in the Obergeschoss; it is moved, and split. */
const UPPER_WALL = "wall-002";
/** The wall the split adds, from the new point to the old end of the upper wall. */
const SPLIT_WALL = "wall-003";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demo of M1). Each wall goes from 100 px left to 100 px right of the middle, from
 * x = -2 m to x = 2 m along y = 0, 0.24 m (12 px) thick around its axis.
 */
const WALL_START = { x: -100, y: 0 };
const WALL_END = { x: 100, y: 0 };

/**
 * The move grabs the body 4 px below the axis, beside the ±3 px of its reference line (a
 * click there would split the wall). Since #107 the drawing aid sets the reference point,
 * which snaps onto the reference line (10 px), so the target 100 px above the axis moves the
 * wall 2 m up in y.
 */
const BODY_POINT = { x: 0, y: 4 };
const MOVE_TARGET = { x: 0, y: -100 };
const MOVE_OFFSET = { x: 0, y: 2 };

/**
 * The end point of the moved wall at x = 2 m, y = 2 m, 100 px right of and up from the
 * middle; „Ecke verschieben“ takes it 50 px further right and up, to x = 3 m, y = 3 m.
 */
const MOVED_END = { x: 100, y: -100 };
const CORNER_TARGET = { x: 150, y: -150 };
const CORNER_END: [number, number] = [3, 3];

/**
 * The split grabs the reference line of the wall from x = -2 m, y = 2 m to x = 3 m,
 * y = 3 m in its middle, at x = 0.5 m, y = 2.5 m, and takes the new point 50 px down, to
 * x = 0.5 m, y = 1.5 m: a new corner between the two old ends.
 */
const SPLIT_POINT = { x: 25, y: -125 };
const SPLIT_TARGET = { x: 25, y: -75 };
const SPLIT_CORNER: [number, number] = [0.5, 1.5];

/** The Storey height of the Erdgeschoss in the popup, 0.5 m more than the 3 m it starts with. */
const GROUND_HEIGHT = "3.50";
const LIFT = 0.5;

/** The hint text of the status bar when no tool and no selection has one. */
const NO_HINT = "Bereit.";

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

type Axis = [[number, number, number], [number, number, number]];

let temporary = "";
let projectFolder = "";
let options: DesktopAppOptions | undefined;
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m2-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  options = {
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
  };
  app = await startDesktopApp(options);
});

afterAll(async () => {
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M2: two Storeys inserted, a wall moved, its corner moved and the wall split, a Storey height changed and a wall deleted, all undone and redone, are the same after a restart of the app", async () => {
  // The axis of the upper wall as drawn and after „Ecke verschieben“, read from its file.
  let drawnAxis: Axis | undefined;
  let cornerAxis: Axis | undefined;
  // The axes of the upper wall and of the wall the split adds, after „Wand teilen“.
  let upperAxis: Axis | undefined;
  let splitAxis: Axis | undefined;

  await step("the start screen shows no recently used project of the user", async () => {
    await browser().$("h2=Zuletzt verwendet").waitForDisplayed();
    await browser().$("p=Noch keine Projekte verwendet.").waitForDisplayed();
  });

  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Grundriss Erdgeschoss", "3D"]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the popup „Geschosse“ inserts „Obergeschoss“ above and „Untergeschoss“ below the Erdgeschoss, with a tab each", async () => {
    await openStoreys();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The rows from the top: the one Storey is marked at first.
    await dialog.$("button=Darüber einfügen").click();
    await typeOver(rowField(dialog, 1, "Name"), "Obergeschoss");
    // A click into its field marks the Erdgeschoss.
    await rowField(dialog, 2, "Name").click();
    await dialog.$("button=Darunter einfügen").click();
    await typeOver(rowField(dialog, 3, "Name"), "Untergeschoss");
    expect(await storeyRows(dialog)).toEqual([
      ["Obergeschoss", "3.00", "3.00"],
      ["Erdgeschoss", "0.00", "3.00"],
      ["Untergeschoss", "-3.00", "3.00"],
    ]);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expect
      .poll(tabTitles, { timeout: WAIT_TIMEOUT_MS })
      .toEqual(["Grundriss Untergeschoss", "Grundriss Erdgeschoss", "Grundriss Obergeschoss", "3D"]);
    await expectHistory({ undo: "Geschosse ändern", redo: null });
  });

  await step("the wall tool draws a wall in the floor plan of the Untergeschoss", async () => {
    const plan = await openFloorPlan("Untergeschoss");
    await drawWall(plan);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await selectInMiddle(plan, LOWER_WALL);
  });

  await step("the wall tool draws a wall in the floor plan of the Obergeschoss", async () => {
    const plan = await openFloorPlan("Obergeschoss");
    await drawWall(plan);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await selectInMiddle(plan, UPPER_WALL);
    drawnAxis = wallAxis(UPPER_WALL);
    // At the elevation of the Obergeschoss.
    expectAxisCloseTo(drawnAxis, [[-2, 0, 3], [2, 0, 3]], 1);
  });

  await step("a click on the body of the selected wall of the Obergeschoss and the target point move it, without a Pet Palette", async () => {
    const plan = await floorPlan("Obergeschoss");
    // The reference point of the move.
    await plan.click(BODY_POINT);
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await plan.click(MOVE_TARGET);
    await expectHistory({ undo: "Verschieben", redo: null });
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
  });

  await step("a click on the end point of the moved wall and the new end move that end alone", async () => {
    const plan = await floorPlan("Obergeschoss");
    // The wall stays selected after the move.
    await plan.click(MOVED_END);
    await expectHint("Neues Ende klicken, Escape bricht ab.");
    await plan.click(CORNER_TARGET);
    await expectHistory({ undo: "Ecke verschieben", redo: null });
    cornerAxis = wallAxis(UPPER_WALL);
    const [start, end] = moved(drawnAxis!);
    // The start stays where it is, the end goes to the click, at the same height.
    expectAxisCloseTo(cornerAxis, [start, cornerAxis[1]], 6);
    expectAxisCloseTo(cornerAxis, [start, [...CORNER_END, end[2]]], 1);
  });

  await step("a click on the reference line of the wall and the new place of the point there split it into two walls connected at that point", async () => {
    const plan = await floorPlan("Obergeschoss");
    // The wall stays selected after „Ecke verschieben“.
    await plan.click(SPLIT_POINT);
    await expectHint("Neue Lage des Punkts klicken, Escape bricht ab.");
    await plan.click(SPLIT_TARGET);
    await expectHistory({ undo: "Wand teilen", redo: null });
    upperAxis = wallAxis(UPPER_WALL);
    splitAxis = wallAxis(SPLIT_WALL);
    const [start, end] = cornerAxis!;
    // The wall keeps its start and ends at the new point, at the click; the new wall goes
    // from there to the old end, at the same height and with the same parameters.
    expectAxisCloseTo(upperAxis, [start, upperAxis[1]], 6);
    expectAxisCloseTo(upperAxis, [start, [...SPLIT_CORNER, start[2]]], 1);
    expectAxisCloseTo(splitAxis, [upperAxis[1], end], 6);
    expect(wallRecord(SPLIT_WALL).parameters).toEqual(wallRecord(UPPER_WALL).parameters);
    expectSplitConnections();
  });

  await step("the popup „Geschosse“ gives the Erdgeschoss a Storey height of 3.5 m: the Obergeschoss and its walls rise by 0.5 m", async () => {
    await openStoreys();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await typeOver(rowField(dialog, 2, "Geschosshöhe"), GROUND_HEIGHT);
    // The Obergeschoss rises already in the popup, before OK.
    expect(await storeyRows(dialog)).toEqual(LIFTED_ROWS);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Geschosse ändern", redo: null });
    expect(storeysOnDisk()).toEqual(LIFTED_STOREYS);
    expectAxisCloseTo(wallAxis(UPPER_WALL), lifted(upperAxis!), 6);
    expectAxisCloseTo(wallAxis(SPLIT_WALL), lifted(splitAxis!), 6);
  });

  await step("Entf deletes the selected wall of the Untergeschoss", async () => {
    const plan = await openFloorPlan("Untergeschoss");
    await selectInMiddle(plan, LOWER_WALL);
    await browser().keys(Key.Delete);
    await expectHistory({ undo: "Löschen", redo: null });
    expect(existsSync(wallFolder(LOWER_WALL))).toBe(false);
  });

  await step("Strg+Z takes back „Löschen“: the wall of the Untergeschoss is there again", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Geschosse ändern", redo: "Löschen" });
    expect(existsSync(wallFile(LOWER_WALL))).toBe(true);
    await selectInMiddle(await floorPlan("Untergeschoss"), LOWER_WALL);
  });

  await step("Strg+Z takes back „Geschosse ändern“: the Erdgeschoss is 3 m high again, the Obergeschoss and its walls are back at 3 m", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Wand teilen", redo: "Geschosse ändern" });
    expect(storeysOnDisk()).toEqual(INSERTED_STOREYS);
    expectAxisCloseTo(wallAxis(UPPER_WALL), upperAxis!, 9);
    expectAxisCloseTo(wallAxis(SPLIT_WALL), splitAxis!, 9);
  });

  await step("Strg+Z takes back „Wand teilen“: one wall of the Obergeschoss again, without connections, the new one gone", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Ecke verschieben", redo: "Wand teilen" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), cornerAxis!, 9);
    expect(wallRecord(UPPER_WALL).references.connections).toBeUndefined();
    expect(existsSync(wallFolder(SPLIT_WALL))).toBe(false);
  });

  await step("Strg+Z takes back „Ecke verschieben“: the end of the wall of the Obergeschoss is at its old place", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Verschieben", redo: "Ecke verschieben" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
  });

  await step("Strg+Z takes back „Verschieben“: the wall of the Obergeschoss is at its old place", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Wand anlegen", redo: "Verschieben" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), drawnAxis!, 9);
  });

  await step("Strg+Shift+Z repeats „Verschieben“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Verschieben", redo: "Ecke verschieben" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
  });

  await step("Strg+Shift+Z repeats „Ecke verschieben“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Ecke verschieben", redo: "Wand teilen" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), cornerAxis!, 9);
  });

  await step("Strg+Shift+Z repeats „Wand teilen“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Wand teilen", redo: "Geschosse ändern" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), upperAxis!, 9);
    expectAxisCloseTo(wallAxis(SPLIT_WALL), splitAxis!, 9);
    expectSplitConnections();
  });

  await step("Strg+Shift+Z repeats „Geschosse ändern“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Geschosse ändern", redo: "Löschen" });
    expect(storeysOnDisk()).toEqual(LIFTED_STOREYS);
    expectAxisCloseTo(wallAxis(UPPER_WALL), lifted(upperAxis!), 6);
    expectAxisCloseTo(wallAxis(SPLIT_WALL), lifted(splitAxis!), 6);
  });

  await step("Strg+Shift+Z repeats „Löschen“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Löschen", redo: null });
    expect(existsSync(wallFolder(LOWER_WALL))).toBe(false);
  });

  await step("the app quits and starts again, with the project under „Zuletzt verwendet“", async () => {
    await app?.close();
    app = undefined;
    app = await startDesktopApp(options!);
    const entries = browser().$$(".recent-project");
    await browser().$(".recent-project").waitForDisplayed();
    expect(await entries.length).toBe(1);
    expect(await browser().$(".recent-project-name").getText()).toBe(PROJECT_NAME);
    expect(await browser().$(".recent-project-folder").getText()).toBe(projectFolder);
  });

  await step("the entry under „Zuletzt verwendet“ opens the project with its three Storeys and „Rückgängig“ greyed out", async () => {
    await browser().$(".recent-project").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    expect(await tabTitles()).toEqual([
      "Grundriss Untergeschoss",
      "Grundriss Erdgeschoss",
      "Grundriss Obergeschoss",
      "3D",
    ]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the popup „Geschosse“ shows the Storey height of the Erdgeschoss and the risen Obergeschoss", async () => {
    await openStoreys();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    expect(await storeyRows(dialog)).toEqual(LIFTED_ROWS);
    await dialog.$("button=Abbrechen").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: null, redo: null });
  });

  await step("the two walls of the Obergeschoss are where „Wand teilen“ put them", async () => {
    const plan = await openFloorPlan("Obergeschoss");
    // A plan opened anew shows the whole scene in its middle, at a scale of its own: the
    // middle of the box around both axes as they are after the split.
    const view = await planView(plan);
    const axes = [upperAxis!, splitAxis!];
    const xs = axes.flatMap((axis) => axis.map((point) => point[0]));
    const ys = axes.flatMap((axis) => axis.map((point) => point[1]));
    const boxMiddle = {
      x: (Math.min(...xs) + Math.max(...xs)) / 2,
      y: (Math.min(...ys) + Math.max(...ys)) / 2,
    };
    expect(
      Math.hypot(view.middle.x - boxMiddle.x, view.middle.y - boxMiddle.y),
      `the middle of the plan lies at ${JSON.stringify(view.middle)}, that of the walls at ${JSON.stringify(boxMiddle)}`,
    ).toBeLessThan(0.5);
    // A click on the middle of each axis selects that wall.
    for (const [entityId, axis] of [
      [UPPER_WALL, upperAxis!],
      [SPLIT_WALL, splitAxis!],
    ] as const) {
      await clickAt(plan, view, axisMiddle(axis));
      await expectHint(entityId);
    }
  });

  await step("the wall of the Untergeschoss is gone", async () => {
    const plan = await openFloorPlan("Untergeschoss");
    // It was drawn in the middle of the plan, and a plan opened anew would show it there;
    // a click on it would show its ID. Give the click the time to show one.
    await plan.click();
    await browser().pause(1_000);
    expect(await browser().$(".statusbar-hint").getText()).toBe(NO_HINT);
  });

  await step("the files: three Storeys by elevation with their heights, the risen axes of the two walls connected at the new point, no folder of the deleted wall, the counters", () => {
    expect(storeysOnDisk()).toEqual(LIFTED_STOREYS);
    const storeys = readRecord<StoreysRecord>("storeys.json").storeys;
    expect(storeys[1]!.id).toBe("storey-ground");
    expect(storeys.map((storey) => storey.id).sort()).toEqual([
      "storey-001",
      "storey-002",
      "storey-ground",
    ]);
    expectAxisCloseTo(wallAxis(UPPER_WALL), lifted(upperAxis!), 6);
    expectAxisCloseTo(wallAxis(SPLIT_WALL), lifted(splitAxis!), 6);
    expectSplitConnections();
    expect(existsSync(wallFolder(LOWER_WALL))).toBe(false);
    // Since M3 a new project also counts the IDs of the standard set of CAD Attributes.
    expect(readRecord<{ counters: object }>("id-counters.json").counters).toMatchObject({
      storey: 2,
      wall: 3,
    });
    return Promise.resolve();
  });

  passed = true;
});

/** The window of the app running now, also after the restart. */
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

/** Opens the tab of the floor plan of `storey`, which shows it anew. */
async function openFloorPlan(storey: string): Promise<WebdriverIO.Element> {
  const tab = browser().$(`button.shell-tab=Grundriss ${storey}`);
  await tab.click();
  expect(await tab.getAttribute("aria-selected")).toBe("true");
  const plan = floorPlan(storey);
  await plan.waitForDisplayed();
  return plan;
}

/** Draws a wall into the empty `plan` with the tool „Wand“ and goes back to „Auswahl“. */
async function drawWall(plan: WebdriverIO.Element): Promise<void> {
  await chooseTool("Wand");
  await plan.click(WALL_START);
  await plan.click(WALL_END);
  await chooseTool("Auswahl");
}

async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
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

async function expectHint(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-hint").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
}

/**
 * Waits until „Rückgängig“ and „Wiederholen“ name the next Undo Steps `undo` and `redo`,
 * greyed out without one: their titles, e.g. „Rückgängig: Löschen (Strg+Z)“, and „greyed
 * out“ after the title of one that is.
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
 * The field `label` („Name“, „Höhenlage“ or „Geschosshöhe“) in the `row`-th row of the
 * popup „Geschosse“, from the top, from 1.
 */
function rowField(
  dialog: ChainablePromiseElement,
  row: number,
  label: string,
): ChainablePromiseElement {
  return dialog.$(`tbody tr:nth-child(${row}) input[aria-label="${label}"]`);
}

/**
 * Replaces the text of `field` with `text`, typed as a user does. `setValue` of WebdriverIO
 * does not replace the text of a filled field in the popup.
 */
async function typeOver(field: ChainablePromiseElement, text: string): Promise<void> {
  await field.click();
  await browser().keys([Key.Ctrl, "a"]);
  await browser().keys(text);
  expect(await field.getValue()).toBe(text);
}

/** Opens the popup „Geschosse“ from the menu „Projekt“ of the topbar. */
async function openStoreys(): Promise<void> {
  await browser().$("button=Projekt").click();
  await browser().$('[role="menuitem"]=Geschosse').click();
}

/** Name, elevation and Storey height of each row of the popup „Geschosse“, from the top. */
async function storeyRows(dialog: ChainablePromiseElement): Promise<string[][]> {
  return dialog
    .$$("tbody tr")
    .map(async (row) => [
      await row.$('input[aria-label="Name"]').getValue(),
      await row.$('input[aria-label="Höhenlage"]').getValue(),
      await row.$('input[aria-label="Geschosshöhe"]').getValue(),
    ]);
}

/** The rows of the popup „Geschosse“ with a Storey height of 3.5 m for the Erdgeschoss. */
const LIFTED_ROWS = [
  ["Obergeschoss", "3.50", "3.00"],
  ["Erdgeschoss", "0.00", GROUND_HEIGHT],
  ["Untergeschoss", "-3.00", "3.00"],
];

interface StoreysRecord {
  storeys: { id: string; name: string; elevation: number; height: number }[];
}

/** Name, elevation and height of each Storey in `storeys.json`, in its order. */
function storeysOnDisk(): [string, number, number][] {
  return readRecord<StoreysRecord>("storeys.json").storeys.map((storey) => [
    storey.name,
    storey.elevation,
    storey.height,
  ]);
}

/** `storeys.json` after inserting the two Storeys: by elevation, each 3 m high. */
const INSERTED_STOREYS = [
  ["Untergeschoss", -3, 3],
  ["Erdgeschoss", 0, 3],
  ["Obergeschoss", 3, 3],
];

/** `storeys.json` with a Storey height of 3.5 m for the Erdgeschoss. */
const LIFTED_STOREYS = [
  ["Untergeschoss", -3, 3],
  ["Erdgeschoss", 0, 3.5],
  ["Obergeschoss", 3.5, 3],
];

interface PlanPoint {
  x: number;
  y: number;
}

/** Where a floor plan shows the project: the point in its middle, and its scale. */
interface PlanView {
  middle: PlanPoint;
  pixelsPerMetre: number;
}

/** How far right of the middle {@link planView} puts the pointer to measure the scale. */
const SCALE_PIXELS = 100;

/** What `plan` shows now, read from the status bar with the pointer at two places. */
async function planView(plan: WebdriverIO.Element): Promise<PlanView> {
  const middle = await pointerPoint(plan, { x: 0, y: 0 });
  const right = await pointerPoint(plan, { x: SCALE_PIXELS, y: 0 });
  return { middle, pixelsPerMetre: SCALE_PIXELS / (right.x - middle.x) };
}

/** Clicks into `plan`, which shows `view`, at the project point `point`. */
async function clickAt(plan: WebdriverIO.Element, view: PlanView, point: PlanPoint): Promise<void> {
  await plan.click({
    x: Math.round((point.x - view.middle.x) * view.pixelsPerMetre),
    // Up in the plan is down on the screen.
    y: Math.round((view.middle.y - point.y) * view.pixelsPerMetre),
  });
}

/**
 * The project point the status bar shows with the pointer `offset` px from the middle of
 * `plan`. It follows the pointer a moment later, so this waits until it shows the same twice.
 */
async function pointerPoint(plan: WebdriverIO.Element, offset: PlanPoint): Promise<PlanPoint> {
  const coordinates = browser().$(".statusbar-coordinates");
  const before = await coordinates.getText();
  await plan.moveTo({ xOffset: offset.x, yOffset: offset.y });
  let last = before;
  await browser().waitUntil(
    async () => {
      const text = await coordinates.getText();
      const settled = text !== before && text === last;
      last = text;
      return settled;
    },
    { interval: 100, timeoutMsg: "the status bar does not show where the pointer is" },
  );
  const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(last);
  if (match === null) {
    throw new Error(`the status bar shows no coordinates: ${last}`);
  }
  return { x: Number(match[1]), y: Number(match[2]) };
}

/** `axis` moved by {@link MOVE_OFFSET}. */
function moved(axis: Axis): Axis {
  const [start, end] = axis;
  return [
    [start[0] + MOVE_OFFSET.x, start[1] + MOVE_OFFSET.y, start[2]],
    [end[0] + MOVE_OFFSET.x, end[1] + MOVE_OFFSET.y, end[2]],
  ];
}

/** `axis` raised by {@link LIFT}, like the walls of the Obergeschoss. */
function lifted(axis: Axis): Axis {
  const [start, end] = axis;
  return [
    [start[0], start[1], start[2] + LIFT],
    [end[0], end[1], end[2] + LIFT],
  ];
}

/** Every coordinate of `axis` equals that of `expected` to `digits` decimals. */
function expectAxisCloseTo(axis: Axis, expected: Axis, digits: number): void {
  axis.forEach((point, index) =>
    point.forEach((coordinate, axisIndex) =>
      expect(coordinate, `point ${index}, coordinate ${axisIndex} of ${JSON.stringify(axis)}`).toBeCloseTo(
        expected[index]![axisIndex]!,
        digits,
      ),
    ),
  );
}

function wallFolder(entityId: string): string {
  return path.join(projectFolder, "objects", entityId);
}

function wallFile(entityId: string): string {
  return path.join(wallFolder(entityId), "object.json");
}

/** The middle of `axis` in the plan. */
function axisMiddle([start, end]: Axis): PlanPoint {
  return { x: (start[0] + end[0]) / 2, y: (start[1] + end[1]) / 2 };
}

interface WallEndRef {
  wallRef: string;
  end: "start" | "end";
}

interface WallRecord {
  references: { connections?: { start?: WallEndRef[]; end?: WallEndRef[] } };
  placement: { axis: Axis };
  parameters: unknown;
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return JSON.parse(readFileSync(wallFile(entityId), "utf8")) as WallRecord;
}

/** `placement.axis` of the wall `entityId`, from its file. */
function wallAxis(entityId: string): Axis {
  return wallRecord(entityId).placement.axis;
}

/**
 * After „Wand teilen“ the end of the upper wall and the start of the new one are connected,
 * in both files, and neither has any other connection.
 */
function expectSplitConnections(): void {
  expect(wallRecord(UPPER_WALL).references.connections).toEqual({
    end: [{ wallRef: SPLIT_WALL, end: "start" }],
  });
  expect(wallRecord(SPLIT_WALL).references.connections).toEqual({
    start: [{ wallRef: UPPER_WALL, end: "end" }],
  });
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
