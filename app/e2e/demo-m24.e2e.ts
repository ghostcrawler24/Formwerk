/**
 * End-to-end test of the „Fertig, wenn“ demo of M24 in the running desktop app (ADR 0001,
 * Seam D, #598): the conversion of a small house, seen through Views and Saved Views:
 *
 * 1. two Storeys, each with a floor plan View of its own, in `views/` and in the Navigator.
 * 2. the house: outer walls as Bestand, a partition as Abbruch, two walls, a window and a door
 *    as Neu, by the Umbau-Status in the infobox of the tool.
 * 3. two Saved Views of the same floor plan side by side: „Abbruch 1:50“ shows what goes,
 *    „Umbau 1:50“ what comes. Setting them is unsaved until „Speichern“ (#581).
 * 4. the app restarted: „Umbau 1:50“ opens as it was saved; `git diff` shows only its file.
 * 5. a View Override: another colour of one wall is taken (#592) and changes only its own
 *    record; the core refuses one of the geometry (#591), and the dialog has no field for it.
 * 6. a view on the branch `variante`; after a second restart it is on `variante` again (#585),
 *    and `git status` is empty.
 *
 * What it reads outside the window it reads from the project folder, from Git and from the
 * project state. The pictures of the steps go to `target/demo-m24/`. Each step fails the test if
 * it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, the project lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp, type DesktopAppOptions } from "./desktopApp";
import {
  chooseFromMenu,
  chooseLeftTab,
  methodButton,
  panelSwitch,
  snapButton,
  titleBar,
} from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  clickPoints,
  expectCurrentBranch,
  expectHint,
  expectHistory,
  expectWallCount,
  floorPlan,
  folderContents,
  git,
  gitPanel,
  modelCommit,
  projectState,
  readFrame,
  readRecord,
  selectAt,
  tabTitles,
  typeOver,
  type PlanFrame,
} from "./support";

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m24/", import.meta.url));

/** The demo starts the app three times. */
const DEMO_TIMEOUT_MS = 900_000;

const PROJECT_NAME = "Umbau Waldhaus";

/** The author of the commits, set in the repository of the project as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

const MAIN = "main";
const VARIANT = "variante";
const HOUSE_COMMIT = "Bestand, Abbruch und Neubau";
const VIEWS_COMMIT = "Saved Views für den Umbau";
const SETTINGS_COMMIT = "Umbauplan eingestellt";
const OVERRIDE_COMMIT = "Tragende Wand hervorgehoben";
const VARIANT_COMMIT = "Variante mit Gästebad";

const GROUND = "Erdgeschoss";
const UPPER = "Obergeschoss";
const GROUND_ID = "storey-ground";
const GROUND_TAB = `Grundriss ${GROUND} · ${MAIN}`;
const UPPER_TAB = `Grundriss ${UPPER} · ${MAIN}`;
const VARIANT_TAB = `Grundriss ${GROUND} · ${VARIANT}`;

/** A point in the plan, x and y in metres. */
interface PlanPoint {
  x: number;
  y: number;
}

/** The Umbau-Status as the record has it; a new component has no field. */
type Status = "existing" | "demolish" | "new";

/** Two opposite corners of the house, 10 × 8 m, on both Storeys. */
const HOUSE: readonly [PlanPoint, PlanPoint] = [
  { x: -5, y: -4 },
  { x: 5, y: 4 },
];

// The Obergeschoss is drawn first, so the walls of the Erdgeschoss follow it: four outer walls,
// the partition that goes, and the two that come.
const GROUND_WALLS = ["wall-005", "wall-006", "wall-007", "wall-008"] as const;
const DEMOLISHED = { id: "wall-009", start: { x: -1, y: -4 }, end: { x: -1, y: 4 } } as const;
const NEW_WALLS = [
  { id: "wall-010", start: { x: 2, y: -4 }, end: { x: 2, y: 4 } },
  { id: "wall-011", start: { x: 2, y: 0 }, end: { x: 5, y: 0 } },
] as const;
/** The guest bath, only on `variante`. */
const VARIANT_WALL = { start: { x: 2, y: 2 }, end: { x: 5, y: 2 } } as const;

const WINDOW = { id: "window-001", at: { x: -3, y: -4 }, exterior: { x: -3, y: -4.6 } } as const;
const DOOR = { id: "door-001", at: { x: 2, y: -2 }, quadrant: { x: 2.6, y: -1.7 } } as const;

/** On the outer wall in the west, off its middle with its hotspot. */
const ON_WEST_WALL: PlanPoint = { x: -5, y: 1.5 };

/** The colours of the Umbau-Filters Formwerk supplies, and that of the View Override. */
const NEW_COLOUR = "#ff0000";
const DEMOLISHED_COLOUR = "#ffcc00";
const OVERRIDE_COLOUR = "#1d4ed8";

/** A Saved View of the demo: its file, and what it is set to. */
interface DemoSavedView {
  readonly id: string;
  readonly name: string;
  readonly scale: number;
  readonly penSet: string;
  readonly filter: string;
}
const CONVERSION: DemoSavedView = {
  id: "saved-view-001",
  name: "Umbau 1:50",
  scale: 50,
  penSet: "Umbau",
  filter: "Neu und Bestand",
};
const DEMOLITION: DemoSavedView = {
  id: "saved-view-002",
  name: "Abbruch 1:50",
  scale: 50,
  penSet: "Umbau",
  filter: "Abbruch und Bestand",
};

/** The View Override of the demo in the View of the Erdgeschoss. */
const OVERRIDE_ID = "override-001";

let temporary = "";
let projectFolder = "";
let options: DesktopAppOptions | undefined;
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m24-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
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

test("the demo of M24: a Saved View keeps scale, Stiftset and Umbau-Filter over a restart and changes only its file, a View Override takes a colour but no geometry, and a view on a branch is there again after a restart", async () => {
  let groundView = "";
  let westWall = "";
  let southWall = "";

  await step("„Neues Projekt“ and the popup „Geschosse“: Erdgeschoss and Obergeschoss each have a floor plan View of their own, in `views/` and in the Navigator", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    await hideRightPanel();

    await chooseFromMenu(browser(), "Projekt", "Geschosse");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The one Storey is marked at first; the new one gets the first row.
    await dialog.$("button=Darüber einfügen").click();
    await typeOver(dialog.$('tbody tr:nth-child(1) input[aria-label="Name"]'), UPPER);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expect
      .poll(tabTitles, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([GROUND_TAB, UPPER_TAB, `3D · ${MAIN}`]);

    await chooseLeftTab(browser(), "Panels");
    await expect
      .poll(() => navigatorEntries("Views"), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([UPPER, GROUND, "3D"]);
    const { views } = await projectState<State>();
    expect(views.map(({ name, viewType }) => [name, viewType]).sort()).toEqual([
      [GROUND, "floorPlan"],
      [UPPER, "floorPlan"],
    ]);
    for (const { id, storeyId } of views) {
      expect(readRecord<ViewRecord>(path.join("views", id, "view.json"))).toMatchObject({
        type: "view",
        viewType: "floorPlan",
        storeyRef: storeyId,
      });
    }
    groundView = views.find(({ storeyId }) => storeyId === GROUND_ID)!.id;
  });

  await step("a double click on „Obergeschoss“ in the Navigator opens its floor plan; its four outer walls are Bestand", async () => {
    await navigatorEntry("Views", UPPER).doubleClick();
    const plan = await planOf(`Grundriss ${UPPER}`);
    await snapButton(browser(), "Rasterfang").click();
    expect(await snapButton(browser(), "Rasterfang").getAttribute("aria-pressed")).toBe("true");
    await drawHouse(plan);
    await expectWallCount(4);
  });

  await step("„Erdgeschoss“: the outer walls are Bestand, the partition is Abbruch, two walls are Neu, by the Umbau-Status of the tool „Wand“", async () => {
    await navigatorEntry("Views", GROUND).doubleClick();
    const plan = await planOf(`Grundriss ${GROUND}`);
    await drawHouse(plan);
    await expectWallCount(8);
    for (const id of GROUND_WALLS) {
      await expectStatus(id, "existing");
    }
    westWall = GROUND_WALLS.find((id) => axisOf(id).every(([x]) => Math.abs(x + 5) < 0.5)) ?? "";
    expect(westWall, "the outer wall in the west").not.toBe("");
    southWall = GROUND_WALLS.find((id) => axisOf(id).every(([, y]) => Math.abs(y + 4) < 0.5)) ?? "";
    expect(southWall, "the outer wall in the south").not.toBe("");

    await drawWall(plan, DEMOLISHED, "demolish");
    for (const wall of NEW_WALLS) {
      await drawWall(plan, wall, "new");
    }
  });

  await step("„Fenster“ sets a window into the Bestand, „Tür“ a door into the new wall; both are Neu", async () => {
    const plan = await floorPlan();
    const frame = await readFrame(plan);
    await chooseTool("Fenster");
    await plan.click(offsetOf(frame, WINDOW.at));
    await expectHint(/auf die Außenseite der Wand klicken/);
    await plan.click(offsetOf(frame, WINDOW.exterior));
    await expectHistory({ undo: "Fenster anlegen", redo: null });

    await chooseTool("Tür");
    await plan.click(offsetOf(frame, DOOR.at));
    await expectHint(/in den Quadranten des Aufschlags klicken/);
    await plan.click(offsetOf(frame, DOOR.quadrant));
    await expectHistory({ undo: "Tür anlegen", redo: null });
    await chooseTool("Auswahl");

    // The floor plan of the Storey shows all of it. Nobody chose an Umbau-Filter, so the Stiftset
    // draws alone.
    const scene = groundScene(await projectState<State>());
    expect(drawn(scene, DEMOLISHED.id)).toBe(true);
    expect(scene.openings?.map(({ entityId }) => entityId).sort()).toEqual([DOOR.id, WINDOW.id]);
    for (const { id } of NEW_WALLS) {
      expect(drawn(scene, id), id).toBe(true);
    }
    expect(scene.appearances ?? [], "colours without a choice").toEqual([]);
    expect(cutAreas(scene, southWall), "the wall beside its window").toBe(2);
    await savePicture("1-erdgeschoss");
    await commit(HOUSE_COMMIT);
  });

  await step("„Saved View anlegen…“ twice, for the same floor plan: „Umbau 1:50“ and „Abbruch 1:50“", async () => {
    await chooseLeftTab(browser(), "Panels");
    for (const savedView of [CONVERSION, DEMOLITION]) {
      await createSavedView(savedView);
      expect(readRecord<SavedViewRecord>(savedViewFile(savedView))).toMatchObject({
        type: "savedView",
        name: savedView.name,
        viewRef: groundView,
        scale: savedView.scale,
      });
    }
    await expect
      .poll(() => navigatorEntries("Saved Views"), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([CONVERSION.name, DEMOLITION.name]);
  });

  await step("„Abbruch 1:50“ with the Umbau-Filter „Abbruch und Bestand“: the partition is there in yellow, the new walls are not, and the outer wall is whole where the new window comes; saved, both go into a Model Commit", async () => {
    await openSavedView(DEMOLITION);
    await setUp(DEMOLITION);
    await expectDemolitionPlan();
    // The window is new, so the Bestand has no hole for it yet: a click there hits the wall.
    expect(cutAreas(savedViewScene(await projectState<State>(), DEMOLITION), southWall)).toBe(1);
    const plan = await planOf(DEMOLITION.name);
    await selectAt(plan, offsetOf(await readFrame(plan), WINDOW.at), southWall);
    await deselect();
    await saveInNavigator();
    await savePicture("2-abbruch");
    await commit(VIEWS_COMMIT);
  });

  await step("„Umbau 1:50“ with the Stiftset „Umbau“ and the filter „Neu und Bestand“: the plan follows at once, but its file only with „Speichern“", async () => {
    await chooseLeftTab(browser(), "Panels");
    await openSavedView(CONVERSION);
    await setUp(CONVERSION);
    await expectConversionPlan();
    await navigatorEntry("Saved Views", CONVERSION.name)
      .$('[role="img"][aria-label="ungespeichert"]')
      .waitForDisplayed();
    expect(changedFiles(), "nothing written before „Speichern“").toEqual([]);
    await savePicture("3-umbau-ungespeichert");

    await saveInNavigator();
    await expectHistory({ undo: "Saved View speichern", redo: null });
    expectSavedSettings(CONVERSION, await projectState<State>());
    expect(changedFiles()).toEqual([gitPath(savedViewFile(CONVERSION))]);
  });

  await step("the two Saved Views stand side by side in their tabs: a click changes between what goes and what comes", async () => {
    await clickTab(`${DEMOLITION.name} · ${MAIN}`);
    await planOf(DEMOLITION.name);
    await expectDemolitionPlan();
    await expectSetting("Umbau-Filter", DEMOLITION.filter);
    await savePicture("4a-nebeneinander-abbruch");
    await clickTab(`${CONVERSION.name} · ${MAIN}`);
    await planOf(CONVERSION.name);
    await expectConversionPlan();
    await expectSetting("Umbau-Filter", CONVERSION.filter);
    await savePicture("4b-nebeneinander-umbau");
  });

  await step("the app restarted, the project from „Zuletzt verwendet“: „Umbau 1:50“ opens with its scale, Stiftset and filter", async () => {
    await restart();
    await chooseLeftTab(browser(), "Panels");
    await openSavedView(CONVERSION);
    expect(await navigatorEntry("Saved Views", CONVERSION.name).$(".navigator-entry-scale").getText()).toBe(
      `1:${CONVERSION.scale}`,
    );
    await expectSetting("Maßstab", `1:${CONVERSION.scale}`);
    await expectSetting("Stiftset", CONVERSION.penSet);
    await expectSetting("Umbau-Filter", CONVERSION.filter);
    expect(await navigator().$(".saved-view-unsaved").isExisting()).toBe(false);
    await expectConversionPlan();
    await savePicture("5-nach-dem-neustart");
  });

  await step("outside the app: `git status` and `git diff` show only the file of „Umbau 1:50“, with the Stiftset and the filter", async () => {
    expect(changedFiles()).toEqual([gitPath(savedViewFile(CONVERSION))]);
    const added = git("diff", "--unified=0")
      .split("\n")
      .filter((line) => /^\+[^+]/.test(line))
      .join("\n");
    expect(added).toContain('"penSetRef"');
    expect(added).toContain('"renovationFilterRef"');
    await commit(SETTINGS_COMMIT);
  });

  await step("„Darstellung in dieser View…“ of the outer wall in the west: a View Override of its colour is taken, in the floor plan and in „Umbau 1:50“; the wall itself stays as it was", async () => {
    await chooseLeftTab(browser(), "Panels");
    await clickTab(GROUND_TAB);
    const wallFile = path.join("objects", westWall, "object.json");
    const wallBefore = folderContents()[wallFile];

    const dialog = await openAppearance(westWall);
    await dialog.$('input[aria-label="Farbe festlegen"]').click();
    await setColour(dialog.$('input[aria-label="Farbe"]'), OVERRIDE_COLOUR);
    await savePicture("6a-darstellung-in-dieser-view");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Darstellung in View ändern", redo: null });

    const overrides = navigator().$('ul[aria-label="View Overrides"]');
    await overrides.waitForDisplayed();
    await expect
      .poll(() => overrides.getText(), { timeout: WAIT_TIMEOUT_MS })
      .toMatch(new RegExp(`${westWall}\\s+Farbe`));
    expect(readRecord<OverrideRecord>(overrideFile(groundView))).toMatchObject({
      type: "viewOverride",
      overrideType: "graphical",
      references: { viewRef: groundView, targetObjectRef: westWall },
      parameters: { color: OVERRIDE_COLOUR },
    });
    const state = await projectState<State>();
    expect(colourOf(groundScene(state), westWall)).toBe(OVERRIDE_COLOUR);
    expect(colourOf(savedViewScene(state, CONVERSION), westWall)).toBe(OVERRIDE_COLOUR);
    expect(folderContents()[wallFile], "the record of the wall").toBe(wallBefore);
    // Without the selection, which would lie over the colour.
    await deselect();
    await savePicture("6b-tragende-wand-blau");
    await clickTab(`${CONVERSION.name} · ${MAIN}`);
    await planOf(CONVERSION.name);
    await savePicture("6c-auch-in-der-saved-view");
    await clickTab(GROUND_TAB);
  });

  await step("a View Override of the geometry is refused: the dialog has no field for it, the core names the reason, and no file changes", async () => {
    const dialog = await openAppearance(westWall);
    const text = await dialog.getText();
    expect(text).toContain("Nur die Zeichnung ändert sich, nie das Bauteil.");
    for (const label of ["Dicke", "Höhe", "Bezugsseite"]) {
      expect(await dialog.$(`[aria-label="${label}"]`).isExisting(), label).toBe(false);
    }
    await dialog.$("button=Abbrechen").click();
    await dialog.waitForExist({ reverse: true });

    const before = folderContents();
    for (const key of ["thickness", "offset"]) {
      const refusal = await setViewOverride(groundView, westWall, key, 0.5);
      expect(refusal, key).toContain(
        `${key} is no field of a View Override, which changes only how a component is drawn`,
      );
    }
    expect(folderContents()).toEqual(before);
    await commit(OVERRIDE_COMMIT);
  });

  await step(`„Neuer Branch…“ makes ${VARIANT} with one more wall for a guest bath; back on ${MAIN} it is gone`, async () => {
    await gitPanel().$('button[aria-label="Neuer Branch…"]').click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The field „Name“; „Kürzel“ under it takes the Branch Code the core suggests (#455).
    await dialog.$$("input")[0].setValue(VARIANT);
    const create = dialog.$("button=Anlegen");
    await create.waitForEnabled();
    await create.click();
    await dialog.waitForExist({ reverse: true });
    await expectCurrentBranch(VARIANT);

    await drawWithTool(await floorPlan(), "new", "Einzeln", [VARIANT_WALL.start, VARIANT_WALL.end]);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await expect.poll(branchWalls, { timeout: WAIT_TIMEOUT_MS }).toHaveLength(1);
    await commit(VARIANT_COMMIT);

    await openBranchList();
    await branchOption(MAIN).click();
    await expectCurrentBranch(MAIN);
    await expect.poll(branchWalls, { timeout: WAIT_TIMEOUT_MS }).toEqual([]);
  });

  await step(`„View auf Branch öffnen“ of ${VARIANT}: its floor plan in a tab beside that of ${MAIN}, only to look at`, async () => {
    await clickTab(GROUND_TAB);
    await floorPlan().waitForDisplayed();
    await chooseFromBranchMenu(VARIANT, "View auf Branch öffnen");
    await expectVariantView();
    expect(git("status", "--porcelain")).toBe("");
  });

  await step(`the app restarted once more: the view is on ${VARIANT} again, the project on ${MAIN}, and \`git status\` is empty`, async () => {
    await restart();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain(VARIANT_TAB);
    await clickTab(VARIANT_TAB);
    await expectVariantView();
    await chooseLeftTab(browser(), "Git");
    await expectCurrentBranch(MAIN);
    await savePicture("7-variante-nach-dem-neustart");

    expect(git("status", "--porcelain")).toBe("");
    expect(git("branch", "--show-current").trim()).toBe(MAIN);
    expect(git("log", "--format=%s").trimEnd().split("\n")).toEqual([
      OVERRIDE_COMMIT,
      SETTINGS_COMMIT,
      VIEWS_COMMIT,
      HOUSE_COMMIT,
    ]);
    expect(git("log", "-1", "--format=%s", VARIANT).trim()).toBe(VARIANT_COMMIT);
  });

  passed = true;
}, DEMO_TIMEOUT_MS);

/** The parts of the project state the demo reads. */
interface State {
  views: { id: string; name: string; viewType: string; storeyId: string | null }[];
  penSets: { id: string; name: string }[];
  renovationFilters: { id: string; name: string }[];
  scenes: Scene[];
  viewScenes?: { viewId: string; scene: Scene }[];
}

/** The parts of the scene of a floor plan the demo reads. */
interface Scene {
  storeyId: string;
  outlines: { entityId: string; kind: string }[];
  appearances?: { entityId: string; color?: string | null }[] | null;
  openings?: { entityId: string }[] | null;
}

/** The parts of the files of a View, a Saved View and a View Override the demo reads. */
interface ViewRecord {
  type: string;
  viewType: string;
  storeyRef: string;
}
interface SavedViewRecord {
  type: string;
  name: string;
  viewRef: string;
  scale: number;
  penSetRef?: string;
  renovationFilterRef?: string;
}
interface OverrideRecord {
  type: string;
  overrideType: string;
  references: { viewRef: string; targetObjectRef: string };
  parameters: Record<string, unknown>;
}

/** The scene of the floor plan of the Erdgeschoss. */
function groundScene(state: State): Scene {
  const scene = state.scenes.find(({ storeyId }) => storeyId === GROUND_ID);
  expect(scene, "the scene of the Erdgeschoss").toBeDefined();
  return scene!;
}

/** The scene of the open Saved View `savedView`. */
function savedViewScene(state: State, { id, name }: DemoSavedView): Scene {
  const found = state.viewScenes?.find(({ viewId }) => viewId === id);
  expect(found, `the scene of „${name}“`).toBeDefined();
  return found!.scene;
}

/** Whether `scene` draws the component `entityId`. */
function drawn(scene: Scene, entityId: string): boolean {
  return scene.outlines.some((outline) => outline.entityId === entityId);
}

/** In how many pieces `scene` cuts the wall `entityId`: two beside one opening, one without. */
function cutAreas(scene: Scene, entityId: string): number {
  return scene.outlines.filter((outline) => outline.entityId === entityId && outline.kind === "cut")
    .length;
}

/** The colour `scene` draws the component `entityId` in; `undefined` for that of its pens. */
function colourOf(scene: Scene, entityId: string): string | undefined {
  return scene.appearances?.find((appearance) => appearance.entityId === entityId)?.color ?? undefined;
}

/** What a Saved View draws of the partition that goes and of the walls that come: colour or none. */
async function drawnColours(savedView: DemoSavedView): Promise<(string | null)[]> {
  const scene = savedViewScene(await projectState<State>(), savedView);
  return [DEMOLISHED, ...NEW_WALLS].map(({ id }) =>
    drawn(scene, id) ? (colourOf(scene, id) ?? "pens") : null,
  );
}

/** „Umbau 1:50“ shows the new walls in red, without the partition. */
async function expectConversionPlan(): Promise<void> {
  await expect
    .poll(() => drawnColours(CONVERSION), { timeout: WAIT_TIMEOUT_MS })
    .toEqual([null, NEW_COLOUR, NEW_COLOUR]);
}

/** „Abbruch 1:50“ shows the partition in yellow, without the new walls. */
async function expectDemolitionPlan(): Promise<void> {
  await expect
    .poll(() => drawnColours(DEMOLITION), { timeout: WAIT_TIMEOUT_MS })
    .toEqual([DEMOLISHED_COLOUR, null, null]);
}

/** The file of `savedView` names the entries of the project with its Stiftset and its filter. */
function expectSavedSettings(savedView: DemoSavedView, state: State): void {
  const idOf = (entries: { id: string; name: string }[], name: string) =>
    entries.find((entry) => entry.name === name)?.id;
  expect(readRecord<SavedViewRecord>(savedViewFile(savedView))).toMatchObject({
    scale: savedView.scale,
    penSetRef: idOf(state.penSets, savedView.penSet),
    renovationFilterRef: idOf(state.renovationFilters, savedView.filter),
  });
}

/** The path of the file of `savedView` in the project folder. */
function savedViewFile({ id }: DemoSavedView): string {
  return path.join("saved-views", `${id}.json`);
}

/** The path of the file of the View Override of the demo in the View `viewId`. */
function overrideFile(viewId: string): string {
  return path.join("views", viewId, "overrides", `${OVERRIDE_ID}.json`);
}

/** `file` as Git writes it, with slashes. */
function gitPath(file: string): string {
  return file.split(path.sep).join("/");
}

/** The files `git status` lists, new ones too, each a line of its own. */
function changedFiles(): string[] {
  return git("status", "--porcelain", "--untracked-files=all")
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => line.slice(3));
}

/** Waits until the file of the component `entityId` is there, and checks its Umbau-Status. */
async function expectStatus(entityId: string, status: Status): Promise<void> {
  const file = path.join("objects", entityId, "object.json");
  await expect
    .poll(() => existsSync(path.join(projectFolder, file)), { timeout: WAIT_TIMEOUT_MS })
    .toBe(true);
  const { renovationStatus = "new" } = readRecord<{ renovationStatus?: Status }>(file);
  expect(renovationStatus, entityId).toBe(status);
}

/** The offset in px from the middle of a plan that shows `frame` to the project point `point`. */
function offsetOf(frame: PlanFrame, point: PlanPoint): { x: number; y: number } {
  return {
    x: Math.round((point.x - frame.x) * frame.pixelsPerMetre),
    // Up in the plan is down on the screen.
    y: Math.round((frame.y - point.y) * frame.pixelsPerMetre),
  };
}

/** The floor plan named `label`, once it is shown. */
async function planOf(label: string): Promise<WebdriverIO.Element> {
  const plan = browser().$(`[role="img"][aria-label="${label}"]`);
  await plan.waitForDisplayed();
  return plan.getElement();
}

/**
 * „Wand“ with the Umbau-Status `status` in the infobox, which the next walls take, and the method
 * `method`: clicks the `points`. „Auswahl“ is the tool afterwards: a click on an active tool
 * would put it away.
 */
async function drawWithTool(
  plan: WebdriverIO.Element,
  status: Status,
  method: "Rechteck" | "Einzeln",
  points: readonly PlanPoint[],
): Promise<void> {
  await chooseTool("Wand");
  const field = browser().$('[role="group"][aria-label="Infobox"] select[aria-label="Umbau-Status"]');
  await field.waitForDisplayed();
  await field.selectByAttribute("value", status);
  await expect.poll(() => field.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(status);
  await methodButton(browser(), method).click();
  const frame = await readFrame(plan);
  await clickPoints(plan, ...points.map((point) => offsetOf(frame, point)));
  await chooseTool("Auswahl");
}

/** The four outer walls of the {@link HOUSE} as Bestand: the Undo Step „Wände anlegen“. */
async function drawHouse(plan: WebdriverIO.Element): Promise<void> {
  await drawWithTool(plan, "existing", "Rechteck", HOUSE);
  await expectHistory({ undo: "Wände anlegen", redo: null });
}

/** The wall `wall` with the Umbau-Status `status`: the Undo Step „Wand anlegen“. */
async function drawWall(
  plan: WebdriverIO.Element,
  wall: { id: string; start: PlanPoint; end: PlanPoint },
  status: Status,
): Promise<void> {
  await drawWithTool(plan, status, "Einzeln", [wall.start, wall.end]);
  await expectWallCount(Number(wall.id.slice("wall-".length)));
  await expectHistory({ undo: "Wand anlegen", redo: null });
  await expectStatus(wall.id, status);
}

/** The panel „Navigator“ in the left tab „Panels“. */
function navigator(): ChainablePromiseElement {
  return browser().$("aside.shell-left .navigator");
}

/** The names in the section `section` of the Navigator, from top to bottom. */
async function navigatorEntries(section: "Views" | "Saved Views"): Promise<string[]> {
  return navigator()
    .$(`ul[aria-label="${section}"]`)
    .$$(".navigator-entry-name")
    .map((name) => name.getText());
}

/** The entry `name` in the section `section` of the Navigator. */
function navigatorEntry(section: "Views" | "Saved Views", name: string): ChainablePromiseElement {
  return navigator().$(`ul[aria-label="${section}"]`).$(`button*=${name}`);
}

/** „Saved View anlegen…“ with the name and the scale of `savedView`. */
async function createSavedView({ id, name, scale }: DemoSavedView): Promise<void> {
  await navigator().$('button[aria-label="Saved View anlegen…"]').click();
  const dialog = browser().$("dialog[open]");
  await dialog.waitForDisplayed();
  expect(await dialog.$(".dialog-title").getText()).toBe("Saved View anlegen");
  await dialog.$("select").selectByAttribute("value", String(scale));
  await typeOver(dialog.$("input"), name);
  await dialog.$("button=Anlegen").click();
  await dialog.waitForExist({ reverse: true });
  await expectHistory({ undo: "Saved View anlegen", redo: null });
  expect(existsSync(path.join(projectFolder, "saved-views", `${id}.json`)), id).toBe(true);
}

/** A double click on `savedView` in the Navigator: its tab is shown, its settings stand below. */
async function openSavedView({ name }: DemoSavedView): Promise<void> {
  const entry = navigatorEntry("Saved Views", name);
  await entry.waitForDisplayed();
  await entry.doubleClick();
  await planOf(name);
  await expect
    .poll(() => navigatorEntry("Saved Views", name).getAttribute("aria-current"), { timeout: WAIT_TIMEOUT_MS })
    .toBe("true");
  await navigator().$(".saved-view-fields").waitForDisplayed();
}

/** The choice `label` in the settings of the Saved View selected in the Navigator. */
function setting(label: string): ChainablePromiseElement {
  return navigator().$(
    `.//label[contains(@class, "saved-view-field")][span[normalize-space(.)="${label}"]]/select`,
  );
}

/** Waits until the choice `label` of the Saved View selected shows `option`. */
async function expectSetting(label: string, option: string): Promise<void> {
  await expect
    .poll(() => setting(label).$("option:checked").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(option);
}

/** Chooses the Stiftset and the Umbau-Filter of `savedView`; „Ungespeichert“ stands beside them. */
async function setUp({ penSet, filter }: DemoSavedView): Promise<void> {
  for (const [label, option] of [
    ["Stiftset", penSet],
    ["Umbau-Filter", filter],
  ] as const) {
    await setting(label).selectByVisibleText(option);
    await expectSetting(label, option);
  }
  await navigator().$(".saved-view-unsaved").waitForDisplayed();
}

/** „Saved View speichern“ in the Navigator; nothing is unsaved then. */
async function saveInNavigator(): Promise<void> {
  await navigator().$('button[aria-label="Saved View speichern"]').click();
  await navigator().$(".saved-view-unsaved").waitForExist({ reverse: true });
}

/** Clicks the tab `title`, which is shown then. */
async function clickTab(title: string): Promise<void> {
  await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain(title);
  const tab = browser().$(`button.shell-tab*=${title}`);
  await tab.click();
  await expect.poll(() => tab.getAttribute("aria-selected"), { timeout: WAIT_TIMEOUT_MS }).toBe("true");
}

/** Two Escapes: nothing is begun and nothing selected; the infobox goes with the selection. */
async function deselect(): Promise<void> {
  await browser().keys(Key.Escape);
  await browser().keys(Key.Escape);
  await browser()
    .$('[role="group"][aria-label="Infobox"]')
    .waitForDisplayed({ reverse: true });
}

/** The right panel makes room for the plan and the tabs. */
async function hideRightPanel(): Promise<void> {
  const toggle = panelSwitch(browser(), "Rechtes Panel");
  await toggle.waitForDisplayed();
  if ((await toggle.getAttribute("aria-pressed")) === "true") {
    await toggle.click();
  }
  await browser().$("aside.shell-right").waitForDisplayed({ reverse: true });
}

/** The IDs of the walls drawn on a branch (`wall~…`, ADR 0019) in the project folder. */
function branchWalls(): string[] {
  return readdirSync(path.join(projectFolder, "objects")).filter(
    (name) =>
      name.startsWith("wall~") && existsSync(path.join(projectFolder, "objects", name, "object.json")),
  );
}

/** Closes the app, starts it again and opens the project from „Zuletzt verwendet“. */
async function restart(): Promise<void> {
  await app?.close();
  app = undefined;
  app = await startDesktopApp(options!);
  const recent = browser().$(".recent-project");
  await recent.waitForDisplayed();
  expect(await browser().$(".recent-project-name").getText()).toBe(PROJECT_NAME);
  await recent.click();
  await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
  // The branch in the titles comes with the branches, a moment after the project.
  await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain(GROUND_TAB);
  await hideRightPanel();
}

/** A Model Commit from the tab „Git“ at the left. */
async function commit(title: string): Promise<void> {
  await chooseLeftTab(browser(), "Git");
  await modelCommit(title);
}

/**
 * Selects the outer wall in the west, `entityId`, in the floor plan of the Erdgeschoss and opens
 * „Darstellung in dieser View…“ from its context menu.
 */
async function openAppearance(entityId: string): Promise<WebdriverIO.Element> {
  const plan = await planOf(`Grundriss ${GROUND}`);
  // Without a selection first: a click on the body of the selected wall would start moving it.
  await deselect();
  await chooseTool("Auswahl");
  const offset = offsetOf(await readFrame(plan), ON_WEST_WALL);
  await selectAt(plan, offset, entityId);
  const menu = browser().$(".floor-plan .context-menu");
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
  await menu.$("button=Darstellung in dieser View…").click();
  const dialog = await browser().$("dialog[open]").getElement();
  await dialog.waitForDisplayed();
  expect(await dialog.$(".dialog-title").getText()).toBe("Darstellung in dieser View");
  // The fields come from the core a moment after the dialog.
  await dialog.$('select[aria-label="Sichtbarkeit"]').waitForDisplayed();
  return dialog;
}

/**
 * Sets the colour field `field` to `colour`. Its picker is a window of the system, which the
 * driver cannot reach: so the value goes in as the picker hands it over, with the event `input`.
 */
async function setColour(field: ChainablePromiseElement, colour: string): Promise<void> {
  await field.waitForEnabled();
  await browser().execute(
    (input, value) => {
      // The setter of the element itself: React would not notice a value set through its own.
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value);
      (input as unknown as HTMLInputElement).dispatchEvent(new Event("input", { bubbles: true }));
    },
    await field.getElement(),
    colour,
  );
  await expect.poll(() => field.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(colour);
}

/**
 * Asks the core for a View Override of `entityId` in the View `viewId` with the field `key`, as
 * the UI does for a field of its dialog; answers with the message of the refusal, else `null`.
 */
async function setViewOverride(
  viewId: string,
  entityId: string,
  key: string,
  value: number,
): Promise<string | null> {
  return browser().execute(
    (view, entity, setting) => {
      const internals = (window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }).__TAURI_INTERNALS__;
      return internals
        .invoke("set_view_override", { viewId: view, entityIds: [entity], settings: [setting] })
        .then(
          () => null,
          (error: unknown) =>
            (error as { message?: string } | null)?.message ?? JSON.stringify(error),
        );
    },
    viewId,
    entityId,
    { key, value },
  ) as Promise<string | null>;
}

/** The view on `variante` is shown, only to look at. */
async function expectVariantView(): Promise<void> {
  await planOf(VARIANT_TAB);
  const band = browser().$(".branch-floor-plan .read-only-band");
  await band.waitForDisplayed();
  expect(await band.getText()).toContain(`Nur lesbar: ${VARIANT}`);
}

/** The list of the branch button „⎇ <Branch> ▾“ (#376), there while it is folded out. */
function branchList(): ChainablePromiseElement {
  return gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
}

/** The entry `name` of the {@link branchList}: a branch. */
function branchOption(name: string): ChainablePromiseElement {
  return branchList().$(`li.git-branch-option*=${name}`);
}

/** Folds out the list of the branch button, unless it is. */
async function openBranchList(): Promise<void> {
  if (!(await branchList().isExisting())) {
    await gitPanel().$("button.git-branch-button").click();
  }
  await branchList().waitForDisplayed();
}

/**
 * Opens the context menu of the branch `name` in the list of the branch button and chooses
 * `entry`; again until the menu is there, as in the demo of M8 (#371).
 */
async function chooseFromBranchMenu(name: string, entry: string): Promise<void> {
  const menu = browser().$(`[role="menu"][aria-label="Branch ${name}"]`);
  await browser().waitUntil(
    async () => {
      if (await menu.isDisplayed()) {
        return true;
      }
      await openBranchList();
      await branchOption(name).click({ button: "right" });
      return menu.waitForDisplayed({ timeout: 2_000 }).then(
        () => true,
        () => false,
      );
    },
    { timeout: WAIT_TIMEOUT_MS, timeoutMsg: `a right click on the branch ${name} opens no context menu` },
  );
  await menu.$(`button=${entry}`).click();
  await menu.waitForExist({ reverse: true });
}

/** A picture of the window for a look, `name` its file name in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}
