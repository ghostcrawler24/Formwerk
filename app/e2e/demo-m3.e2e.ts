/**
 * End-to-end test of the „Fertig, wenn“ demo of M3 in the running desktop app (ADR 0001,
 * Seam D): new project → a double click on „Wand“ opens the Werkzeug-Voreinstellungen,
 * there the Assembly „Außenwand verputzt“ and the Reference Side „Schicht“ (layer boundary
 * 2) → two walls drawn to an L corner, the second snapping to the end of the first → in the
 * settings dialog of the first wall the layer boundary 1: its axis moves across to the new
 * reference line, the body stays, and the L corner stays, the start of the second wall
 * following along its axis to the new corner of the reference lines → the tab 3D.
 *
 * Outside the app it reads the `object.json` of both walls (`assemblyRef`, `referenceSide`
 * `layer`, `referenceLayerBoundary`, `connections`, `layerRef`). What the floor plan and the
 * 3D tab are given it reads from the backend of the app, the operation `project_state`
 * that the UI calls through `BackendClient`: the cut polygons of the floor plan, one per
 * layer of each wall, which together fill the L of both bodies exactly, with the corner
 * cut (no overlap, no gap); and one mesh per layer of each wall for the 3D tab, which it
 * opens. Each step fails the test if it does not work.
 *
 * Both double clicks (on „Wand“ and on the wall not yet selected) fill the infobox with
 * their first click. The topbar keeps its height meanwhile (#133): the test checks that the
 * toolbar and the floor plan stay where they were, and that in the window of 1280 × 800 px
 * the commands and the panel toggles stand in one row above the infobox.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demos of M1 and M2, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

/** An element, found or still being looked up. */
type AnyElement = ChainablePromiseElement | WebdriverIO.Element;

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { step } from "./step";
import { commandButton, panelSwitch, titleBar, toolButton, type ToolName } from "./shellButtons";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3";

/** The wall drawn first, along x; its layer boundary is changed. */
const FIRST_WALL = "wall-001";
/** The wall drawn second, from the end of the first along y. */
const SECOND_WALL = "wall-002";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demos of M1 and M2). The first wall goes from x = -2 m to x = 2 m along y = 0. The
 * second starts 3 px right of and 2 px above its end, which it snaps to (Fang, 10 px), and
 * goes 3 m up, to x = 2 m, y = 3 m: an L, turning left.
 */
const FIRST_START = { x: -100, y: 0 };
const FIRST_END = { x: 100, y: 0 };
const SECOND_START = { x: 103, y: -2 };
const SECOND_END = { x: 100, y: -150 };

/**
 * The Assembly „Außenwand verputzt“ of the standard set, from the left face: Putz 0.015 m,
 * Mauerwerk 0.175 m, Dämmung 0.16 m, Putz 0.01 m, 0.36 m in all. Layer boundary 2 puts the
 * axis 0.19 m from the left face, boundary 1 0.015 m.
 */
const ASSEMBLY_NAME = "Außenwand verputzt";
const LAYER_COUNT = 4;
const PRESET_BOUNDARY = "2";
const CHANGED_BOUNDARY = "1";

/**
 * The bodies of the two walls, which stay where they are whatever the layer boundary: the
 * left faces (inside the L) at y = 0.19 m and x = 1.81 m, the right faces at y = -0.17 m
 * and x = 2.17 m. Cut in the corner, the cut areas of both walls fill the L between them:
 * from x = -2 m to the outer corner (2.17, -0.17) and up to y = 3 m, with the inner corner
 * at (1.81, 0.19).
 */
const OUTER_CORNER: [number, number] = [2.17, -0.17];
const INNER_CORNER: [number, number] = [1.81, 0.19];
const L_AREA = 4.17 * 0.36 + 0.36 * 2.81;

/**
 * After the new layer boundary of the first wall its axis lies at y = 0.175 m, and so does
 * the start of the second wall, the corner of both reference lines.
 */
const MOVED_AXIS_Y = 0.175;

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

/**
 * Where the first click lands relative to x = -2 m, y = 0: the middle of the plan lies at
 * the project origin only to a fraction of a pixel. The expected points are moved by it.
 */
let origin: Point = [0, 0];

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-"));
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

test("the demo of M3: a wall of the Assembly „Außenwand verputzt“ with the Reference Side „Schicht“ from the Werkzeug-Voreinstellungen, two of them in an L corner, a new layer boundary in the settings dialog, the corner cut layer by layer in the floor plan and one mesh per layer in 3D", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain("Grundriss Erdgeschoss");
    await floorPlan().waitForDisplayed();
  });

  await step("the topbar of the window of 1280 × 800 px: the commands and the panel toggles in one row, the empty infobox below", async () => {
    await expectTopbarInOneRow();
  });

  await step("a double click on „Wand“ opens the Werkzeug-Voreinstellungen, the toolbar and the plan staying where they are while the infobox fills; the Assembly „Außenwand verputzt“ and the Reference Side „Schicht“ with layer boundary 2, OK", async () => {
    const before = await layout();
    await toolButton(browser(), "Wand").doubleClick();
    const dialog = await openDialog("Werkzeug-Voreinstellungen");
    await infoboxField("Höhe").waitForExist();
    expect(await layout()).toEqual(before);
    await choose(dialog, "Dicke oder Aufbau", "assembly");
    await chooseText(dialog, "Aufbau", ASSEMBLY_NAME);
    await choose(dialog, "Bezugsseite", "layer");
    await typeOver(dialog.$('input[aria-label="Schichtgrenze"]'), PRESET_BOUNDARY);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    // Saving presets is no change of the project.
    await expectHistory({ undo: null, redo: null });
    expect(await toolButton(browser(), "Wand").getAttribute("aria-pressed")).toBe("true");
    await expectHint(`Wand: Aufbau ${ASSEMBLY_NAME} · Höhe 2.80 m. Anfangspunkt klicken.`);
  });

  await step("the wall tool draws two walls to an L corner, the second snapping to the end of the first and connected there", async () => {
    const plan = await floorPlan();
    await plan.click(FIRST_START);
    await plan.click(FIRST_END);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await plan.click(SECOND_START);
    await plan.click(SECOND_END);
    await expect
      .poll(() => readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall, {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe(2);
    await chooseTool("Auswahl");

    const first = wallRecord(FIRST_WALL);
    const second = wallRecord(SECOND_WALL);
    // The middle of the plan lies within a pixel (0.02 m) of the project origin; from here
    // on every expected point is moved by where the first click landed.
    const [startX, startY] = first.placement.axis[0]!;
    origin = [startX + 2, startY];
    expect(Math.hypot(...origin), `the first wall starts at ${startX}, ${startY}`).toBeLessThan(0.02);
    expectAxisCloseTo(first.placement.axis, [[-2, 0], [2, 0]]);
    // Snapped: exactly the end of the first wall, not 3 px right of and 2 px above it.
    expectAxisCloseTo(second.placement.axis, [[2, 0], [2, 3]]);
    for (const wall of [first, second]) {
      expectLayerWall(wall, Number(PRESET_BOUNDARY));
    }
    expectLConnections();
  });

  await step("the settings dialog of the first wall, opened with a double click on it, gives it layer boundary 1: its axis moves across, the body stays, the L corner stays and the second wall follows along its axis", async () => {
    const plan = await floorPlan();
    // On the body 0.1 m right of the axis, beside its reference line (±3 px). Not selected
    // before: the first click selects it and fills the infobox, the plan stays put.
    await infoboxField("Höhe").waitForExist({ reverse: true });
    const before = await layout();
    await doubleClick(plan, { x: -50, y: 5 });
    const dialog = await openDialog("Einstellungen");
    await infoboxField("Höhe").waitForExist();
    expect(await layout()).toEqual(before);
    const boundary = dialog.$('input[aria-label="Schichtgrenze"]');
    expect(await boundary.getValue()).toBe(PRESET_BOUNDARY);
    expect(await dialog.$('select[aria-label="Bezugsseite"]').getValue()).toBe("layer");
    await typeOver(boundary, CHANGED_BOUNDARY);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });

    const first = wallRecord(FIRST_WALL);
    expectLayerWall(first, Number(CHANGED_BOUNDARY));
    expectAxisCloseTo(first.placement.axis, [[-2, MOVED_AXIS_Y], [2, MOVED_AXIS_Y]]);
    // The corner stays: the start of the second wall went along its axis to the new
    // reference line of the first, its end stayed.
    expectAxisCloseTo(wallRecord(SECOND_WALL).placement.axis, [[2, MOVED_AXIS_Y], [2, 3]]);
    expectLConnections();
  });

  await step("the floor plan gets one cut polygon per layer of each wall, which fill the L with the corner cut", async () => {
    await floorPlan().waitForDisplayed();
    const scene = (await projectState()).scenes[0]!;
    for (const wall of [FIRST_WALL, SECOND_WALL]) {
      const polygons = scene.cutPolygons.filter((polygon) => polygon.entityId === wall);
      expect(
        polygons.map((polygon) => polygon.layers),
        `the layers of the cut polygons of ${wall}`,
      ).toEqual([[0], [1], [2], [3]]);
    }
    const all = scene.cutPolygons.filter((polygon) =>
      [FIRST_WALL, SECOND_WALL].includes(polygon.entityId),
    );
    // Together exactly the L: corners square to each other would overlap in the corner and
    // leave it open at the outside, 0.0072 m² more.
    const area = all.reduce((sum, polygon) => sum + polygonArea(polygon.points), 0);
    expect(area, "the area of all cut polygons").toBeCloseTo(L_AREA, 5);
    const points = all.flatMap((polygon) => polygon.points);
    for (const [cornerX, cornerY] of [OUTER_CORNER, INNER_CORNER]) {
      const corner = [cornerX + origin[0], cornerY + origin[1]];
      expect(
        points.some(([x, y]) => Math.hypot(x - corner[0]!, y - corner[1]!) < 1e-6),
        `a cut polygon has the corner ${JSON.stringify(corner)}`,
      ).toBe(true);
    }
  });

  await step("the tab 3D shows one mesh per layer of each wall, each with the Surface of its Building Material", async () => {
    const tab = browser().$("button.shell-tab=3D");
    await tab.click();
    expect(await tab.getAttribute("aria-selected")).toBe("true");
    const view = browser().$('[role="img"][aria-label="3D"]');
    await view.waitForDisplayed();
    expect(await view.$("canvas").isExisting()).toBe(true);
    const meshes = (await projectState()).allStoreysScene.meshes;
    for (const wall of [FIRST_WALL, SECOND_WALL]) {
      const layers = meshes.filter((mesh) => mesh.entityId === wall);
      expect(
        layers.map((mesh) => mesh.layerIndex),
        `the layers of the meshes of ${wall}`,
      ).toEqual([0, 1, 2, 3]);
      for (const mesh of layers) {
        expect(mesh.indices.length, `the triangles of layer ${mesh.layerIndex} of ${wall}`).toBeGreaterThan(0);
        expect(mesh.surfaceId, `the Surface of layer ${mesh.layerIndex} of ${wall}`).not.toBeNull();
      }
      // Putz outside and inside, Mauerwerk and Dämmung between.
      const surfaces = layers.map((mesh) => mesh.surfaceId);
      expect(surfaces[0]).toBe(surfaces[3]);
      expect(new Set(surfaces).size).toBe(3);
    }
  });

  await step("the files: both walls with the Assembly, the Reference Side „Schicht“, their layer boundaries, the Layer „Wand“ and connected in the corner", () => {
    expectLayerWall(wallRecord(FIRST_WALL), Number(CHANGED_BOUNDARY));
    expectLayerWall(wallRecord(SECOND_WALL), Number(PRESET_BOUNDARY));
    expectLConnections();
    return Promise.resolve();
  });

  passed = true;
});

/** The window of the app. */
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

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
function floorPlan(): ChainablePromiseElement {
  return browser().$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
}

async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/** The open dialog titled `title`, once its fields are there. */
async function openDialog(title: string): Promise<WebdriverIO.Element> {
  const dialog = browser().$("dialog[open]");
  await dialog.waitForDisplayed();
  expect(await dialog.$("h3").getText()).toBe(title);
  await dialog.$('input[aria-label^="Höhe"]').waitForDisplayed();
  return dialog;
}

/** Chooses the option with the value `value` in the list `label` of `dialog`. */
async function choose(dialog: AnyElement, label: string, value: string): Promise<void> {
  const field = dialog.$(`select[aria-label="${label}"]`);
  await field.selectByAttribute("value", value);
  expect(await field.getValue()).toBe(value);
}

/** Chooses the option named `text` in the list `label` of `dialog`. */
async function chooseText(dialog: AnyElement, label: string, text: string): Promise<void> {
  const field = dialog.$(`select[aria-label="${label}"]`);
  await field.selectByVisibleText(text);
  expect(await field.$("option:checked").getText()).toBe(text);
}

/**
 * Replaces the text of `field` with `text`, typed as a user does (as in the demo of M2).
 */
async function typeOver(field: ChainablePromiseElement,text: string): Promise<void> {
  await field.click();
  await browser().keys([Key.Ctrl, "a"]);
  await browser().keys(text);
  expect(await field.getValue()).toBe(text);
}

/** The length field `label` of the infobox. */
function infoboxField(label: string): ChainablePromiseElement {
  return browser().$(`[role="group"][aria-label="Infobox"] input[aria-label="${label}"]`);
}

type Box = { x: number; y: number; width: number; height: number };

async function box(element: AnyElement): Promise<Box> {
  const found = await element.getElement();
  const { x, y } = await found.getLocation();
  const { width, height } = await found.getSize();
  return { x, y, width, height };
}

/** Where the toolbar and the floor plan stand and how high the topbar is, in px. */
async function layout(): Promise<{ topbar: number; tool: Box; plan: Box }> {
  return {
    topbar: (await box(browser().$("header.shell-topbar"))).height,
    tool: await box(toolButton(browser(), "Wand")),
    plan: await box(floorPlan()),
  };
}

/**
 * The topbar in one row of 44 px below the title bar (#206): the menus and the window
 * buttons stand in the title bar, the commands and the panel toggles in the row below it,
 * the infobox right below that.
 */
async function expectTopbarInOneRow(): Promise<void> {
  const header = browser().$("header.shell-topbar");
  const bar = await box(titleBar(browser()));
  for (const selector of [
    "button=Projekt",
    "button=Einstellungen",
    'button[aria-label="Schließen"]',
  ]) {
    const { y, height } = await box(titleBar(browser()).$(selector));
    expect(y + height / 2, `${selector} in the title bar`).toBeLessThan(bar.y + bar.height);
  }
  const top = bar.y + bar.height;
  for (const selector of [
    'button[aria-label="Rückgängig"]',
    'button[aria-label="Model Commit"]',
    'button[aria-label="Bezugsseite"]',
  ]) {
    const { y, height } = await box(header.$(selector));
    expect(y + height / 2 - top, `${selector} in the first row`).toBeLessThan(44);
  }
  // The switches of the panels stand in the title bar (#235).
  for (const name of ["Linkes Panel", "Ebenen", "Suchen & Auswählen", "Bauteile", "KI", "Rechtes Panel"]) {
    const { y, height } = await box(panelSwitch(browser(), name));
    expect(y + height / 2, `${name} in the title bar`).toBeLessThan(bar.y + bar.height);
  }
  const infobox = await box(header.$('[role="group"][aria-label="Infobox"]'));
  expect(infobox.y - top).toBeGreaterThanOrEqual(44);
}

/** A double click into `plan`, `offset` px from its middle. */
async function doubleClick(plan: AnyElement, offset: { x: number; y: number }): Promise<void> {
  const element = await plan.getElement();
  await browser()
    .action("pointer")
    .move({ origin: element, x: offset.x, y: offset.y })
    .down()
    .up()
    .pause(50)
    .down()
    .up()
    .perform();
}

async function expectHint(text: string): Promise<void> {
  await expect
    .poll(() => browser().$(".statusbar-hint").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(text);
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

type Point = [number, number];

interface CutPolygon {
  entityId: string;
  layers: number[];
  points: Point[];
}

interface Mesh {
  entityId: string;
  layerIndex: number;
  indices: number[];
  surfaceId: string | null;
}

/** The parts of `ProjectState` this test reads. */
interface ProjectState {
  scenes: { cutPolygons: CutPolygon[] }[];
  allStoreysScene: { meshes: Mesh[] };
}

/**
 * The state of the open project as the backend of the app gives it to the UI, which shows
 * its scenes in the floor plan and the tab 3D: the operation `project_state` behind
 * `BackendClient.projectState`, called in the window of the app.
 */
async function projectState(): Promise<ProjectState> {
  return browser().execute(() => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> };
    }).__TAURI_INTERNALS__;
    return internals.invoke("project_state");
  }) as Promise<ProjectState>;
}

/** The area of the closed polygon `points` (shoelace). */
function polygonArea(points: readonly Point[]): number {
  let twice = 0;
  points.forEach(([x, y], index) => {
    const [nextX, nextY] = points[(index + 1) % points.length]!;
    twice += x * nextY - nextX * y;
  });
  return Math.abs(twice) / 2;
}

interface WallEndRef {
  wallRef: string;
  end: "start" | "end";
}

interface WallRecord {
  layerRef?: string;
  references: { connections?: { start?: WallEndRef[]; end?: WallEndRef[] } };
  placement: { axis: [number, number, number][] };
  parameters: Record<string, unknown>;
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

interface CadFile {
  entries: { id: string; name: string }[];
}

/** The ID of the entry named `name` in the CAD Attribute file `file` under `cad/`. */
function cadId(file: string, name: string): string {
  const entry = readRecord<CadFile>(path.join("cad", file)).entries.find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/${file} has no entry „${name}“`);
  }
  return entry.id;
}

/**
 * `wall` has the Assembly „Außenwand verputzt“, the Reference Side „Schicht“ with the layer
 * boundary `boundary`, no thickness of its own, and the Layer „Wand“.
 */
function expectLayerWall(wall: WallRecord, boundary: number): void {
  expect(wall.parameters).toMatchObject({
    assemblyRef: cadId("assemblies.json", ASSEMBLY_NAME),
    referenceSide: "layer",
    referenceLayerBoundary: boundary,
  });
  expect(wall.parameters.thickness).toBeUndefined();
  expect(boundary).toBeLessThan(LAYER_COUNT);
  expect(wall.layerRef).toBe(cadId("layers.json", "Wand"));
}

/** The end of the first wall and the start of the second are connected, in both files, and nothing else. */
function expectLConnections(): void {
  expect(wallRecord(FIRST_WALL).references.connections).toEqual({
    end: [{ wallRef: SECOND_WALL, end: "start" }],
  });
  expect(wallRecord(SECOND_WALL).references.connections).toEqual({
    start: [{ wallRef: FIRST_WALL, end: "end" }],
  });
}

/**
 * x and y of each point of `axis` equal those of `expected`, moved by {@link origin}, to 6
 * decimals.
 */
function expectAxisCloseTo(axis: [number, number, number][], expected: Point[]): void {
  expect(axis).toHaveLength(2);
  axis.forEach((point, index) =>
    point.slice(0, 2).forEach((coordinate, axisIndex) =>
      expect(coordinate, `point ${index}, coordinate ${axisIndex} of ${JSON.stringify(axis)}`).toBeCloseTo(
        expected[index]![axisIndex]! + origin[axisIndex]!,
        6,
      ),
    ),
  );
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
