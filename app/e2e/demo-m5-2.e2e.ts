/**
 * End-to-end test of the „Fertig, wenn“ demo of M5.2 in the running desktop app (ADR 0001,
 * Seam D, #482), one small house played through: new project → a floor slab with a terrace, the
 * four outer walls and three partition walls, a Model Commit → on the branch `windschutz` one
 * partition wall becomes thicker and higher and a wall shields the terrace, a Model Commit →
 *
 * 1. back on `main`, the view on `windschutz`: a double click on the partition wall opens its
 *    settings dialog with its values there, „Nur lesbar: windschutz“, every field locked; typing
 *    and Enter change nothing (#472).
 * 2. a Markierungsbereich around two of the partition walls, one of them and the third one
 *    outside selected: „Verschieben“ moves only the selected wall in it (#473).
 * 3. the slab gets „Mauerwerk“ on top, „Dämmung“ below and the Konturstift 58: the panel „Git“
 *    names just these three fields (#470, #471), the floor plan draws the contour in the red of
 *    the pen, the tab 3D shows the one Surface from above and the other from below (#478).
 * 4. the new wall of `windschutz` stands in the Compare Mode and in the merge in the same colour
 *    „Hinzugefügt“; another colour chosen in the Arbeitsumgebung while the merge is open holds in
 *    both (#474); the merge then brings both branches together.
 *
 * What it reads outside the window it reads from the project folder and from the backend of the
 * app. The colours WebGL draws it reads from the pictures of the views ({@link coloursIn}), which
 * it also leaves in `target/demo-m5-2/`, one or more per step. Each step fails the test if it
 * does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, the project lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseFromMenu, chooseLeftTab, methodButton, panelSwitch, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  clickPointer,
  expectHint,
  expectHistory,
  git,
  movePointer,
  projectState,
  readRecord,
  release,
  selectAt,
  typeOver,
  wallFile,
  wallRecord,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "Ferienhaus";

/** The author of the Model Commits, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m5-2/", import.meta.url));

const MAIN = "main";
const VARIANT = "windschutz";
const MERGE_COMMIT = `Merge ${VARIANT} in ${MAIN}`;

/** A point in the plan, x and y in metres. */
type Point = readonly [number, number];

/**
 * What a floor plan shows: the point in its middle and its scale. Opened empty it shows the
 * project origin at 50 px per metre (as in the other demos); once its tab was hidden, it shows
 * something else, which {@link readFrame} finds out. With „Rasterfang“ every click of a tool
 * that draws lands on the grid of 0.1 m.
 */
let frame = { x: 0, y: 0, pixelsPerMetre: 50 };

/** Where `point` lies in the floor plan, in px from its middle, y downwards. */
function px([x, y]: Point): { x: number; y: number } {
  return {
    x: Math.round((x - frame.x) * frame.pixelsPerMetre),
    y: Math.round((frame.y - y) * frame.pixelsPerMetre),
  };
}

// The floor slab, 8.8 × 7.4 m, reaches 2 m beyond the house to the south: the terrace.
const SLAB_ID = "slab-001";
const SLAB_CORNERS: readonly [Point, Point] = [[-5.4, -3.6], [3.4, 3.8]];
const ON_TERRACE: Point = [-2, -2.4];

// The outer walls, 8 × 5 m, wall-001 to wall-004, and three partition walls of 2 m in it that
// touch no other wall; `body` lies beside the axis, off the hotspots at its ends and middle.
const HOUSE_CORNERS: readonly [Point, Point] = [[-5, -1.6], [3, 3.4]];
const OUTER_WALLS = ["wall-001", "wall-002", "wall-003", "wall-004"];
const MOVED = { id: "wall-005", start: [-3, 0], end: [-3, 2], body: [-2.92, 0.6] } as const;
const THICKER = { id: "wall-006", start: [-1, 0], end: [-1, 2], body: [-0.92, 0.6] } as const;
const OUTSIDE = { id: "wall-007", start: [1, 0], end: [1, 2], body: [1.08, 0.6] } as const;
const PARTITIONS = [MOVED, THICKER, OUTSIDE] as const;

/** Around {@link MOVED} and {@link THICKER}, not {@link OUTSIDE} nor an outer wall. */
const MARQUEE_CORNERS: readonly [Point, Point] = [[-3.6, -0.5], [-0.4, 2.5]];
/** „Verschieben“ of {@link MOVED}, typed at the pointer: how far and in which direction. */
const MOVE = { length: "0,6", angle: "0", towards: [-2.4, 0.6] } as const;

/** What `windschutz` makes of {@link THICKER}; on `main` it stays as drawn. */
const VARIANT_VALUES = { thickness: "0.36", height: "3.20" };
const DRAWN_VALUES = { thickness: 0.24, height: 2.8 };
/** The wall of `windschutz` along the terrace; merged into `main` it gets the next Main ID. */
const SCREEN = { start: [-5, -3.2], end: [1, -3.2] } as const;
const SCREEN_AXIS = [
  [-5, -3.2],
  [1, -3.2],
];
const SCREEN_MAIN_ID = "wall-008";

/** The Surfaces of the slab and its pen: number 58 of the Stiftset „Standard“, dark red. */
const TOP_SURFACE = "Mauerwerk";
const BOTTOM_SURFACE = "Dämmung";
const PEN = { number: 58, colour: "#b91c1c" };

/** The Diff-Farben a new Arbeitsumgebung has, and the one „Hinzugefügt“ gets in the demo. */
const ADDED = "#0064e0";
const NEW_ADDED = "#e6007a";

const STOREY_ID = "storey-ground";
const INCOMING_VIEW = `${VARIANT} (hereinkommend)`;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;
/** The Branch ID of the wall of `windschutz` along the terrace (`wall~…`, ADR 0019). */
let screenId = "";

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m5-2-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
  });
});

afterAll(async () => {
  if (!passed && app !== undefined) {
    await savePicture("fehler").catch(() => undefined);
  }
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M5.2: the settings of a wall on another branch only to look at, „Verschieben“ within a Markierungsbereich, a slab with its own Surfaces and pen, and one Diff-Farbe for the Compare Mode and the merge", async () => {
  await step("„Neues Projekt“; a floor slab with a terrace, the outer walls with „Rechteck“ and three partition walls; a Model Commit", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    const plan = await mainPlan();
    await plan.waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
    await chooseLeftTab(browser(), "Git");
    // The right panel makes room for the plan.
    await panelSwitch(browser(), "Rechtes Panel").click();
    await browser().$("aside.shell-right").waitForDisplayed({ reverse: true });

    await chooseTool("Decke");
    await methodButton(browser(), "Rechteck").click();
    await plan.click(px(SLAB_CORNERS[0]));
    await plan.click(px(SLAB_CORNERS[1]));
    await expectHistory({ undo: "Decke anlegen", redo: null });

    await chooseTool("Wand");
    await methodButton(browser(), "Rechteck").click();
    await plan.click(px(HOUSE_CORNERS[0]));
    await plan.click(px(HOUSE_CORNERS[1]));
    await expectHistory({ undo: "Wände anlegen", redo: null });
    await methodButton(browser(), "Einzeln").click();
    for (const wall of PARTITIONS) {
      await plan.click(px(wall.start));
      await plan.click(px(wall.end));
      await expect.poll(() => existsSync(recordPath(wall.id)), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    }
    expect(axisOf(MOVED.id)).toEqual([[-3, 0], [-3, 2]]);
    expect(wallRecord(THICKER.id).parameters).toMatchObject(DRAWN_VALUES);
    await chooseTool("Auswahl");
    await modelCommit("Erdgeschoss mit Terrasse");
  });

  await step(`„Neuer Branch…“ ${VARIANT}: the middle partition wall gets ${VARIANT_VALUES.thickness} m thick and ${VARIANT_VALUES.height} m high, a wall shields the terrace; a Model Commit, and back to ${MAIN}`, async () => {
    await gitPanel().$('button[aria-label="Neuer Branch…"]').click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The field „Name“; „Kürzel“ under it takes the Branch Code the core suggests (#455).
    await dialog.$$("input")[0].setValue(VARIANT);
    const create = dialog.$("button=Anlegen");
    await expect.poll(() => create.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await create.click();
    await dialog.waitForExist({ reverse: true });
    await expectCurrentBranch(VARIANT);

    const plan = await mainPlan();
    await chooseTool("Wand");
    await plan.click(px(SCREEN.start));
    await plan.click(px(SCREEN.end));
    await expect.poll(branchWalls, { timeout: WAIT_TIMEOUT_MS }).toHaveLength(1);
    [screenId] = branchWalls();
    expect(axisOf(screenId)).toEqual(SCREEN_AXIS);

    await chooseTool("Auswahl");
    await selectAt(plan, px(THICKER.body), THICKER.id);
    for (const [label, key] of [["Dicke", "thickness"], ["Höhe", "height"]] as const) {
      const field = browser().$(`[role="group"][aria-label="Infobox"] input[aria-label="${label}"]`);
      await field.waitForDisplayed();
      await typeOver(field, VARIANT_VALUES[key]);
      await browser().keys(Key.Enter);
      await expect
        .poll(() => wallRecord(THICKER.id).parameters[key], { timeout: WAIT_TIMEOUT_MS })
        .toBe(Number(VARIANT_VALUES[key]));
    }
    await modelCommit("Windschutz an der Terrasse");

    await openBranchList();
    await branchOption(MAIN).click();
    await expectCurrentBranch(MAIN);
    await expect.poll(branchWalls, { timeout: WAIT_TIMEOUT_MS }).toEqual([]);
    expect(wallRecord(THICKER.id).parameters).toMatchObject(DRAWN_VALUES);
  });

  await step(`1. in the view on ${VARIANT} a double click on the partition wall opens „Einstellungen“ with its values there, „Nur lesbar: ${VARIANT}“; no field takes a change, „Schließen“ is the only button`, async () => {
    await chooseFromBranchMenu(VARIANT, "View auf Branch öffnen");
    const plan = await viewPlan();
    await plan.waitForDisplayed();
    // The first click selects, once the scene of the branch is there; then the double click.
    await selectAt(plan, px(THICKER.body), THICKER.id);
    await doubleClick(plan, px(THICKER.body));
    const dialog = await browser().$("dialog[open]").getElement();
    await dialog.waitForDisplayed();
    expect(await dialog.$("h3").getText()).toBe("Einstellungen");
    const height = dialog.$('input[aria-label="Höhe (m)"]');
    await height.waitForDisplayed();
    expect(await dialog.$('[role="note"]').getText()).toBe(`Nur lesbar: ${VARIANT}`);
    // The values of the branch; the wall of the open project has 0.24 and 2.80 m.
    expect(await height.getValue()).toBe(VARIANT_VALUES.height);
    expect(await dialog.$('input[aria-label="Dicke (m)"]').getValue()).toBe(VARIANT_VALUES.thickness);

    const fields = await fieldsOf(dialog);
    expect(fields.length).toBeGreaterThan(5);
    expect(fields.filter(({ locked }) => !locked)).toEqual([]);
    const buttons = await dialog.$$("button").getElements();
    const enabled: string[] = [];
    for (const button of buttons) {
      if (await button.isEnabled()) {
        enabled.push(await button.getText());
      }
    }
    expect(enabled).toEqual(["Schließen"]);
    await savePicture("1-einstellungen-nur-lesbar");

    // Typing into a field and Enter leave everything as it is.
    await height.click();
    await browser().keys([Key.Ctrl, "a"]);
    await browser().keys("9");
    await browser().keys(Key.Enter);
    expect(await height.getValue()).toBe(VARIANT_VALUES.height);
    expect(await fieldsOf(dialog)).toEqual(fields);
    await dialog.$("button=Schließen").click();
    await dialog.waitForExist({ reverse: true });
    expect(git("status", "--porcelain")).toBe("");
    expect(git("show", `${VARIANT}:objects/${THICKER.id}/object.json`)).toContain('"height": 3.2');
    expect(wallRecord(THICKER.id).parameters).toMatchObject(DRAWN_VALUES);
  });

  await step(`2. „Markierungsbereich“ around ${MOVED.id} and ${THICKER.id}; with ${MOVED.id} and ${OUTSIDE.id} selected „Verschieben“ moves only ${MOVED.id}, by 0.6 m`, async () => {
    await openMainPlan();
    const plan = await mainPlan();
    await readFrame(plan);
    const others = [...OUTER_WALLS, THICKER.id, OUTSIDE.id];
    const before = new Map(others.map((id) => [id, wallFile(id)]));

    await chooseTool("Markierungsbereich");
    await expectHint("Markierungsbereich: erste Ecke klicken oder ein Rechteck ziehen.");
    await plan.click(px(MARQUEE_CORNERS[0]));
    await expectHint("Markierungsbereich: gegenüberliegende Ecke klicken, Escape bricht ab.");
    await plan.click(px(MARQUEE_CORNERS[1]));

    await chooseTool("Auswahl");
    await selectAt(plan, px(MOVED.body), MOVED.id);
    await movePointer(plan, px(OUTSIDE.body), { hold: Key.Shift });
    await clickPointer(plan, px(OUTSIDE.body));
    await release(Key.Shift);
    await expectHint(/2/);
    await savePicture("2a-markierungsbereich-vorher");

    await plan.click(px(MOVED.body));
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    // The first digit opens the fields „Länge“ and „Winkel“ at the pointer.
    await movePointer(plan, px(MOVE.towards));
    await browser().keys([...MOVE.length]);
    await browser().keys(Key.Tab);
    await browser().keys(MOVE.angle);
    await browser().keys(Key.Enter);
    await expectHistory({ undo: "Verschieben", redo: null });
    await savePicture("2b-markierungsbereich-nachher");

    const [start, end] = axisOf(MOVED.id);
    expect(start[0]).toBeCloseTo(-2.4, 6);
    expect(start[1]).toBeCloseTo(0, 6);
    expect(end[0]).toBeCloseTo(-2.4, 6);
    expect(end[1]).toBeCloseTo(2, 6);
    // The selected wall outside, the one in it that is not selected and the outer walls stay.
    for (const [id, file] of before) {
      expect(wallFile(id), `the file of ${id}`).toBe(file);
    }
    expect(git("status", "--porcelain").trimEnd()).toBe(` M objects/${MOVED.id}/object.json`);

    // Escape drops the selection, then the Markierungsbereich, which also limits the tab 3D.
    await browser().keys(Key.Escape);
    await browser().keys(Key.Escape);
    await modelCommit("Trennwand versetzt");
  });

  await step(`3. the slab gets „${TOP_SURFACE}“ on top, „${BOTTOM_SURFACE}“ below and the Konturstift ${PEN.number}: the panel „Git“ names just these fields`, async () => {
    const plan = await mainPlan();
    await chooseTool("Auswahl");
    await selectAt(plan, px(ON_TERRACE), SLAB_ID);
    await browser().keys([Key.Ctrl, "t"]);
    const dialog = await browser().$("dialog[open]").getElement();
    await dialog.waitForDisplayed();
    const pen = dialog.$('select[aria-label="Konturstift"]');
    await pen.waitForDisplayed();
    await pen.selectByAttribute("value", String(PEN.number));
    await dialog.$('input[aria-label="Seiten einzeln"]').click();
    for (const [side, surface] of [["Oben", TOP_SURFACE], ["Unten", BOTTOM_SURFACE]] as const) {
      const choice = dialog.$(`select[aria-label="${side}"]`);
      await choice.waitForDisplayed();
      await choice.selectByVisibleText(surface);
    }
    await savePicture("3a-einstellungen-der-decke");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    const parameters = readRecord<{ parameters: Record<string, unknown> }>(
      path.join("objects", SLAB_ID, "object.json"),
    ).parameters;
    expect(parameters.cutContourPen).toBe(PEN.number);
    expect(parameters.sideSurfaces).toEqual({
      top: surfaceId(TOP_SURFACE),
      bottom: surfaceId(BOTTOM_SURFACE),
    });

    const changes = gitPanel().$('ul[aria-label="Working Changes"]');
    await expect
      .poll(() => changes.$$(".git-change-title").map((title) => title.getText()), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([`Decke ${SLAB_ID}`]);
    await changes.$(`button[aria-label="Parameter von ${SLAB_ID}"]`).click();
    const fields = changes.$(`ul[aria-label="Parameter von ${SLAB_ID}"]`).$$("li");
    const texts = await fields.map((field) => field.getText());
    expect(texts.map((text) => text.split(":")[0]).sort()).toEqual(["Konturstift", "Oben", "Unten"]);
    expect(texts.find((text) => text.startsWith("Konturstift"))).toMatch(new RegExp(`→ ${PEN.number}$`));

    // The floor plan draws the contour in the red of the pen, which nothing else in it has.
    // The first Escape drops what the click kept for the track lines, the second the selection.
    await browser().keys(Key.Escape);
    await browser().keys(Key.Escape);
    await browser()
      .$('[role="group"][aria-label="Infobox"]')
      .waitForDisplayed({ reverse: true });
    await expect.poll(async () => (await coloursIn(plan, [PEN.colour])).exact[PEN.colour], {
      timeout: WAIT_TIMEOUT_MS,
    }).toBeGreaterThan(500);
    await savePicture("3b-decke-im-grundriss");
  });

  await step(`the tab 3D shows „${TOP_SURFACE}“ on the terrace from above and „${BOTTOM_SURFACE}“ from below; a Model Commit`, async () => {
    const state = await projectState<State>();
    const faces = state.allStoreysScene.meshes
      .filter(({ entityId }) => entityId === SLAB_ID)
      .flatMap(({ groups }) => groups);
    const surfaceOf = (name: string) => faces.find((face) => face.name === name)?.surfaceId;
    expect(surfaceOf("top")).toBe(surfaceId(TOP_SURFACE));
    expect(surfaceOf("bottom")).toBe(surfaceId(BOTTOM_SURFACE));

    await browser().$("button.shell-tab=3D · main").click();
    const view = await browser().$('[role="img"][aria-label="3D"]').getElement();
    await view.waitForDisplayed();
    await orbit(view, 25);
    const above = await coloursIn(view, []);
    await savePicture("3c-decke-von-oben");
    // From 40° above to 25° below the slab.
    await orbit(view, -140);
    const below = await coloursIn(view, []);
    await savePicture("3d-decke-von-unten");
    // The hue of „Mauerwerk“ is 28°, that of „Dämmung“ 50°.
    expect(above.brick, "brick from above").toBeGreaterThan(10 * above.insulation);
    expect(above.brick, "brick from above").toBeGreaterThan(5_000);
    expect(below.insulation, "insulation from below").toBeGreaterThan(10 * below.brick);
    expect(below.insulation, "insulation from below").toBeGreaterThan(5_000);
    await modelCommit("Decke mit Klinker und Dämmung");
  });

  await step(`4. the view on ${VARIANT} with „Vergleich“ against ${MAIN} and the views of „In ${MAIN} mergen“ draw the new wall in the same colour „Hinzugefügt“`, async () => {
    await openViewPlan();
    const compare = view().$('[role="group"][aria-label="Vergleich"]');
    await compare.$(namedButton("Vergleich")).click();
    const base = compare.$('select[aria-label="Basis"]');
    await base.waitForDisplayed();
    await base.selectByAttribute("value", `branch:${MAIN}`);
    // „Geändert violett“: only what was added has the colour „Hinzugefügt“.
    await compare.$(namedButton("Geändert violett")).click();
    await expect
      .poll(async () => (await invoke<Marks>("compare_scene", {
        storeyId: STOREY_ID,
        base: { kind: "branch", name: MAIN },
        branch: VARIANT,
      })).marks.filter(({ change }) => change === "added"), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([{ entityId: screenId, change: "added" }]);
    await expectAdded(await viewPlan(), ADDED, NEW_ADDED);
    await savePicture("4a-vergleich");

    await chooseFromBranchMenu(VARIANT, `In ${MAIN} mergen`);
    await mergePlan(`Grundriss ${INCOMING_VIEW}`).waitForDisplayed();
    const scene = await invoke<{ incoming: Marks }>("merge_scene", { storeyId: STOREY_ID });
    expect(scene.incoming.marks.filter(({ change }) => change === "created")).toEqual([
      { entityId: screenId, change: "created", confirmed: false },
    ]);
    await expectAdded(await mergePlan(`Grundriss ${INCOMING_VIEW}`), ADDED, NEW_ADDED);
    await savePicture("4b-merge");
  });

  await step(`„Hinzugefügt“ ${NEW_ADDED} in „Einstellungen › Arbeitsumgebung“ colours the wall anew in the open merge and in the Compare Mode`, async () => {
    await chooseFromMenu(browser(), "Einstellungen", "Arbeitsumgebung");
    const dialog = await browser().$("dialog[open]").getElement();
    await dialog.waitForDisplayed();
    const added = dialog.$('input[aria-label="Hinzugefügt"]');
    expect(await added.getValue()).toBe(ADDED);
    await chooseColour(await added.getElement(), NEW_ADDED);
    expect(await added.getValue()).toBe(NEW_ADDED);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    await expectAdded(await mergePlan(`Grundriss ${INCOMING_VIEW}`), NEW_ADDED, ADDED);
    await savePicture("4c-merge-neue-farbe");
    await openViewPlan();
    await expectAdded(await viewPlan(), NEW_ADDED, ADDED);
    await savePicture("4d-vergleich-neue-farbe");
  });

  await step("the merge brings both together: the wall at the terrace, the thicker partition wall, the moved one and the slab with its Surfaces", async () => {
    await browser().$(`button.shell-tab=Merge ${VARIANT} → ${MAIN}`).click();
    const list = browser().$("aside.shell-left .merge-panel");
    await list.waitForDisplayed();
    await list.$("button=Alle behalten").click();
    await expect
      .poll(() => list.$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toMatch(/^Schritt 2 · /);
    await list.$("button=Alle ohne Widerspruch übernehmen").click();
    await expect
      .poll(() => list.$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("Ergebnis");
    await mergeViews().$('[role="group"][aria-label="Ergebnis"]').$("select.merge-plan-view").selectByVisibleText("3D");
    await mergePlan("3D Ergebnis").waitForDisplayed();
    await savePicture("4e-merge-ergebnis");
    await list.$("button=Merge abschließen").click();
    await list.waitForExist({ reverse: true });
    await expectCurrentBranch(MAIN);

    expect(git("log", "-1", "--format=%s").trim()).toBe(MERGE_COMMIT);
    expect(git("status", "--porcelain")).toBe("");
    expect(axisOf(SCREEN_MAIN_ID)).toEqual(SCREEN_AXIS);
    expect(wallRecord(THICKER.id).parameters).toMatchObject({ thickness: 0.36, height: 3.2 });
    expect(axisOf(MOVED.id)[0][0]).toBeCloseTo(-2.4, 6);
    expect(
      readRecord<{ parameters: Record<string, unknown> }>(path.join("objects", SLAB_ID, "object.json")).parameters
        .sideSurfaces,
    ).toEqual({ top: surfaceId(TOP_SURFACE), bottom: surfaceId(BOTTOM_SURFACE) });
  });

  passed = true;
});

/** The parts of the project state the demo reads. */
interface State {
  allStoreysScene: {
    meshes: { entityId: string; groups: { name: string; surfaceId: string | null }[] }[];
  };
}

/** The marks of a comparison or of a side of a merge. */
interface Marks {
  marks: { entityId: string; change: string }[];
}

/** Calls the operation `command` of the backend in the window of the app. */
async function invoke<T>(command: string, args: Record<string, unknown>): Promise<T> {
  return browser().execute(
    (name, given) => {
      const internals = (window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }).__TAURI_INTERNALS__;
      return internals.invoke(name, given);
    },
    command,
    args,
  ) as Promise<T>;
}

/** What {@link coloursIn} counts in a picture, in pixels. */
interface Colours {
  /** The pixels of each colour asked for, exactly in it. */
  exact: Record<string, number>;
  /** The pixels in the shades of the Surfaces „Mauerwerk“ and „Dämmung“, by hue. */
  brick: number;
  insulation: number;
}

/** Takes a picture of `element` and counts the colours in it: `exact` ones and by hue. */
async function coloursIn(element: WebdriverIO.Element, exact: readonly string[]): Promise<Colours> {
  const picture = await browser().takeElementScreenshot(element.elementId);
  return browser().execute(
    async (png, wanted) => {
      const image = new Image();
      image.src = `data:image/png;base64,${png}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      const counts = new Map<number, number>();
      let brick = 0;
      let insulation = 0;
      for (let at = 0; at < data.length; at += 4) {
        const [red, green, blue] = [data[at], data[at + 1], data[at + 2]];
        const colour = red * 65536 + green * 256 + blue;
        counts.set(colour, (counts.get(colour) ?? 0) + 1);
        const range = red - blue;
        // Yellow to red: red leads, blue is least; the hue is 60° × (green − blue) / range.
        if (red >= green && green >= blue && range > 0.2 * red) {
          const hue = (60 * (green - blue)) / range;
          if (hue > 15 && hue < 38) {
            brick += 1;
          } else if (hue > 42 && hue < 60) {
            insulation += 1;
          }
        }
      }
      return {
        exact: Object.fromEntries(
          wanted.map((colour) => [colour, counts.get(parseInt(colour.slice(1), 16)) ?? 0]),
        ),
        brick,
        insulation,
      };
    },
    picture,
    [...exact],
  );
}

/** Waits until `plan` draws lines in the colour `shown` and nothing in `other`. */
async function expectAdded(plan: WebdriverIO.Element, shown: string, other: string): Promise<void> {
  await expect
    .poll(
      async () => {
        const { exact } = await coloursIn(plan, [shown, other]);
        // The long sides of the wall of 6 m alone are some hundred pixels.
        return { shown: exact[shown] > 200, other: exact[other] };
      },
      { timeout: WAIT_TIMEOUT_MS },
    )
    .toEqual({ shown: true, other: 0 });
}

/** Leaves a picture of the whole window as `name` in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}

/** Every field of `dialog` with what it shows and whether it is locked. */
async function fieldsOf(
  dialog: WebdriverIO.Element,
): Promise<{ label: string | null; value: string; locked: boolean }[]> {
  return browser().execute(
    (element) =>
      Array.from(
        (element as unknown as HTMLElement).querySelectorAll<HTMLInputElement | HTMLSelectElement>("input, select"),
        (field) => ({
          label: field.getAttribute("aria-label"),
          value: field instanceof HTMLInputElement && field.type === "checkbox" ? String(field.checked) : field.value,
          // `readonly` locks only a field to type in, no checkbox and no colour.
          locked:
            field.disabled ||
            (field instanceof HTMLInputElement && field.readOnly && !["checkbox", "color"].includes(field.type)),
        }),
      ),
    dialog,
  );
}

/**
 * Chooses `colour` in the colour field `field`, as the colour picker of the system does, which a
 * WebDriver test cannot reach.
 */
async function chooseColour(field: WebdriverIO.Element, colour: string): Promise<void> {
  await browser().execute(
    (element, value) => {
      const input = element as unknown as HTMLInputElement;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    },
    field,
    colour,
  );
}

/** Drags in the 3D view by `dy` px: down turns the camera up, up turns it down below the model. */
async function orbit(view: WebdriverIO.Element, dy: number): Promise<void> {
  await browser()
    .action("pointer")
    .move({ origin: view, x: 0, y: -Math.round(dy / 2) })
    .down()
    .move({ origin: view, x: 0, y: Math.round(dy / 2), duration: 200 })
    .up()
    .perform();
}

/** Finds out what `plan` shows, from the coordinates in the status bar at two of its places. */
async function readFrame(plan: WebdriverIO.Element): Promise<void> {
  const coordinates = async (offset: { x: number; y: number }) => {
    await movePointer(plan, offset);
    const text = await browser().$(".statusbar-coordinates").getText();
    const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
    if (match === null) {
      throw new Error(`the status bar shows no coordinates but „${text}“`);
    }
    return { x: Number(match[1]), y: Number(match[2]) };
  };
  const reach = 200;
  const left = await coordinates({ x: -reach, y: 0 });
  const right = await coordinates({ x: reach, y: 0 });
  frame = {
    x: (left.x + right.x) / 2,
    y: (left.y + right.y) / 2,
    pixelsPerMetre: (2 * reach) / (right.x - left.x),
  };
}

/** A double click into `plan`, `offset` px from its middle. */
async function doubleClick(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<void> {
  await browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x, y: offset.y })
    .down()
    .up()
    .pause(50)
    .down()
    .up()
    .perform();
}

/** The view on `windschutz`: its floor plan and head. */
function view(): ChainablePromiseElement {
  return browser().$(".branch-floor-plan");
}

/** The floor plan in the view on `windschutz`, named by the title of its tab. */
async function viewPlan(): Promise<WebdriverIO.Element> {
  return browser().$(`[role="img"][aria-label="Grundriss Erdgeschoss · ${VARIANT}"]`).getElement();
}

/**
 * The floor plan of the Erdgeschoss of the current branch, named by the title of its tab; the
 * title may name the branch („· main“), the view on `windschutz` is another one.
 */
async function mainPlan(): Promise<WebdriverIO.Element> {
  return browser()
    .$(`[role="img"][aria-label="Grundriss Erdgeschoss"], [role="img"][aria-label="Grundriss Erdgeschoss · ${MAIN}"]`)
    .getElement();
}

/** Shows the tab of the floor plan of the current branch. */
async function openMainPlan(): Promise<void> {
  await clickPlanTab((title) => !title.includes(VARIANT));
  await (await mainPlan()).waitForDisplayed();
}

/** Shows the tab of the view on `windschutz`. */
async function openViewPlan(): Promise<void> {
  await clickPlanTab((title) => title.includes(VARIANT));
  await (await viewPlan()).waitForDisplayed();
}

/** Clicks the tab of a floor plan of the Erdgeschoss whose title `matches`. */
async function clickPlanTab(matches: (title: string) => boolean): Promise<void> {
  for (const tab of await browser().$$("button.shell-tab").getElements()) {
    // The name as written, not as shown: CSS may put the tabs in capitals.
    const title = String(await tab.getProperty("textContent"));
    if (title.startsWith("Grundriss Erdgeschoss") && matches(title)) {
      await tab.click();
      return;
    }
  }
  throw new Error("no such tab of a floor plan");
}

/** The views of the merge in its tab in the middle (#378). */
function mergeViews(): ChainablePromiseElement {
  return browser().$(".shell-tabpanel .merge-plans");
}

/** The floor plan or 3D view `label` of the merge, e.g. „Grundriss Ergebnis“. */
function mergePlan(label: string): ChainablePromiseElement {
  return mergeViews().$(`[role="img"][aria-label="${label}"]`);
}

/** The panel „Git“ at the left (#376): the branch button, the Working Changes, the history. */
function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/** The entry `name` of the list of the branch button. */
function branchOption(name: string): ChainablePromiseElement {
  return gitPanel().$('ul[role="listbox"][aria-label="Branches"]').$(`li.git-branch-option*=${name}`);
}

/** Folds out the list of the branch button, unless it is. */
async function openBranchList(): Promise<void> {
  const list = gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
  if (!(await list.isExisting())) {
    await gitPanel().$("button.git-branch-button").click();
  }
  await list.waitForDisplayed();
}

/** Waits until the branch button names `name` as the current branch. */
async function expectCurrentBranch(name: string): Promise<void> {
  await expect
    .poll(() => gitPanel().$("button.git-branch-button").getAttribute("aria-label"), { timeout: WAIT_TIMEOUT_MS })
    .toBe(`Aktueller Branch: ${name}`);
}

/**
 * Opens the context menu of the branch `name` in the list of the branch button and chooses
 * `entry`. Right after a Model Commit the branches load anew, and a right click in that moment
 * may open no menu (#371): it clicks again until the menu is there.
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

/** A Model Commit from the panel „Git“ (#374); nothing is left to commit afterwards. */
async function modelCommit(title: string): Promise<void> {
  const field = gitPanel().$('input[aria-label="Titel"]');
  await field.setValue(title);
  expect(await field.getValue()).toBe(title);
  // A click on the button while it is disabled would do nothing, without an error.
  const commit = gitPanel().$("button.git-commit-button");
  await commit.waitForEnabled();
  await commit.click();
  await gitPanel().$(`p[role="status"]=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  expect(git("status", "--porcelain")).toBe("");
}

/** The walls with a Branch ID in the project folder; the app writes the folder before the record. */
function branchWalls(): string[] {
  return readdirSync(path.join(projectFolder, "objects")).filter(
    (name) => name.startsWith("wall~") && existsSync(recordPath(name)),
  );
}

/** The path of the record of the wall `entityId` in the project folder. */
function recordPath(entityId: string): string {
  return path.join(projectFolder, "objects", entityId, "object.json");
}

/** The ID of the Surface `name` in `cad/surfaces.json`. */
function surfaceId(name: string): string {
  const { entries } = JSON.parse(readFileSync(path.join(projectFolder, "cad", "surfaces.json"), "utf8")) as {
    entries: { id: string; name: string }[];
  };
  const entry = entries.find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/surfaces.json has no entry „${name}“`);
  }
  return entry.id;
}

/** XPath of the button `name`, whether it is a text button or a symbol with an accessible name. */
function namedButton(name: string): string {
  return `.//button[@aria-label="${name}" or normalize-space(.)="${name}"]`;
}
