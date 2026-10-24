/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.5 in the running desktop app (ADR 0001,
 * Seam D, #212): new project → the title bar with the menus next to the window buttons, the
 * topbar with symbols only → the wall tool with the method „Polywand“ from the infobox: a
 * chain begins straight, goes on as an arc through the palette „Segment“ and back to
 * straight, and is one Undo Step → „Rechteck“ and „Gedrehtes Rechteck“ from the infobox
 * (the palette „Methode“ is gone, so the click after the first point hits the plan) → the
 * three arc methods from the infobox, each one arc wall → the palette „Segment“ near the left
 * edge of the plan stays inside it and can be clicked → the pointer over a selected wall
 * stays black, as the lines of the crosshair and as the arrow
 * of the Arbeitsumgebung → the tab of the floor plan closed and opened again by „Geschlossene
 * Views“ → the panel „Suchen & Auswählen“ hidden and shown again by its switch, without a
 * shortcut.
 *
 * Outside the app it reads the `object.json` of the walls (axis, `arcAngle`, connections) and
 * the Undo Steps from the buttons „Rückgängig“ and „Wiederholen“. The pointer it reads from
 * the layer of the floor plan the viewport draws it on. Each step fails the test if it does
 * not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseFromMenu, chooseRightTab, commandButton, menuButton, panelSwitch, titleBar, toolButton, type ToolName } from "./shellButtons";
import { step } from "./step";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-5";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the other demos), y up in the plan, down on the screen; the offsets are px from that
 * middle. The Polywand: straight from the start to the first point, an arc turning left
 * (tangential, a quarter circle) to the second, straight again to the third. It starts at the
 * right, because the palette „Segment“ (about 490 px wide) stands left of the first point
 * and needs the room in the plan of 700 px.
 */
const CHAIN = {
  start: { x: 170, y: -120 },
  straightEnd: { x: 70, y: -120 },
  arcEnd: { x: 10, y: -60 },
  last: { x: -90, y: -60 },
};
/** The rectangle by two opposite corners, and the rotated one by a side and its depth. */
const RECTANGLE = { first: { x: -180, y: 20 }, opposite: { x: -80, y: 100 } };
const ROTATED = { first: { x: 40, y: 60 }, side: { x: 140, y: 20 }, depth: { x: 100, y: 120 } };
/**
 * The arc methods: by centre and radius a quarter circle round the centre (the pointer goes
 * the short way round), by three points a half circle, and tangential on from the end of
 * that half circle a quarter circle.
 */
const ARC_CENTRE = { centre: { x: -260, y: -110 }, start: { x: -220, y: -110 }, end: { x: -260, y: -150 } };
const ARC_THREE_POINTS = { start: { x: 220, y: -140 }, onArc: { x: 260, y: -100 }, end: { x: 220, y: -60 } };
const ARC_TANGENTIAL = { start: ARC_THREE_POINTS.end, end: { x: 180, y: -20 } };
/** The first point of a Polywand near the left edge of the plan. */
const NEAR_LEFT_EDGE = { x: -330, y: -20 };
/** A point on the first wall of the chain, away from its middle and ends. */
const ON_FIRST_PIECE = { x: 100, y: -120 };

/** The IDs of the walls in the order they are drawn. */
const CHAIN_WALLS = ["wall-001", "wall-002", "wall-003"];
const RECTANGLE_WALLS = ["wall-004", "wall-005", "wall-006", "wall-007"];
const ROTATED_WALLS = ["wall-008", "wall-009", "wall-010", "wall-011"];
const ARC_WALLS = { centre: "wall-012", threePoints: "wall-013", tangential: "wall-014" };

/** The title of the tab of the floor plan, and the panel that gets hidden and shown. */
const PLAN_TITLE = "Grundriss Erdgeschoss";
const PANEL_SWITCH = "Suchen & Auswählen";

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-5-"));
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

test("the demo of M3.5: a Polywand goes from straight to an arc and back in one Undo Step, the rectangles come from the infobox, the pointer stays black over a selected wall, a closed tab and the panel „Suchen & Auswählen“ come back without a shortcut, and the menus stand in the title bar", async () => {
  await step("„Neues Projekt“ creates the project; its name and the menus stand in the title bar beside the window buttons, the topbar has symbols only", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();

    const windowButton = titleBar(browser()).$('button[aria-label="Minimieren"]');
    await windowButton.waitForDisplayed();
    const windowRow = await windowButton.getLocation("y");
    for (const name of ["Projekt", "Attribute", "Einstellungen"] as const) {
      const menu = menuButton(browser(), name);
      await menu.waitForDisplayed();
      // In one row with the window buttons.
      expect(Math.abs((await menu.getLocation("y")) - windowRow), `the menu ${name}`).toBeLessThan(12);
    }
    expect(await titleBar(browser()).$('button[aria-label="Schließen"]').isDisplayed()).toBe(true);
    // The topbar below holds none of these menus, only commands as symbols with their name.
    for (const name of ["Projekt", "Attribute", "Einstellungen"]) {
      expect(await browser().$(".shell-commands").$(`button=${name}`).isExisting(), name).toBe(false);
    }
    expect(await commandButton(browser(), "Rückgängig").getText()).toBe("");
    await expectHistory({ undo: null, redo: null });
  });

  await step("„Wand“ with the method „Polywand“ from the infobox: no palette „Methode\", and the palette „Segment“ only from the first point on", async () => {
    await chooseTool("Wand");
    expect(await browser().$('[role="toolbar"][aria-label="Methode"]').isExisting()).toBe(false);
    await methodField().selectByVisibleText("Polywand");
    expect(await methodField().getValue()).toBe("polywall");
    expect(await segmentPalette().isExisting()).toBe(false);
    await floorPlan().click(CHAIN.start);
    await segmentPalette().waitForDisplayed();
    expect(await segmentEntry("Gerade").getAttribute("aria-pressed")).toBe("true");
    expect(await browser().$('[role="toolbar"][aria-label="Methode"]').isExisting()).toBe(false);
  });

  await step("straight, then the palette „Segment“ to „Bogen: tangential“, then back to „Gerade“: Enter ends the chain, three connected walls, the middle one an arc, one Undo Step „Wände anlegen“", async () => {
    const plan = await floorPlan();
    await plan.click(CHAIN.straightEnd);
    await segmentEntry("Bogen: tangential").click();
    expect(await segmentEntry("Bogen: tangential").getAttribute("aria-pressed")).toBe("true");
    await plan.click(CHAIN.arcEnd);
    await segmentEntry("Gerade").click();
    expect(await segmentEntry("Gerade").getAttribute("aria-pressed")).toBe("true");
    await plan.click(CHAIN.last);
    // Nothing is created before the chain ends.
    expect(existsSync(wallPath(CHAIN_WALLS[0]!))).toBe(false);
    await browser().keys("Enter");
    await expectWallCount(3);
    await expectHistory({ undo: "Wände anlegen", redo: null });

    const [first, arc, last] = CHAIN_WALLS.map(wallRecord) as [WallRecord, WallRecord, WallRecord];
    expect(first.placement.arcAngle ?? 0, "the first piece is straight").toBe(0);
    expect(Math.abs(Math.abs(arc.placement.arcAngle ?? 0) - 90), "the middle piece is a quarter circle").toBeLessThan(3);
    expect(last.placement.arcAngle ?? 0, "the last piece is straight").toBe(0);
    expect(first.references.connections).toEqual({ end: [{ wallRef: CHAIN_WALLS[1], end: "start" }] });
    expect(arc.references.connections).toEqual({
      start: [{ wallRef: CHAIN_WALLS[0], end: "end" }],
      end: [{ wallRef: CHAIN_WALLS[2], end: "start" }],
    });
    expect(last.references.connections).toEqual({ start: [{ wallRef: CHAIN_WALLS[1], end: "end" }] });
    // The palette is gone with the chain.
    await expect.poll(() => segmentPalette().isExisting(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
  });

  await step("one click on „Rückgängig“ takes back all three walls, „Wiederholen“ brings them back", async () => {
    await commandButton(browser(), "Rückgängig").click();
    await expect
      .poll(() => CHAIN_WALLS.some((wall) => existsSync(wallPath(wall))), { timeout: WAIT_TIMEOUT_MS })
      .toBe(false);
    await expectHistory({ undo: null, redo: "Wände anlegen" });
    await commandButton(browser(), "Wiederholen").click();
    await expect
      .poll(() => CHAIN_WALLS.every((wall) => existsSync(wallPath(wall))), { timeout: WAIT_TIMEOUT_MS })
      .toBe(true);
    await expectHistory({ undo: "Wände anlegen", redo: null });
  });

  await step("the method „Rechteck“ from the infobox: two clicks, four connected walls in one Undo Step", async () => {
    const plan = await floorPlan();
    await methodField().selectByVisibleText("Rechteck");
    expect(await methodField().getValue()).toBe("rectangle");
    // No palette covers the plan after the first point: the second click lands on the plan.
    await plan.click(RECTANGLE.first);
    expect(await browser().$('[role="toolbar"][aria-label="Methode"]').isExisting()).toBe(false);
    expect(await methodField().getValue()).toBe("rectangle");
    await plan.click(RECTANGLE.opposite);
    await expectWallCount(7);
    await expectHistory({ undo: "Wände anlegen", redo: null });
    expectClosedRing(RECTANGLE_WALLS);
    // 2 m × 1.6 m (to the pixel).
    const lengths = RECTANGLE_WALLS.map((wall) => lengthOf(wall)).sort((a, b) => a - b);
    expect(lengths[0]!).toBeCloseTo(1.6, 1);
    expect(lengths[3]!).toBeCloseTo(2, 1);
  });

  await step("the method „Gedrehtes Rechteck“ from the infobox: a side, then its depth, four connected walls in one Undo Step, the side at an angle", async () => {
    const plan = await floorPlan();
    await methodField().selectByVisibleText("Gedrehtes Rechteck");
    expect(await methodField().getValue()).toBe("rotatedRectangle");
    await plan.click(ROTATED.first);
    await plan.click(ROTATED.side);
    await plan.click(ROTATED.depth);
    await expectWallCount(11);
    await expectHistory({ undo: "Wände anlegen", redo: null });
    expectClosedRing(ROTATED_WALLS);
    const [start, end] = axisOf(ROTATED_WALLS[0]!);
    expect(Math.abs(end![1] - start![1]), "the first side is not parallel to an axis").toBeGreaterThan(0.5);
    expect(Math.abs(end![0] - start![0]), "the first side is not parallel to an axis").toBeGreaterThan(0.5);
  });

  await step("the three arc methods from the infobox: „Bogen: Mitte und Radius“, „Bogen: drei Punkte“ and „Bogen: tangential“ each draw one arc wall with its arc angle, one Undo Step „Wand anlegen“", async () => {
    const plan = await floorPlan();
    await methodField().selectByVisibleText("Bogen: Mitte und Radius");
    expect(await methodField().getValue()).toBe("arcCentre");
    await plan.click(ARC_CENTRE.centre);
    await plan.click(ARC_CENTRE.start);
    await plan.click(ARC_CENTRE.end);
    await expectWallCount(12);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    expectArcAngle(ARC_WALLS.centre, 90);

    await methodField().selectByVisibleText("Bogen: drei Punkte");
    expect(await methodField().getValue()).toBe("arcThreePoints");
    await plan.click(ARC_THREE_POINTS.start);
    await plan.click(ARC_THREE_POINTS.onArc);
    await plan.click(ARC_THREE_POINTS.end);
    await expectWallCount(13);
    expectArcAngle(ARC_WALLS.threePoints, 180);

    await methodField().selectByVisibleText("Bogen: tangential");
    expect(await methodField().getValue()).toBe("arcTangential");
    await plan.click(ARC_TANGENTIAL.start);
    await plan.click(ARC_TANGENTIAL.end);
    await expectWallCount(14);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    expectArcAngle(ARC_WALLS.tangential, 90);
    expect(wallRecord(ARC_WALLS.tangential).references.connections?.start).toEqual([
      { wallRef: ARC_WALLS.threePoints, end: "end" },
    ]);
  });

  await step("„Polywand“ with its first point near the left edge of the plan: the palette „Segment“ stays inside the plan, and its entries take a click", async () => {
    const plan = await floorPlan();
    await methodField().selectByVisibleText("Polywand");
    await plan.click(NEAR_LEFT_EDGE);
    await segmentPalette().waitForDisplayed();
    const planLeft = await plan.getLocation("x");
    const planRight = planLeft + (await plan.getSize("width"));
    const paletteLeft = await segmentPalette().getLocation("x");
    const paletteRight = paletteLeft + (await segmentPalette().getSize("width"));
    expect(paletteLeft, "the palette begins inside the plan").toBeGreaterThanOrEqual(planLeft);
    expect(paletteRight, "the palette ends inside the plan").toBeLessThanOrEqual(planRight);
    await segmentEntry("Bogen: tangential").click();
    expect(await segmentEntry("Bogen: tangential").getAttribute("aria-pressed")).toBe("true");
    await browser().keys("Escape");
    await expect.poll(() => segmentPalette().isExisting(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    await expectWallCount(14);
  });

  await step("„Auswahl“ selects the first wall of the chain; the pointer above it is black: two lines of the crosshair through the pointer, the system cursor off", async () => {
    await chooseTool("Auswahl");
    const plan = await floorPlan();
    await selectAt(plan, ON_FIRST_PIECE, CHAIN_WALLS[0]!);
    await movePointer(plan, ON_FIRST_PIECE);
    await expect.poll(pointerLines, { timeout: WAIT_TIMEOUT_MS }).toEqual(["rgb(0, 0, 0)", "rgb(0, 0, 0)"]);
    expect(await cursorOfPlan(), "the system cursor is hidden above the plan").toBe("none");
    expect(await browser().$(".statusbar-hint").getText()).toBe(CHAIN_WALLS[0]);
  });

  await step("„Einstellungen › Arbeitsumgebung“: the pointer „Mauszeiger“; the arrow above the selected wall is black as well", async () => {
    await chooseFromMenu(browser(), "Einstellungen", "Arbeitsumgebung");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$('select[aria-label="Zeiger"]').selectByVisibleText("Mauszeiger");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    const plan = await floorPlan();
    await movePointer(plan, ON_FIRST_PIECE);
    await expect.poll(arrowFill, { timeout: WAIT_TIMEOUT_MS }).toBe("#000000");
    expect(await browser().$$(".viewport-pointer-line").length, "no crosshair beside the arrow").toBe(0);
    // The selection stays through all of it.
    expect(await browser().$(".statusbar-hint").getText()).toBe(CHAIN_WALLS[0]);
  });

  await step("the tab of the floor plan closed with its ×: „Geschlossene Views“ lists it, a click opens it again with its walls", async () => {
    const closedViews = browser().$("button=Geschlossene Views");
    expect(await closedViews.isEnabled(), "nothing is closed yet").toBe(false);
    await browser().$(`button[aria-label="${PLAN_TITLE} schließen"]`).click();
    await floorPlan().waitForExist({ reverse: true });
    await expect.poll(() => closedViews.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await closedViews.click();
    const list = browser().$('[role="menu"][aria-label="Geschlossene Views"]');
    await list.waitForDisplayed();
    await list.$(`[role="menuitem"]=${PLAN_TITLE}`).click();
    await floorPlan().waitForDisplayed();
    expect(await browser().$(`button[role="tab"]=${PLAN_TITLE}`).getAttribute("aria-selected")).toBe("true");
    await expect.poll(() => closedViews.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    // The walls are all still there.
    expect(RECTANGLE_WALLS.every((wall) => existsSync(wallPath(wall)))).toBe(true);
  });

  await step("the switch „Suchen & Auswählen“ in the topbar hides the panel and shows it again, without a shortcut", async () => {
    await chooseRightTab(browser(), "Panels");
    const switchButton = panelSwitch(browser(), PANEL_SWITCH);
    expect(await switchButton.getAttribute("aria-pressed"), "the panel is there from the start").toBe("true");
    await findSelect().waitForDisplayed();
    await switchButton.click();
    await expect.poll(() => switchButton.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("false");
    await expect.poll(() => findSelect().isDisplayed(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    await switchButton.click();
    await expect.poll(() => switchButton.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("true");
    await expect.poll(() => findSelect().isDisplayed(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    // Nothing of this is an Undo Step.
    await expectHistory({ undo: "Wand anlegen", redo: null });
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

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
function floorPlan(): ChainablePromiseElement {
  return browser().$(`[role="img"][aria-label="${PLAN_TITLE}"]`);
}

/** The panel „Suchen & Auswählen“. */
function findSelect(): ChainablePromiseElement {
  return browser().$(".find-select");
}

/** The field „Methode“ of the wall tool in the infobox. */
function methodField(): ChainablePromiseElement {
  return browser().$('[role="group"][aria-label="Infobox"] select[aria-label="Methode"]');
}

/** The palette „Segment“ of the Polywand, and its entry `name`. */
function segmentPalette(): ChainablePromiseElement {
  return browser().$('[role="toolbar"][aria-label="Segment"]');
}
function segmentEntry(name: string): ChainablePromiseElement {
  return segmentPalette().$(`button=${name}`);
}

/** Chooses the tool `label` in the toolbar at the left edge of the middle. */
async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/**
 * Clicks `offset` px from the middle of `plan` with „Auswahl“ until the hint text shows
 * `entityId`, the component selected: the new scene comes from the backend a moment after a
 * change.
 */
async function selectAt(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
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
 * the coordinates in the status bar follow it (as in the demo of M3.3).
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

/** The colours of the lines of the crosshair the viewport draws, as the browser computes them. */
async function pointerLines(): Promise<string[]> {
  return browser().execute(() =>
    Array.from(document.querySelectorAll(".viewport-pointer-line")).map(
      (line) => getComputedStyle(line).backgroundColor,
    ),
  );
}

/** The fill of the arrow the viewport draws, `null` without one. */
async function arrowFill(): Promise<string | null> {
  return browser().execute(
    () => document.querySelector(".viewport-pointer-arrow path")?.getAttribute("fill") ?? null,
  );
}

/** The cursor the browser gives the canvas of the floor plan. */
async function cursorOfPlan(): Promise<string> {
  return browser().execute(() => {
    const canvas = document.querySelector('[role="img"] canvas');
    return canvas === null ? "" : getComputedStyle(canvas).cursor;
  });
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

/** The wall `entityId` is an arc of about `degrees` (either way round). */
function expectArcAngle(entityId: string, degrees: number): void {
  const arcAngle = wallRecord(entityId).placement.arcAngle ?? 0;
  expect(Math.abs(Math.abs(arcAngle) - degrees), `the arc angle of ${entityId}: ${arcAngle}`).toBeLessThan(3);
}

/** Every wall of `walls` is connected at both ends, in a ring: end to start, round. */
function expectClosedRing(walls: string[]): void {
  walls.forEach((wall, index) => {
    const next = walls[(index + 1) % walls.length]!;
    const previous = walls[(index + walls.length - 1) % walls.length]!;
    expect(wallRecord(wall).references.connections, wall).toEqual({
      start: [{ wallRef: previous, end: "end" }],
      end: [{ wallRef: next, end: "start" }],
    });
  });
}

interface WallEndRef {
  wallRef: string;
  end: "start" | "end" | "body";
}

interface WallRecord {
  references: { connections?: { start?: WallEndRef[]; end?: WallEndRef[] } };
  placement: { axis: [number, number, number][]; arcAngle?: number };
}

/** The path of the file of the wall `entityId`. */
function wallPath(entityId: string): string {
  return path.join(projectFolder, "objects", entityId, "object.json");
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

/** The axis of the wall `entityId` from its file, start and end, as points in plan. */
function axisOf(entityId: string): [number, number][] {
  return wallRecord(entityId).placement.axis.map(([x, y]) => [x, y]);
}

/** The length of the axis of the straight wall `entityId`, in metres. */
function lengthOf(entityId: string): number {
  const [start, end] = axisOf(entityId);
  return Math.hypot(end![0] - start![0], end![1] - start![1]);
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
