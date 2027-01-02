/**
 * End-to-end test of the „Fertig, wenn“ demo of M5.1 in the running desktop app (ADR 0001,
 * Seam D, #446): new project → a parapet wall 1.20 m high with a window that juts out of it at
 * the top: allowed (ADR 0018), the window is drawn whole in 3D, its settings dialog shows the
 * note „ragt aus der Wand heraus (oben)“ and the panel „Prüfung“ has no entry → two walls
 * connected in an L, a corner window (method „Eckfenster“) over their corner, one of the walls
 * made thicker: the window stays valid as it is, and the hole of its second leg goes through
 * the thicker wall → a round-arched window and a sliding door into the wall (each through the
 * fields „Form“ and „Art der Tür“, „Laufart“ of its settings dialog) in a third wall, both in
 * the floor plan and in 3D. The AI part of M5.1 runs at
 * Seam B, not here.
 *
 * What it reads outside the window it reads from the project folder (the files of the walls
 * and the openings) and from the backend of the app (`project_state`, the scenes of the floor
 * plan and the tab 3D). Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseRightTab, methodButton, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  clickPoints,
  expectHint,
  expectHistory,
  floorPlan,
  geometriesOf,
  projectState,
  readRecord,
  selectAt,
  typeOver,
  wallRecord,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M5-1";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle, y downwards, so a point (x, y) in
 * metres is at (50 x, −50 y). With „Rasterfang“ every click of the wall tool lands on the grid
 * of 0.1 m; window and door are placed where the pointer is, within a pixel.
 */
const PX_PER_METRE = 50;
function px(x: number, y: number): { x: number; y: number } {
  return { x: Math.round(x * PX_PER_METRE), y: Math.round(-y * PX_PER_METRE) };
}

// Part A: the parapet wall, 3 m from (-5, 3) to (-2, 3), 1.20 m high, and a window at -3.5 m
// with the presets (sill 0.9 m, 1.25 m high): it reaches up to 2.15 m, out of the wall at the top.
const PARAPET = { id: "wall-001", start: px(-5, 3), end: px(-2, 3), body: px(-4.5, 3.08) };
const PARAPET_HEIGHT = 1.2;
const JUTTING = { id: "window-001", at: px(-3.5, 3), exterior: px(-3.5, 2.4), inHole: px(-3.5, 2.96) };

// Part B: two walls in an L, from (0, 3) to (3, 3) and on to (3, 0.5), connected at (3, 3); the
// corner window goes into the first with its leg ending at the corner and its second leg of
// 1 m down the second, outside to the north and the east; then the second wall gets 0.36 m thick.
const L_WALLS = [
  { id: "wall-002", start: px(0, 3), end: px(3, 3) },
  { id: "wall-003", start: px(3, 3), end: px(3, 0.5), body: px(3.08, 1.5) },
] as const;
/** The sill height of the presets of „Fenster“: the bottom of the hole of a window. */
const SILL_HEIGHT = 0.9;
const CORNER = { id: "window-002", near: px(2.75, 3), exterior: px(2.5, 3.6) };
const THICKER = 0.36;

// Part C: a wall of 5 m from (-5, -2) to (0, -2) with a round-arched window at -4.2 m and a
// door at -1.8 m that becomes a sliding door into the wall: its pocket, as long as the opening
// and its overlap, runs to either side clear of the window and within the wall.
const THIRD_WALL = { id: "wall-004", start: px(-5, -2), end: px(0, -2) };
const ARCHED = { id: "window-003", at: px(-4.2, -2), exterior: px(-4.2, -2.6), inHole: px(-4.2, -2.04) };
const POCKET_DOOR = { id: "door-001", at: px(-1.8, -2), quadrant: px(-2.1, -2.6), inHole: px(-1.8, -2.04) };

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m5-1-"));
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

test("the demo of M5.1: a window jutting out of a parapet wall, drawn whole and only noted in its dialog; a corner window that follows a thicker wall; a round-arched window and a pocket door in plan and 3D", async () => {
  await step("„Neues Projekt“ and „Rasterfang“ on: every click of the wall tool lands on the grid", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
  });

  await step("„Wand“ draws a wall of 3 m, the infobox makes it a parapet of 1.20 m: the Undo Step „Einstellungen ändern“", async () => {
    const plan = await floorPlan();
    await drawWall(plan, PARAPET);
    await chooseTool("Auswahl");
    await selectAt(plan, PARAPET.body, PARAPET.id);
    const height = infoboxField("Höhe");
    await expect.poll(() => height.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe("2.80");
    await typeOver(height, "1.20");
    await browser().keys(Key.Enter);
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(wallRecord(PARAPET.id).parameters.height).toBe(PARAPET_HEIGHT);
  });

  await step("„Fenster“ sets a window into the parapet that juts out at the top: allowed, no error, no warning, and in 3D the window is whole, up to 2.15 m", async () => {
    const plan = await floorPlan();
    await chooseTool("Fenster");
    await placeOpening(plan, JUTTING, /auf die Außenseite der Wand klicken/);
    await expectHistory({ undo: "Fenster anlegen", redo: null });
    await expectCounters("0 Fehler · 0 Warnungen");

    const state = await projectState<State>();
    expect(sceneOpening(state, JUTTING.id).protrudes).toEqual(["top"]);
    // The wall ends at 1.20 m, the body of the window goes on above it.
    expect(await topOf(state, PARAPET.id)).toBeCloseTo(PARAPET_HEIGHT, 6);
    expect(await topOf(state, JUTTING.id)).toBeGreaterThan(2.1);
  });

  await step("the settings dialog of the window shows the note „ragt aus der Wand heraus (oben)“; the panel „Prüfung“ has no entry", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    const dialog = await openSettings(plan, JUTTING.inHole, JUTTING.id);
    const note = dialog.$("p.protrusion-note");
    await note.waitForDisplayed();
    expect(await note.$("span").getText()).toBe("ragt aus der Wand heraus (oben)");
    await dialog.$("button=Abbrechen").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Fenster anlegen", redo: null });

    await chooseRightTab(browser(), "Panels");
    const panel = browser().$("aside.shell-right");
    expect(await panel.$("h2=Prüfung").isDisplayed()).toBe(true);
    expect(await panel.$("p.validation-empty").getText()).toBe(
      "Keine Fehler, Warnungen oder Geometrie-Hinweise.",
    );
  });

  await step("two walls in an L, connected at their corner; „Fenster“ with the method „Eckfenster“ sets a corner window over it: its own leg ends at the corner, its second leg lies in the other wall", async () => {
    const plan = await floorPlan();
    for (const wall of L_WALLS) {
      await drawWall(plan, wall);
    }
    expect(wallRecord(L_WALLS[0].id).references.connections).toEqual({
      end: [{ wallRef: L_WALLS[1].id, end: "start" }],
    });
    expect(axisOf(L_WALLS[1].id)).toEqual([
      [3, 3],
      [3, 0.5],
    ]);

    await chooseTool("Fenster");
    await methodButton(browser(), "Eckfenster").click();
    await plan.click(CORNER.near);
    await expectHint(/Eckfenster .*: auf die Außenseite der Wand klicken\./);
    await plan.click(CORNER.exterior);
    await expectHistory({ undo: "Fenster anlegen", redo: null });
    await expectCounters("0 Fehler · 0 Warnungen");

    const window = cornerRecord();
    expect(window.parameters.corner).toMatchObject({ end: "end", legWidth: 1 });
    // The own leg, 1 m wide, from 2 to 3 m along the wall, ends at the corner.
    expect(window.parameters.opening.centerDistanceAlongHost).toBeCloseTo(2.5, 6);
    const corner = sceneOpening(await projectState<State>(), CORNER.id).corner;
    expect(corner?.partnerId).toBe(L_WALLS[1].id);
  });

  await step(`the second wall of the L made ${THICKER} m thick in the infobox: the corner window stays as it is in its file and valid, and the hole of its second leg goes through the thicker wall`, async () => {
    const plan = await floorPlan();
    const before = await projectState<State>();
    const widthBefore = await holeBottomWidth(before, L_WALLS[1].id);
    const record = JSON.stringify(cornerRecord());
    await chooseTool("Auswahl");
    await selectAt(plan, L_WALLS[1].body, L_WALLS[1].id);
    const thickness = infoboxField("Dicke");
    await expect.poll(() => thickness.getValue(), { timeout: WAIT_TIMEOUT_MS }).not.toBe("");
    await typeOver(thickness, String(THICKER));
    await browser().keys(Key.Enter);
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(wallRecord(L_WALLS[1].id).parameters.thickness).toBe(THICKER);
    await expectCounters("0 Fehler · 0 Warnungen");

    // Not set again: the file of the window is as it was; the legs stay on the axes.
    expect(JSON.stringify(cornerRecord())).toBe(record);
    const after = await projectState<State>();
    expect(sceneOpening(after, CORNER.id).corner?.legEnds).toEqual(
      sceneOpening(before, CORNER.id).corner?.legEnds,
    );
    // The hole of the second leg comes from the new thickness: at its bottom it goes across
    // the whole wall, 0.24 m before and 0.36 m after.
    expect(widthBefore).toBeCloseTo(0.24, 3);
    expect(await holeBottomWidth(after, L_WALLS[1].id)).toBeCloseTo(THICKER, 3);
  });

  await step("a third wall; „Fenster“ (method „Fenster“) sets a window into it, its settings dialog makes it round-arched: the Undo Step „Einstellungen ändern“", async () => {
    const plan = await floorPlan();
    await drawWall(plan, THIRD_WALL);
    await chooseTool("Fenster");
    await methodButton(browser(), "Fenster").click();
    await placeOpening(plan, ARCHED, /auf die Außenseite der Wand klicken/);
    await expectHistory({ undo: "Fenster anlegen", redo: null });

    await chooseTool("Auswahl");
    const dialog = await openSettings(plan, ARCHED.inHole, ARCHED.id);
    await dialog.$('select[aria-label="Form"]').selectByAttribute("value", "roundArch");
    await confirm(dialog);
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(openingRecord(THIRD_WALL.id, ARCHED.id).parameters.shape).toBe("roundArch");
  });

  await step("„Tür“ sets a door into the third wall; its settings dialog makes it a sliding door running into the wall: the Undo Step „Einstellungen ändern“", async () => {
    const plan = await floorPlan();
    await chooseTool("Tür");
    await placeOpening(plan, { at: POCKET_DOOR.at, exterior: POCKET_DOOR.quadrant }, /in den Quadranten des Aufschlags klicken/);
    await expectHistory({ undo: "Tür anlegen", redo: null });

    await chooseTool("Auswahl");
    const dialog = await openSettings(plan, POCKET_DOOR.inHole, POCKET_DOOR.id);
    await dialog.$('select[aria-label="Art der Tür"]').selectByAttribute("value", "sliding");
    const kind = dialog.$('select[aria-label="Laufart"]');
    await kind.waitForDisplayed();
    await kind.selectByAttribute("value", "pocket");
    await confirm(dialog);
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    const door = openingRecord(THIRD_WALL.id, POCKET_DOOR.id);
    expect(door.parameters.doorKind).toBe("sliding");
    expect(door.parameters.slidingKind).toBe("pocket");
    await expectCounters("0 Fehler · 0 Warnungen");
  });

  await step("the round-arched window and the pocket door are in the floor plan and in 3D; the pocket is a hollow in the wall", async () => {
    const state = await projectState<State>();
    expect(sceneOpening(state, ARCHED.id).shape).toBe("roundArch");
    const door = sceneOpening(state, POCKET_DOOR.id);
    expect(door.kind).toBe("door");
    for (const id of [ARCHED.id, POCKET_DOOR.id]) {
      expect(planPieces(state, id), `${id} in the floor plan`).toBeGreaterThan(0);
      expect((await positionsOf(state, id)).length, `${id} in 3D`).toBeGreaterThan(0);
    }
    // In plan the lines of the door run on along the wall beside the opening into its pocket.
    const along = planPoints(state, POCKET_DOOR.id).map(([x]) => x);
    expect(Math.max(...along) - Math.min(...along)).toBeGreaterThan(1.8 * door.width);
    // In 3D the pocket is cut out of the wall.
    const wall = state.allStoreysScene.meshes.filter(({ entityId }) => entityId === THIRD_WALL.id);
    const groups = (await geometriesOf(wall)).flatMap((mesh) => mesh.groups.map(({ name }) => name));
    expect(groups).toContain("pocket");
  });

  passed = true;
});

/** The parts of the project state the demo reads. */
interface State {
  scenes: {
    openings?: SceneOpening[] | null;
    outlines: { entityId: string; points: [number, number][] }[];
    lines: { entityId: string; points: [number, number][] }[];
  }[];
  allStoreysScene: {
    meshes: { entityId: string; meshKey: string }[];
  };
}

/** The parts of an opening of the scene the demo reads. */
interface SceneOpening {
  entityId: string;
  kind: string;
  width: number;
  protrudes?: string[] | null;
  shape?: string | null;
  corner?: { partnerId: string; legEnds: [number, number][] } | null;
}

/** The opening `entityId` of the scene of the Erdgeschoss. */
function sceneOpening(state: State, entityId: string): SceneOpening {
  const found = state.scenes[0]?.openings?.find((opening) => opening.entityId === entityId);
  expect(found, `${entityId} in the scene`).toBeDefined();
  return found!;
}

/** The positions of the meshes of `entityId` in the tab 3D, x, y and z one after the other. */
async function positionsOf(state: State, entityId: string): Promise<number[]> {
  const meshes = state.allStoreysScene.meshes.filter((mesh) => mesh.entityId === entityId);
  return (await geometriesOf(meshes)).flatMap((mesh) => [...mesh.positions]);
}

/** The highest z of the meshes of `entityId` in the tab 3D. */
async function topOf(state: State, entityId: string): Promise<number> {
  const positions = await positionsOf(state, entityId);
  return Math.max(...positions.filter((_, index) => index % 3 === 2));
}

/**
 * How wide across the wall `wallId` (along x, the wall runs along y) its body is at the bottom
 * of the hole of a window, at the sill height of the presets: only the faces of the hole have
 * points there.
 */
async function holeBottomWidth(state: State, wallId: string): Promise<number> {
  const positions = await positionsOf(state, wallId);
  const xs = positions.filter((_, index) => index % 3 === 0 && Math.abs(positions[index + 2]! - SILL_HEIGHT) < 0.005);
  expect(xs.length, `points of ${wallId} at ${SILL_HEIGHT} m`).toBeGreaterThan(0);
  return Math.max(...xs) - Math.min(...xs);
}

/** How many outlines and lines the floor plan of the Erdgeschoss draws for `entityId`. */
function planPieces(state: State, entityId: string): number {
  const scene = state.scenes[0]!;
  return [...scene.outlines, ...scene.lines].filter((piece) => piece.entityId === entityId).length;
}

/** The points of the lines of `entityId` in the floor plan of the Erdgeschoss. */
function planPoints(state: State, entityId: string): [number, number][] {
  return state.scenes[0]!.lines.filter((line) => line.entityId === entityId).flatMap((line) => line.points);
}

/** The parts of the file of a window or a door the demo reads. */
interface OpeningRecord {
  parameters: {
    opening: { centerDistanceAlongHost: number; width: number };
    shape?: string;
    doorKind?: string;
    slidingKind?: string;
    corner?: Record<string, unknown>;
  };
}

/** The file of the opening `entityId` in the folder of the wall `wallId`. */
function openingRecord(wallId: string, entityId: string): OpeningRecord {
  return readRecord<OpeningRecord>(path.join("objects", wallId, `${entityId}.json`));
}

/** The file of the corner window, in the folder of the first wall of the L. */
function cornerRecord(): OpeningRecord {
  return openingRecord(L_WALLS[0].id, CORNER.id);
}

/** „Wand“ with the method „Einzeln“: a wall from `start` to `end`, the Undo Step „Wand anlegen“. */
async function drawWall(
  plan: WebdriverIO.Element,
  wall: { id: string; start: { x: number; y: number }; end: { x: number; y: number } },
): Promise<void> {
  // Back to „Auswahl“ without a selection first: the infobox of the step before would move
  // the toolbar while the tool is clicked (#430).
  await browser().keys(Key.Escape);
  await browser().keys(Key.Escape);
  await browser()
    .$('[role="group"][aria-label="Infobox"]')
    .waitForDisplayed({ reverse: true, timeout: 2_000 })
    .catch(() => undefined);
  await chooseTool("Wand");
  await methodButton(browser(), "Einzeln").click();
  await clickPoints(plan, wall.start, wall.end);
  await expectHistory({ undo: "Wand anlegen", redo: null });
  await expect
    .poll(() => readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall, {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toBe(Number(wall.id.slice("wall-".length)));
}

/** With the tool of an opening on: a click at `at`, then one on the exterior side or quadrant. */
async function placeOpening(
  plan: WebdriverIO.Element,
  opening: { at: { x: number; y: number }; exterior: { x: number; y: number } },
  hint: RegExp,
): Promise<void> {
  await plan.click(opening.at);
  await expectHint(hint);
  await plan.click(opening.exterior);
}

/**
 * Selects the component `entityId` at `offset` with „Auswahl“ and opens its settings dialog
 * with a right click there › „Eigenschaften“.
 */
async function openSettings(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
  entityId: string,
): Promise<WebdriverIO.Element> {
  await selectAt(plan, offset, entityId);
  const menu = browser().$(".context-menu");
  // The infobox of the selection may still move the plan down a moment after it (#430).
  await browser().waitUntil(
    async () => {
      await plan.click({ button: "right", ...offset });
      return menu.waitForDisplayed({ timeout: 2_000 }).then(
        () => true,
        () => false,
      );
    },
    { timeoutMsg: `a right click on ${entityId} shows no context menu` },
  );
  await menu.$("button=Eigenschaften").click();
  await menu.waitForExist({ reverse: true });
  const dialog = await browser().$("dialog[open]").getElement();
  await dialog.waitForDisplayed();
  expect(await dialog.$("h3").getText()).toBe("Einstellungen");
  await dialog.$("fieldset.parameter-group:first-of-type").waitForDisplayed();
  return dialog;
}

/**
 * „OK“ in `dialog`, which then closes; if it stays open, the test fails with what it shows,
 * e.g. the core's message or a field greyed out.
 */
async function confirm(dialog: WebdriverIO.Element): Promise<void> {
  const ok = dialog.$("button=OK");
  if (!(await ok.isEnabled())) {
    const labels: string[] = [];
    for (const field of await dialog.$$("input, select").getElements()) {
      if ((await field.isDisplayed()) && (await field.getValue()) === "") {
        labels.push((await field.getAttribute("aria-label")) ?? "?");
      }
    }
    throw new Error(`„OK“ is greyed out, empty: ${labels.join(", ")}`);
  }
  await ok.click();
  try {
    await dialog.waitForExist({ reverse: true });
  } catch {
    throw new Error(`the dialog stays open: ${await dialog.getText()}`);
  }
}

/** The length field `label` of the infobox. */
function infoboxField(label: string): ChainablePromiseElement {
  return browser().$(`[role="group"][aria-label="Infobox"] input[aria-label="${label}"]`);
}

/** Waits until the counters of the status bar read `text`, e.g. „0 Fehler · 1 Warnung“. */
async function expectCounters(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-counters").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
}
