/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.4 in the running desktop app (ADR 0001,
 * Seam D, #190): new project → walls of the Building Material „Beton“ from the
 * Werkzeug-Voreinstellungen → in the Layer editor the Layers „Bestand“ and „Ausbau“ → in
 * the panel „Ebenen“ the Verschneidungsgruppe 0 for „Ausbau“ → two walls connected in an L
 * corner, cut in the floor plan, and a third wall apart → the third wall on „Bestand“, the
 * lock of „Bestand“ in the panel „Ebenen“: a click on the wall and Strg+A do not select it →
 * the second wall of the L on „Ausbau“: the corner is no longer cut, the walls stay
 * connected → Model Commit → in the settings dialog of the first wall „Seiten einzeln“
 * (#196) and the Surface „Holz“ outside („Außen“), inside („Innen“) the Surface of its Building Material: the tab 3D shows
 * it, and `git diff` in the project folder shows under `sideSurfaces` only the line of that
 * side.
 *
 * Each change is one Undo Step with its name („Attribute ändern“ for the Layer editor,
 * „Layer ändern“ for the panel, „Wand anlegen“, „Einstellungen ändern“). Outside the app it
 * reads `cad/layers.json`, the `object.json` of the walls (`layerRef`, the connections that
 * stay, `sideSurfaces`) and `git diff`. What the floor plan and the tab 3D are given it reads
 * from the backend of the app, the operation `project_state` that the UI calls through
 * `BackendClient` (as the demo of M3): the cut polygons of the corner and the face groups
 * of the first wall with their Surfaces. That the AI does not change a wall on a locked
 * Layer (it comes with M10) Seam A and B show. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { commandButton, toolButton, type ToolName } from "./shellButtons";
import { step } from "./step";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-4";

/**
 * The author of the Model Commit, set in the repository of the new project (as in the demo
 * of M1), so the test does not depend on the identity of the machine.
 */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };
const COMMIT_MESSAGE = "Wände und Layer";

/** The two walls of the L corner, and the wall apart that gets locked. */
const FIRST_WALL = "wall-001";
const SECOND_WALL = "wall-002";
const LOCKED_WALL = "wall-003";

/** The Layers of the demo: the one of the standard set and the two new ones. */
const WALL_LAYER = "Wand";
const LOCKED_LAYER = "Bestand";
const UNCUT_LAYER = "Ausbau";

/** The Building Material of all walls and the Surface the first wall gets outside. */
const MATERIAL = "Beton";
const OUTSIDE_SURFACE = "Holz";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the other demos), y up in the plan, down on the screen. The first wall goes from
 * (-2 m, 0) to (2 m, 0); the second starts 3 px right of and 2 px above its end, which it
 * snaps to (Fang, 10 px), and goes 3 m up: an L, turning left. The third wall stands apart,
 * from (-2 m, -2 m) to (1 m, -2 m).
 */
const FIRST_START = { x: -100, y: 0 };
const FIRST_END = { x: 100, y: 0 };
const SECOND_START = { x: 103, y: -2 };
const SECOND_END = { x: 100, y: -150 };
const THIRD_START = { x: -100, y: 100 };
const THIRD_END = { x: 50, y: 100 };

/** Points on the axes of the walls, away from their middles and ends, which pick them. */
const ON_FIRST = { x: -50, y: 0 };
const ON_SECOND = { x: 100, y: -100 };
const ON_THIRD = { x: 0, y: 100 };
/** (-3 m, 4 m), away from every wall: a click there with „Auswahl“ selects nothing. */
const BESIDE_WALLS = { x: -150, y: -200 };

/**
 * Half the thickness of the walls (0.24 m without Assembly, Reference Side centre): the
 * outer corner of the L lies that far right of and below the end of the first wall.
 */
const HALF_THICKNESS = 0.12;

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

/** A point in plan, x and y in metres. */
type Point = readonly [number, number];

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-4-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  // Git on the command line of the test, without the machine's configuration.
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

test("the demo of M3.4: a Layer locked in the panel „Ebenen“ keeps its wall from being selected, a wall on a Layer of Verschneidungsgruppe 0 is not cut with its neighbour, a wall gets another Surface outside than inside, and git diff shows only that side", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss and the panel „Ebenen“ with the Layer „Wand“", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    await floorPlan().waitForDisplayed();
    await layersPanel().waitForDisplayed();
    await expect.poll(panelLayerNames, { timeout: WAIT_TIMEOUT_MS }).toEqual([WALL_LAYER]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("a double click on „Wand“ opens the Werkzeug-Voreinstellungen; the Building Material „Beton“, OK, without an Undo Step", async () => {
    await toolButton(browser(), "Wand").doubleClick();
    const dialog = await openDialog("Werkzeug-Voreinstellungen");
    await dialog.$('select[aria-label="Baustoff"]').selectByVisibleText(MATERIAL);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: null, redo: null });
  });

  await step("„Attribute › Layer“: „Neu“ twice, the Layers „Bestand“ and „Ausbau“, OK: one Undo Step „Attribute ändern“, and the panel „Ebenen“ lists them by name", async () => {
    await browser().$("header.shell-topbar").$("button=Attribute").click();
    await browser().$('[role="menuitem"]=Layer').click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    expect(await dialog.$("h3").getText()).toBe("Layer");
    await dialog.$(`[role="option"]*=${WALL_LAYER}`).waitForDisplayed();
    for (const name of [LOCKED_LAYER, UNCUT_LAYER]) {
      await dialog.$("button=Neu").click();
      const field = dialog.$('input[aria-label="Name"]');
      await expect.poll(() => field.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe("Neuer Layer");
      await typeOver(field, name);
    }
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    await expectHistory({ undo: "Attribute ändern", redo: null });
    expect(layers().map((layer) => layer.name)).toEqual([WALL_LAYER, LOCKED_LAYER, UNCUT_LAYER]);
    await expect
      .poll(panelLayerNames, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([UNCUT_LAYER, LOCKED_LAYER, WALL_LAYER]);
  });

  await step("the panel „Ebenen“: the Verschneidungsgruppe of „Ausbau“ 0, Enter: the Undo Step „Layer ändern“, in cad/layers.json", async () => {
    const group = layersPanel().$(`input[aria-label="Verschneidungsgruppe: ${UNCUT_LAYER}"]`);
    expect(await group.getValue()).toBe("1");
    await typeOver(group, "0");
    await browser().keys(Key.Enter);
    await expectHistory({ undo: "Layer ändern", redo: null });
    expect(layer(UNCUT_LAYER).intersectionGroup).toBe(0);
    expect(layer(WALL_LAYER).intersectionGroup ?? 1).toBe(1);
  });

  await step("„Wand“ draws two walls to an L corner on the Layer „Wand“, the second snapping to the end of the first and connected there, and a third wall apart; the floor plan cuts the corner", async () => {
    const plan = await floorPlan();
    const walls = [
      [FIRST_START, FIRST_END],
      [SECOND_START, SECOND_END],
      [THIRD_START, THIRD_END],
    ] as const;
    for (const [index, [start, end]] of walls.entries()) {
      if (start === SECOND_START) {
        // The pointer rests beside the end of the first wall until it snaps there.
        await movePointer(plan, start);
        await expectSnapLabel("Endpunkt");
      }
      await plan.click(start);
      await plan.click(end);
      // The next wall snaps only to walls in the scene the backend sends after this one.
      await expectWallCount(index + 1);
    }
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await chooseTool("Auswahl");

    const first = axisOf(FIRST_WALL);
    // The middle of the plan lies within a pixel (0.02 m) of the project origin.
    expectPointNear(first[0], [-2, 0], 0.03);
    expectPointNear(first[1], [2, 0], 0.03);
    // Snapped: exactly the end of the first wall, not 3 px right of and 2 px above it.
    expect(axisOf(SECOND_WALL)[0]).toEqual(first[1]);
    expectPointNear(axisOf(SECOND_WALL)[1], [2, 3], 0.03);
    expectLConnections();
    for (const wall of [FIRST_WALL, SECOND_WALL, LOCKED_WALL]) {
      expect(wallRecord(wall).layerRef, wall).toBe(layer(WALL_LAYER).id);
      expect(wallRecord(wall).parameters.materialRef, wall).toBe(cadId("building-materials", MATERIAL));
    }
    await expect.poll(cornerIsCut, { timeout: WAIT_TIMEOUT_MS }).toBe(true);
  });

  await step("the third wall on the Layer „Bestand“ through its settings dialog; the lock of „Bestand“ in the panel „Ebenen“: the Undo Step „Layer ändern“, in cad/layers.json", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_THIRD, LOCKED_WALL);
    const dialog = await openSettings(plan, ON_THIRD);
    await dialog.$('select[aria-label="Layer"]').selectByVisibleText(LOCKED_LAYER);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(wallRecord(LOCKED_WALL).layerRef).toBe(layer(LOCKED_LAYER).id);

    const lock = layersPanel().$(`button[aria-label="Gesperrt: ${LOCKED_LAYER}"]`);
    expect(await lock.getAttribute("aria-pressed")).toBe("false");
    await lock.click();
    await expectHistory({ undo: "Layer ändern", redo: null });
    await expect
      .poll(() => lock.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS })
      .toBe("true");
    expect(layer(LOCKED_LAYER).locked).toBe(true);
  });

  await step("a click on the wall of the locked Layer selects nothing, Strg+A selects the two other walls", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_FIRST, FIRST_WALL);
    // A click on a wall of a locked Layer is a click beside every wall: the selection goes.
    await plan.click(ON_THIRD);
    await expectHint("Bereit.");
    await browser().keys([Key.Ctrl, "a"]);
    await expectHint("2 Bauteile ausgewählt");
    // Selecting changes nothing in the project.
    await expectHistory({ undo: "Layer ändern", redo: null });
    // A click beside the walls empties the selection again: a click on the reference line
    // of a selected wall would start a new point of it (M2), not select it.
    await plan.click(BESIDE_WALLS);
    await expectHint("Bereit.");
  });

  await step("the second wall of the L on the Layer „Ausbau“ of Verschneidungsgruppe 0 through its settings dialog: the floor plan no longer cuts the corner, both walls stay connected", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_SECOND, SECOND_WALL);
    const dialog = await openSettings(plan, ON_SECOND);
    await dialog.$('select[aria-label="Layer"]').selectByVisibleText(UNCUT_LAYER);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(wallRecord(SECOND_WALL).layerRef).toBe(layer(UNCUT_LAYER).id);

    await expect.poll(cornerIsCut, { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    // Not cut: each wall ends square at the end of its axis, the first at the corner point,
    // the second there too; the outer corner of the L belongs to neither.
    const corner = axisOf(FIRST_WALL)[1]!;
    const scene = (await projectState()).scenes[0]!;
    const first = pointsOf(scene.cutPolygons, FIRST_WALL);
    const second = pointsOf(scene.cutPolygons, SECOND_WALL);
    expect(Math.max(...first.map(([x]) => x)), "the right end of the first wall").toBeCloseTo(corner[0], 9);
    expect(Math.min(...second.map(([, y]) => y)), "the lower end of the second wall").toBeCloseTo(corner[1], 9);
    // The connection stays in the files; only the corner is not cut.
    expectLConnections();
  });

  await step("„Model Commit“ records the project with a message", async () => {
    await commandButton(browser(), "Model Commit").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("input").setValue(COMMIT_MESSAGE);
    await dialog.$("button=Commit").click();
    await browser().$(`div.toast=Model Commit „${COMMIT_MESSAGE}“ erstellt.`).waitForDisplayed();
    await dialog.waitForExist({ reverse: true });
    expect(git("status", "--porcelain")).toBe("");
  });

  await step("the settings dialog of the first wall: outside („Außen“) the Surface „Holz“, inside („Innen“) that of its Building Material, OK: the Undo Step „Einstellungen ändern“", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_FIRST, FIRST_WALL);
    const dialog = await openSettings(plan, ON_FIRST);
    // At first one Surface for all sides; „Seiten einzeln“ shows the sides (#196).
    expect(await dialog.$('select[aria-label="Alle Seiten"]').getValue()).toBe("");
    await dialog.$('input[aria-label="Seiten einzeln"]').click();
    const outside = dialog.$('select[aria-label="Außen"]');
    const inside = dialog.$('select[aria-label="Innen"]');
    // Empty: the Surface of the Building Material.
    expect(await outside.getValue()).toBe("");
    expect(await inside.getValue()).toBe("");
    await outside.selectByVisibleText(OUTSIDE_SURFACE);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    // The Reference Side centre puts „Außen“ on the left face.
    expect(wallRecord(FIRST_WALL).parameters.sideSurfaces).toEqual({
      left: cadId("surfaces", OUTSIDE_SURFACE),
    });
  });

  await step("the tab 3D shows the first wall with „Holz“ outside and „Beton“ inside", async () => {
    const tab = browser().$("button.shell-tab=3D");
    await tab.click();
    expect(await tab.getAttribute("aria-selected")).toBe("true");
    const view = browser().$('[role="img"][aria-label="3D"]');
    await view.waitForDisplayed();
    expect(await view.$("canvas").isExisting()).toBe(true);

    const [mesh, ...more] = (await projectState()).allStoreysScene.meshes.filter(
      (candidate) => candidate.entityId === FIRST_WALL,
    );
    expect(more, "one layer, one mesh").toEqual([]);
    const surfaceOf = (name: string) => mesh!.groups.find((group) => group.name === name)?.surfaceId;
    expect(surfaceOf("left"), "the Surface outside").toBe(cadId("surfaces", OUTSIDE_SURFACE));
    expect(surfaceOf("right"), "the Surface inside").toBe(cadId("surfaces", MATERIAL));
    expect(surfaceOf("top"), "the Surface on top").toBe(cadId("surfaces", MATERIAL));
  });

  await step("`git diff` in the project folder shows only the component file of the first wall, and in it under `sideSurfaces` only the line of the side outside", () => {
    expect(git("status", "--porcelain").trimEnd().split("\n")).toEqual([
      ` M objects/${FIRST_WALL}/object.json`,
    ]);
    const changed = git("diff", "--unified=0", "--no-color")
      .split("\n")
      .filter((line) => /^[-+]/.test(line) && !/^(\+\+\+|---) /.test(line));
    const removed = changed.filter((line) => line.startsWith("-")).map((line) => line.slice(1));
    const added = changed.filter((line) => line.startsWith("+")).map((line) => line.slice(1));
    // The first override brings the object of the sides with one line for its side; the
    // line before it only gets its comma (JSON).
    expect(removed).toHaveLength(1);
    expect(added).toEqual([
      `${removed[0]},`,
      '    "sideSurfaces": {',
      `      "left": "${cadId("surfaces", OUTSIDE_SURFACE)}"`,
      "    }",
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

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
function floorPlan(): ChainablePromiseElement {
  return browser().$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
}

/** The panel „Ebenen“ in the left panel. */
function layersPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .layers-panel");
}

/** The names of the Layers in the tree of the panel „Ebenen“, from top to bottom. */
async function panelLayerNames(): Promise<string[]> {
  return layersPanel()
    .$$('[role="treeitem"] .layer-name')
    .map((name) => name.getText());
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
 * A right click `offset` px from the middle of `plan` › „Eigenschaften“: the settings dialog
 * of the component there (as in the demo of M4L).
 */
async function openSettings(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
): Promise<WebdriverIO.Element> {
  await plan.click({ button: "right", ...offset });
  const menu = browser().$(".context-menu");
  await menu.waitForDisplayed();
  await menu.$("button=Eigenschaften").click();
  await menu.waitForExist({ reverse: true });
  return openDialog("Einstellungen");
}

/** The open dialog titled `title`, once its fields are there. */
async function openDialog(title: string): Promise<WebdriverIO.Element> {
  const dialog = await browser().$("dialog[open]").getElement();
  await dialog.waitForDisplayed();
  expect(await dialog.$("h3").getText()).toBe(title);
  await dialog.$('input[aria-label^="Höhe"]').waitForDisplayed();
  return dialog;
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

/** Waits until the pointer shows the snap label `text` (as in the demo of M3.2). */
async function expectSnapLabel(text: string): Promise<void> {
  await expect
    .poll(async () => browser().$$(".viewport-snap-label").map((label) => label.getText()), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual([text]);
}

/** Waits until the hint text of the status bar is `text`. */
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

/** `actual` lies within `tolerance` metres of `expected` on both axes. */
function expectPointNear(actual: readonly number[] | undefined, expected: Point, tolerance: number): void {
  expect(actual, "a point of an axis").toBeDefined();
  const [x, y] = actual!;
  expect(Math.abs(x! - expected[0]), `x of (${x}, ${y}) near ${expected[0]}`).toBeLessThanOrEqual(tolerance);
  expect(Math.abs(y! - expected[1]), `y of (${x}, ${y}) near ${expected[1]}`).toBeLessThanOrEqual(tolerance);
}

/** Both walls of the L are connected in the corner: the end of the first with the start of the second. */
function expectLConnections(): void {
  expect(wallRecord(FIRST_WALL).references.connections).toEqual({
    end: [{ wallRef: SECOND_WALL, end: "start" }],
  });
  expect(wallRecord(SECOND_WALL).references.connections).toEqual({
    start: [{ wallRef: FIRST_WALL, end: "end" }],
  });
}

/**
 * Whether the floor plan cuts the corner of the L: then a cut polygon of the first wall
 * reaches past the end of its axis to the outer corner, half a thickness right of and below
 * it.
 */
async function cornerIsCut(): Promise<boolean> {
  const [x, y] = axisOf(FIRST_WALL)[1]!;
  const outer = [x + HALF_THICKNESS, y - HALF_THICKNESS] as const;
  const scene = (await projectState()).scenes[0];
  return pointsOf(scene?.cutPolygons ?? [], FIRST_WALL).some(
    ([px, py]) => Math.hypot(px - outer[0], py - outer[1]) < 1e-6,
  );
}

/** All corners of the cut polygons of the wall `entityId`. */
function pointsOf(polygons: readonly CutPolygon[], entityId: string): Point[] {
  return polygons.filter((polygon) => polygon.entityId === entityId).flatMap((polygon) => polygon.points);
}

interface CutPolygon {
  entityId: string;
  points: [number, number][];
}

interface FaceGroup {
  name: string;
  surfaceId: string | null;
}

interface Mesh {
  entityId: string;
  groups: FaceGroup[];
}

/** The parts of `ProjectState` this test reads. */
interface ProjectState {
  scenes: { cutPolygons: CutPolygon[] }[];
  allStoreysScene: { meshes: Mesh[] };
}

/**
 * The state of the open project as the backend of the app gives it to the UI, which shows
 * its scenes in the floor plan and the tab 3D: the operation `project_state` behind
 * `BackendClient.projectState`, called in the window of the app (as in the demo of M3).
 */
async function projectState(): Promise<ProjectState> {
  return browser().execute(() => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> };
    }).__TAURI_INTERNALS__;
    return internals.invoke("project_state");
  }) as Promise<ProjectState>;
}

interface WallEndRef {
  wallRef: string;
  end: "start" | "end" | "body";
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

/** The axis of the wall `entityId` from its file, start and end, as points in plan. */
function axisOf(entityId: string): Point[] {
  return wallRecord(entityId).placement.axis.map(([x, y]) => [x, y] as const);
}

interface LayerEntry {
  id: string;
  name: string;
  locked?: boolean;
  intersectionGroup?: number;
}

/** The entries of `cad/layers.json`. */
function layers(): LayerEntry[] {
  return readRecord<{ entries: LayerEntry[] }>(path.join("cad", "layers.json")).entries;
}

/** The entry of `cad/layers.json` named `name`. */
function layer(name: string): LayerEntry {
  const entry = layers().find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/layers.json has no Layer „${name}“`);
  }
  return entry;
}

/** The ID of the entry named `name` in `cad/<file>.json`, e.g. a Surface in `surfaces`. */
function cadId(file: string, name: string): string {
  const entry = readRecord<{ entries: { id: string; name: string }[] }>(
    path.join("cad", `${file}.json`),
  ).entries.find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/${file}.json has no entry „${name}“`);
  }
  return entry.id;
}

/** Runs Git in the project folder, without the user's configuration, and returns what it prints. */
function git(...args: string[]): string {
  const result = spawnSync("git", ["-C", projectFolder, ...args], {
    encoding: "utf8",
    env: {
      ...process.env,
      GIT_CONFIG_GLOBAL: path.join(temporary, "gitconfig"),
      GIT_CONFIG_NOSYSTEM: "1",
    },
  });
  if (result.error !== undefined) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`git ${args.join(" ")} failed (${result.status}): ${result.stderr.trim()}`);
  }
  return result.stdout;
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
