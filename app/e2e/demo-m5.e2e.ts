/**
 * End-to-end test of the „Fertig, wenn“ demo of M5 in the running desktop app (ADR 0001,
 * Seam D, #350): new project → with „Rasterfang“ a slab with „Rechteck“, selected, a cut-out
 * in it with the tool „Decke“ again, a „Teilungslinie“ across it and in each of its two slope
 * areas a „Gefälle“ of 2 % towards it → a wall with two windows and a door between them, both
 * windows given the type F01 of the standard set in the infobox → the end of the wall pulled
 * back until the second window juts out of it: the change goes through („Ecke verschieben“),
 * the window has its warning in the panel „Prüfung“ and the warning sign in the floor plan,
 * and „In Wand einpassen“ in its row shifts it back into the wall → a Model Commit, then the
 * frame depth of F01 changed in the editor „Attribute › Fenstertypen“: both windows have the
 * new depth, and `git status` shows the file of the window types and nothing else.
 *
 * What it reads outside the window it reads from the project folder (the files of the slab,
 * the wall and the windows, `git status` and `git diff`) and from the backend of the app
 * (`object_parameters`, as the infobox reads it). Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseFromMenu, chooseRightTab, commandButton, methodButton, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  expectHint,
  expectHistory,
  floorPlan,
  git,
  readRecord,
  selectAt,
  typeOver,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M5";

/** The author of the Model Commit, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };
const COMMIT_MESSAGE = "Decke, Wand mit Fenstern und Tür";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle, y downwards, so a point (x, y) in
 * metres is at (50 x, −50 y). With „Rasterfang“ every click lands on the grid of 0.1 m, so
 * the slab and the wall lie exactly where the comments say.
 */
const PX_PER_METRE = 50;
function px(x: number, y: number): { x: number; y: number } {
  return { x: Math.round(x * PX_PER_METRE), y: Math.round(-y * PX_PER_METRE) };
}

// Part A: the slab, 4 × 3 m from (-5, 1) to (-1, 4), a cut-out of 0.6 × 0.6 m left of its
// middle, a slope divider across its middle at x = -3, and in each half a slope of 2 % from
// 1.5 m away towards the divider: both halves fall 0.03 m to it and meet there.
const SLAB_ID = "slab-001";
const SLAB_CORNERS = [px(-5, 1), px(-1, 4)] as const;
const CUTOUT_CORNERS = [px(-4.6, 3), px(-4, 3.6)] as const;
const IN_SLAB = px(-2, 2.5);
const DIVIDER = [px(-3, 1), px(-3, 4)] as const;
const SLOPES = [
  { start: px(-4.5, 1.8), towards: px(-3.8, 1.8) },
  { start: px(-1.5, 1.8), towards: px(-2.2, 1.8) },
] as const;
const SLOPE = "2";

// Part B: the wall, 6 m from (-2, -2) to (4, -2), a window at -0.5, a door at 1 and a window at
// 3 m along it (1 m wide each); its end pulled back to (3.2, -2), so that the second window,
// out to 3.5 m, juts out by 0.3 m.
const WALL_ID = "wall-001";
const WALL = { start: px(-2, -2), end: px(4, -2) };
const WINDOWS = [
  { id: "window-001", at: px(-0.5, -2), exterior: px(-0.5, -2.6), inHole: px(-0.5, -2.04) },
  { id: "window-002", at: px(3, -2), exterior: px(3, -2.6), inHole: px(3, -2.04) },
] as const;
const DOOR = { id: "door-001", at: px(1, -2), quadrant: px(0.8, -2.6) };
const ON_WALL = px(2, -2.08);
const NEW_END = px(3.2, -2);
const SHORTER_LENGTH = 5.2;
const WINDOW_WIDTH = 1;

// Part C: the window type F01 of the standard set of a new project (#346).
const WINDOW_TYPE = "window-type-001";
const WINDOW_TYPE_CODE = "F01";
const FRAME_DEPTH = "0.1";
const WINDOW_TYPES_FILE = "cad/window-types.json";

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m5-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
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

test("the demo of M5: a slab with a cut-out and two slope areas; a wall with two windows of type F01 and a door, shortened until a window juts out, which warns and is fitted back; a change of F01 changes both windows and only the file of the window types", async () => {
  await step("„Neues Projekt“ and „Rasterfang“ on: every click lands on the grid", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
  });

  await step("„Decke“ with „Rechteck“: two corners make a slab of 4 × 3 m, the Undo Step „Decke anlegen“", async () => {
    await chooseTool("Decke");
    await methodButton(browser(), "Rechteck").click();
    const plan = await floorPlan();
    await plan.click(SLAB_CORNERS[0]);
    await plan.click(SLAB_CORNERS[1]);
    await expectHistory({ undo: "Decke anlegen", redo: null });
    expect(corners(slabRecord().placement.outline)).toEqual([
      [-5, 1],
      [-1, 1],
      [-1, 4],
      [-5, 4],
    ]);
  });

  await step("the slab selected with „Auswahl“, „Decke“ with „Rechteck“ again makes a cut-out in it, the Undo Step „Aussparung anlegen“", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    await selectAt(plan, IN_SLAB, SLAB_ID);
    await chooseTool("Decke");
    await methodButton(browser(), "Rechteck").click();
    await plan.click(CUTOUT_CORNERS[0]);
    await plan.click(CUTOUT_CORNERS[1]);
    await expectHistory({ undo: "Aussparung anlegen", redo: null });
    const slab = slabRecord();
    expect(slab.placement.cutouts?.map(corners)).toEqual([
      [
        [-4.6, 3],
        [-4, 3],
        [-4, 3.6],
        [-4.6, 3.6],
      ],
    ]);
    expect(readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.slab).toBe(1);
  });

  await step("„Teilungslinie“ from the Pet Palette of the slab: two clicks on its edges divide it at x = -3 m, the Undo Step „Teilungslinie setzen“", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    await openPetPalette(plan, IN_SLAB, SLAB_ID);
    await petPalette().$('button[aria-label="Teilungslinie"]').click();
    await expectHint("Anfang der Teilungslinie klicken, Escape bricht ab.");
    await plan.click(DIVIDER[0]);
    await expectHint("Ende der Teilungslinie klicken, Escape bricht ab.");
    await plan.click(DIVIDER[1]);
    await expectHistory({ undo: "Teilungslinie setzen", redo: null });
    expect(slabRecord().parameters.slopeDividers).toEqual([{ from: [-3, 1], to: [-3, 4] }]);
  });

  await step("„Gefälle“ from the Pet Palette in each slope area, 2 % towards the divider: two arrows, the halves meet at it", async () => {
    const plan = await floorPlan();
    for (const slope of SLOPES) {
      await openPetPalette(plan, IN_SLAB, SLAB_ID);
      await petPalette().$('button[aria-label="Gefälle"]').click();
      await expectHint("Startpunkt des Gefälles klicken, Escape bricht ab.");
      await plan.click(slope.start);
      await expectHint("Richtung des Gefälles klicken, Escape bricht ab.");
      await plan.click(slope.towards);
      const field = trackerField("Gefälle");
      await field.waitForDisplayed();
      await typeOver(field, SLOPE);
      await browser().keys("Enter");
      await expectHistory({ undo: "Gefälle setzen", redo: null });
      await field.waitForExist({ reverse: true });
    }
    expect(slabRecord().parameters.slopes).toEqual([
      { start: [-4.5, 1.8], direction: [1, 0], slope: 0.02 },
      { start: [-1.5, 1.8], direction: [-1, 0], slope: 0.02 },
    ]);
    // The halves meet at the divider: no error, no warning.
    await expectCounters("0 Fehler · 0 Warnungen");
  });

  await step("„Wand“ draws a wall of 6 m; „Fenster“ sets two windows into it and „Tür“ a door between them", async () => {
    const plan = await floorPlan();
    await chooseTool("Wand");
    await methodButton(browser(), "Einzeln").click();
    await plan.click(WALL.start);
    await plan.click(WALL.end);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    expect(axisOf(WALL_ID)).toEqual([
      [-2, -2],
      [4, -2],
    ]);

    await chooseTool("Fenster");
    for (const window of WINDOWS) {
      await plan.click(window.at);
      await expectHint(/auf die Außenseite der Wand klicken/);
      await plan.click(window.exterior);
      await expectHistory({ undo: "Fenster anlegen", redo: null });
    }
    await chooseTool("Tür");
    await plan.click(DOOR.at);
    await expectHint(/in den Quadranten des Aufschlags klicken/);
    await plan.click(DOOR.quadrant);
    await expectHistory({ undo: "Tür anlegen", redo: null });

    // The tools of openings place them where the pointer is, within a pixel.
    expectNear(centreOf(WINDOWS[0].id), 1.5);
    expectNear(centreOf(DOOR.id), 3);
    expectNear(centreOf(WINDOWS[1].id), 5);
    expect(openingRecord(WINDOWS[1].id).parameters.opening.width).toBe(WINDOW_WIDTH);
    await expectCounters("0 Fehler · 0 Warnungen");
  });

  await step(`both windows get the type ${WINDOW_TYPE_CODE} in the infobox, the Undo Step „Einstellungen ändern“`, async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    for (const window of WINDOWS) {
      await selectAt(plan, window.inHole, window.id);
      const choice = infobox().$('select[aria-label="Typ"]');
      await choice.waitForDisplayed();
      await choice.selectByAttribute("value", WINDOW_TYPE);
      // The Undo Step of the second window has the same title as the first: the file tells.
      await expect
        .poll(() => openingRecord(window.id).references?.typeRef, { timeout: WAIT_TIMEOUT_MS })
        .toBe(WINDOW_TYPE);
      await expectHistory({ undo: "Einstellungen ändern", redo: null });
    }
  });

  await step("the end of the wall pulled back from 6 to 5.2 m: the change goes through, the second window juts out and has a warning in „Prüfung“ and a warning sign in the plan", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_WALL, WALL_ID);
    await plan.click(WALL.end);
    await expectHint("Neues Ende klicken, Escape bricht ab.");
    await plan.click(NEW_END);
    await expectHistory({ undo: "Ecke verschieben", redo: null });
    // The start stays; the new end snaps onto the axis rather than the grid, within a pixel
    // of the click.
    const [start, end] = axisOf(WALL_ID);
    expect(start).toEqual([-2, -2]);
    expect(end![1]).toBeCloseTo(-2, 9);
    expectNear(end![0], -2 + SHORTER_LENGTH);
    // The window stays where it was, its right edge 0.3 m beyond the new end.
    expectNear(centreOf(WINDOWS[1].id), 5);

    await expectCounters("0 Fehler · 1 Warnung");
    await chooseRightTab(browser(), "Panels");
    const row = validationRow(WINDOWS[1].id);
    await row.waitForDisplayed();
    expect(await row.$("td.validation-level").getText()).toBe("Warnung");
    expect(await validationIds()).toEqual([WINDOWS[1].id]);
    const sign = warningSign(WINDOWS[1].id);
    await sign.waitForDisplayed();
    expect(await sign.getText()).toBe("\u26A0");
    expect(await browser().$$(".viewport-warning-sign").length, "warning signs in the plan").toBe(1);
  });

  await step("„In Wand einpassen“ in the row of the window shifts it back into the wall: the row and the warning sign go, the Undo Step „In Wand einpassen“", async () => {
    await validationRow(WINDOWS[1].id).$("button=In Wand einpassen").click();
    await expectHistory({ undo: "In Wand einpassen", redo: null });
    await expectCounters("0 Fehler · 0 Warnungen");
    expect(await validationIds()).toEqual([]);
    await warningSign(WINDOWS[1].id).waitForExist({ reverse: true });
    // Its right edge at the new end of the wall.
    const [[startX], [endX]] = axisOf(WALL_ID);
    expect(centreOf(WINDOWS[1].id)).toBeCloseTo(endX! - startX! - WINDOW_WIDTH / 2, 6);
    expectNear(centreOf(WINDOWS[0].id), 1.5);
  });

  await step("„Model Commit“ records the project: `git status` shows nothing to commit", async () => {
    await commandButton(browser(), "Model Commit").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("input").setValue(COMMIT_MESSAGE);
    await dialog.$("button=Commit").click();
    await browser().$(`div.toast=Model Commit „${COMMIT_MESSAGE}“ erstellt.`).waitForDisplayed();
    await dialog.waitForExist({ reverse: true });
    expect(git("status", "--porcelain")).toBe("");
  });

  await step(`„Attribute › Fenstertypen“: a new frame depth of ${WINDOW_TYPE_CODE} changes both windows, and \`git status\` and \`git diff\` show only the file of the window types`, async () => {
    const before = await Promise.all(WINDOWS.map(({ id }) => frameDepthOf(id)));
    expect(before[0]).not.toBe(Number(FRAME_DEPTH));
    expect(before[1]).toBe(before[0]);

    await chooseFromMenu(browser(), "Attribute", "Fenstertypen");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$(`[role="option"]*=${WINDOW_TYPE_CODE}`).click();
    const depth = dialog.$('input[aria-label="Rahmentiefe (m)"]');
    await depth.waitForDisplayed();
    await typeOver(depth, FRAME_DEPTH);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    await expect
      .poll(() => Promise.all(WINDOWS.map(({ id }) => frameDepthOf(id))), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([Number(FRAME_DEPTH), Number(FRAME_DEPTH)]);
    expect(git("status", "--porcelain").trimEnd().split("\n")).toEqual([` M ${WINDOW_TYPES_FILE}`]);
    expect(git("diff", "--name-only").trimEnd().split("\n")).toEqual([WINDOW_TYPES_FILE]);
    // The windows keep their own files as they were: only the reference to the type.
    for (const { id } of WINDOWS) {
      expect(openingRecord(id).references?.typeRef).toBe(WINDOW_TYPE);
    }
  });

  passed = true;
});

/** A point of the outline of a slab in its file. */
interface OutlinePoint {
  point: [number, number];
  bulge?: number;
}

/** The parts of the `object.json` of a slab the demo reads. */
interface SlabRecord {
  placement: { outline: OutlinePoint[]; cutouts?: OutlinePoint[][] };
  parameters: { slopes?: unknown[]; slopeDividers?: unknown[] };
}

/** The file of the slab. */
function slabRecord(): SlabRecord {
  return readRecord<SlabRecord>(path.join("objects", SLAB_ID, "object.json"));
}

/** The corners of a ring of a slab, straight edges only. */
function corners(ring: readonly OutlinePoint[]): [number, number][] {
  for (const { bulge } of ring) {
    expect(bulge ?? 0, "a straight edge").toBe(0);
  }
  return ring.map(({ point }) => point);
}

/** The parts of the file of a window or a door the demo reads. */
interface OpeningRecord {
  references?: { typeRef?: string };
  parameters: { opening: { centerDistanceAlongHost: number; width: number } };
}

/** The file of the opening `entityId` in the folder of the wall. */
function openingRecord(entityId: string): OpeningRecord {
  return readRecord<OpeningRecord>(path.join("objects", WALL_ID, `${entityId}.json`));
}

/** The distance of the centre of the opening `entityId` from the start of the wall, in metres. */
function centreOf(entityId: string): number {
  return openingRecord(entityId).parameters.opening.centerDistanceAlongHost;
}

/** Checks that `metres` is within a pixel of the floor plan of `expected`. */
function expectNear(metres: number, expected: number): void {
  expect(Math.abs(metres - expected), `${metres} m, expected ${expected} m`).toBeLessThanOrEqual(1 / PX_PER_METRE);
}

/** The infobox in the topbar. */
function infobox(): ChainablePromiseElement {
  return browser().$('[role="group"][aria-label="Infobox"]');
}

/** The Pet Palette of the selected component. */
function petPalette(): ChainablePromiseElement {
  return browser().$('[role="toolbar"][aria-label="Pet Palette"]');
}

/**
 * Selects the component `entityId` at `offset` with „Auswahl“, unless it is, and opens the
 * Pet Palette on its body with a second click there.
 */
async function openPetPalette(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
  entityId: string,
): Promise<void> {
  if ((await browser().$(".statusbar-hint").getText()) !== entityId) {
    await selectAt(plan, offset, entityId);
  }
  await plan.click(offset);
  await petPalette().waitForDisplayed();
}

/** The field `name` of the tracker at the pointer. */
function trackerField(name: string): ChainablePromiseElement {
  return browser().$(`.pointer-input input[aria-label="${name}"]`);
}

/** Waits until the counters of the status bar read `text`, e.g. „0 Fehler · 1 Warnung“. */
async function expectCounters(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-counters").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
}

/** The row of the panel „Prüfung“ that names `entityId`. */
function validationRow(entityId: string): ChainablePromiseElement {
  return browser().$(
    `//table[contains(@class, "validation-table")]/tbody/tr[td[contains(@class, "validation-id")] = "${entityId}"]`,
  );
}

/** The IDs the rows of the panel „Prüfung“ name, empty when it has none. */
async function validationIds(): Promise<string[]> {
  return browser().$$(".validation-table tbody td.validation-id").map((cell) => cell.getText());
}

/** The warning sign of the opening `entityId` in the floor plan, its text the tooltip. */
function warningSign(entityId: string): ChainablePromiseElement {
  return browser().$(`.viewport-warning-sign[title="${entityId} passt nicht in die Wand"]`);
}

/**
 * The frame depth of the window `entityId` as the backend of the app gives it to the infobox
 * and the settings dialog: the operation `object_parameters` behind
 * `BackendClient.objectParameters`, called in the window of the app.
 */
async function frameDepthOf(entityId: string): Promise<unknown> {
  const parameters = (await browser().execute((id) => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
    }).__TAURI_INTERNALS__;
    return internals.invoke("object_parameters", { entityIds: [id] });
  }, entityId)) as { key: string; value: unknown }[];
  return parameters.find(({ key }) => key === "frame.depth")?.value;
}
