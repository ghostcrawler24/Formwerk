/**
 * End-to-end test of the „Fertig, wenn“ demo of M2 in the running desktop app (ADR 0001,
 * Seam D): new project → in the popup „Geschosse“ insert „Obergeschoss“ above and
 * „Untergeschoss“ below the Erdgeschoss → draw a wall on each → move the one in the
 * Obergeschoss, delete the one in the Untergeschoss → Strg+Z twice, Strg+Shift+Z twice →
 * quit the app and start it again → open the project through „Zuletzt verwendet“: three
 * Storeys, the moved wall at its new place, the deleted one gone, „Rückgängig“ greyed out.
 * Outside the app it reads `storeys.json`, the moved wall, the folder of the deleted one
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

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt";

/** The wall drawn first, in the Untergeschoss; it is deleted. */
const LOWER_WALL = "wall-001";
/** The wall drawn second, in the Obergeschoss; it is moved. */
const UPPER_WALL = "wall-002";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demo of M1). Each wall goes from 100 px left to 100 px right of the middle, from
 * x = -2 m to x = 2 m along y = 0; the move goes 100 px up, 2 m in y.
 */
const WALL_START = { x: -100, y: 0 };
const WALL_END = { x: 100, y: 0 };
const MOVE_TARGET = { x: 0, y: -100 };
const MOVE_OFFSET = { x: 0, y: 2 };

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

test("the demo of M2: two Storeys inserted, a wall moved and one deleted, both undone and redone, are the same after a restart of the app", async () => {
  // The axis of the upper wall as drawn, read from its file.
  let drawnAxis: Axis | undefined;

  await step("the start screen shows no recently used project of the user", async () => {
    await browser().$("h2=Zuletzt verwendet").waitForDisplayed();
    await browser().$("p=Noch keine Projekte verwendet.").waitForDisplayed();
  });

  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Grundriss Erdgeschoss"]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the popup „Geschosse“ inserts „Obergeschoss“ above and „Untergeschoss“ below the Erdgeschoss, with a tab each", async () => {
    await browser().$("button=Geschosse").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The rows from the top: the one Storey is marked at first.
    await dialog.$("button=Darüber einfügen").click();
    await typeOver(nameField(dialog, 1), "Obergeschoss");
    // A click into its field marks the Erdgeschoss.
    await nameField(dialog, 2).click();
    await dialog.$("button=Darunter einfügen").click();
    await typeOver(nameField(dialog, 3), "Untergeschoss");
    expect(await storeyRows(dialog)).toEqual([
      ["Obergeschoss", "3.000"],
      ["Erdgeschoss", "0.000"],
      ["Untergeschoss", "-3.000"],
    ]);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expect
      .poll(tabTitles, { timeout: WAIT_TIMEOUT_MS })
      .toEqual(["Grundriss Untergeschoss", "Grundriss Erdgeschoss", "Grundriss Obergeschoss"]);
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

  await step("G and two clicks move the selected wall of the Obergeschoss", async () => {
    const plan = await floorPlan("Obergeschoss");
    await browser().keys("g");
    await expectHint("Bezugspunkt klicken.");
    await plan.click();
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await plan.click(MOVE_TARGET);
    await expectHistory({ undo: "Verschieben", redo: null });
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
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
    await expectHistory({ undo: "Verschieben", redo: "Löschen" });
    expect(existsSync(wallFile(LOWER_WALL))).toBe(true);
    await selectInMiddle(await floorPlan("Untergeschoss"), LOWER_WALL);
  });

  await step("Strg+Z takes back „Verschieben“: the wall of the Obergeschoss is at its old place", async () => {
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Wand anlegen", redo: "Verschieben" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), drawnAxis!, 9);
  });

  await step("Strg+Shift+Z repeats „Verschieben“", async () => {
    await browser().keys([Key.Ctrl, Key.Shift, "z"]);
    await expectHistory({ undo: "Verschieben", redo: "Löschen" });
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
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
    ]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("the wall of the Obergeschoss is at its new place", async () => {
    const plan = await openFloorPlan("Obergeschoss");
    // A plan opened anew shows the whole scene in its middle: the middle of the moved wall,
    // 2 m away from the middle of the wall as drawn.
    const middle = await pointerPointInMiddle(plan);
    const [start, end] = moved(drawnAxis!);
    const wallMiddle = { x: (start[0] + end[0]) / 2, y: (start[1] + end[1]) / 2 };
    expect(
      Math.hypot(middle.x - wallMiddle.x, middle.y - wallMiddle.y),
      `the middle of the plan lies at ${JSON.stringify(middle)}, that of the moved wall at ${JSON.stringify(wallMiddle)}`,
    ).toBeLessThan(0.5);
    await selectInMiddle(plan, UPPER_WALL);
  });

  await step("the wall of the Untergeschoss is gone", async () => {
    const plan = await openFloorPlan("Untergeschoss");
    // It was drawn in the middle of the plan, and a plan opened anew would show it there;
    // a click on it would show its ID. Give the click the time to show one.
    await plan.click();
    await browser().pause(1_000);
    expect(await browser().$(".statusbar-hint").getText()).toBe(NO_HINT);
  });

  await step("the files: three Storeys by elevation, the moved axis, no folder of the deleted wall, the counters", () => {
    const storeys = readRecord<{ storeys: { id: string; name: string; elevation: number }[] }>(
      "storeys.json",
    ).storeys;
    expect(storeys.map((storey) => [storey.name, storey.elevation])).toEqual([
      ["Untergeschoss", -3],
      ["Erdgeschoss", 0],
      ["Obergeschoss", 3],
    ]);
    expect(storeys[1]!.id).toBe("storey-ground");
    expect(storeys.map((storey) => storey.id).sort()).toEqual([
      "storey-001",
      "storey-002",
      "storey-ground",
    ]);
    expectAxisCloseTo(wallAxis(UPPER_WALL), moved(drawnAxis!), 6);
    expect(existsSync(wallFolder(LOWER_WALL))).toBe(false);
    expect(readRecord<{ counters: unknown }>("id-counters.json").counters).toEqual({
      storey: 2,
      wall: 2,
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
  return browser().$$("[role=tab]").map((tab) => tab.getText());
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

async function chooseTool(label: string): Promise<void> {
  const tool = browser().$(`button=${label}`);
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

/** The field „Name“ in the `row`-th row of the popup „Geschosse“, from the top, from 1. */
function nameField(dialog: ChainablePromiseElement, row: number): ChainablePromiseElement {
  return dialog.$(`tbody tr:nth-child(${row}) input[aria-label="Name"]`);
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

/** Name and elevation of each row of the popup „Geschosse“, from the top. */
async function storeyRows(dialog: ChainablePromiseElement): Promise<string[][]> {
  return dialog
    .$$("tbody tr")
    .map(async (row) => [
      await row.$('input[aria-label="Name"]').getValue(),
      await row.$('input[aria-label="Höhenlage"]').getValue(),
    ]);
}

/**
 * The project point the status bar shows with the pointer in the middle of `plan`. It
 * follows the pointer a moment later, so this waits until it shows the same twice.
 */
async function pointerPointInMiddle(
  plan: WebdriverIO.Element,
): Promise<{ x: number; y: number }> {
  const coordinates = browser().$(".statusbar-coordinates");
  const before = await coordinates.getText();
  await plan.moveTo();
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

/** `placement.axis` of the wall `entityId`, from its file. */
function wallAxis(entityId: string): Axis {
  const record = JSON.parse(readFileSync(wallFile(entityId), "utf8")) as {
    placement: { axis: Axis };
  };
  return record.placement.axis;
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
