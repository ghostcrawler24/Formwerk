/**
 * End-to-end test of the „Fertig, wenn“ demo of M6 in the running desktop app (ADR 0001,
 * Seam D, #613): new project → „Treppe“ says that there is no Storey above → „Obergeschoss“
 * inserted in the popup „Geschosse“ → a straight, an L and a U stair drawn in the Erdgeschoss →
 * each shows in the floor plan its break line at the cut height, its Walking Line and its part
 * beyond the break line dashed → the settings dialog of the straight stair: „Laufbreite“ 1.20 m,
 * „Wangentreppe“, „Handlauf“, „Stufennummern“ → its quantities in the panel „Bauteile“ → the
 * three in 3D → the Pet Palette of the L stair moves a point of its Walking Line and changes its
 * width → a winder stair and a spiral stair (two clicks: Antritt, then centre), both said to be
 * experimental → „Rückgängig“ takes both back and „Wiederholen“ brings them again → in the
 * Obergeschoss a slab with a cut-out over the straight stair, drawn by hand → a higher
 * Erdgeschoss, which the stairs follow, and back → Model Commit.
 *
 * What it reads outside the window it reads from the project folder (the files of the stairs and
 * of the slab, `tool-presets.json`, Git) and from the backend of the app (`project_state`, the
 * scenes the floor plan and the tab 3D draw). The pictures of the steps go to `target/demo-m6/`.
 * Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseFromMenu, methodButton, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  bindDemo,
  browser,
  chooseTool,
  clickPoints,
  expectHint,
  expectHistory,
  floorPlan,
  geometriesOf,
  git,
  modelCommit,
  projectState,
  readFrame,
  readRecord,
  selectAt,
  typeOver,
} from "./support";

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m6/", import.meta.url));

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M6";

/** The author of the Model Commit, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

const GROUND = "Erdgeschoss";
const UPPER = "Obergeschoss";
const GROUND_ID = "storey-ground";
const UPPER_ID = "storey-001";

/** A point in the plan, x and y in metres. */
interface PlanPoint {
  x: number;
  y: number;
}

/** A point of a Walking Line in the files and the scene. */
type Point = [number, number];

/** Everything the demo draws lies in this box; the plans are moved and scaled until they show it. */
const EXTENT: readonly PlanPoint[] = [{ x: -5, y: -4.8 }, { x: 5, y: 4.5 }];

// The Walking Lines. Each stair climbs the 3 m of the Erdgeschoss in 18 risers.
const STRAIGHT = { id: "stair-001", line: [[-4.5, -4], [0, -4]] as Point[] };
const L_STAIR = { id: "stair-002", line: [[-4.5, -2], [-1.5, -2], [-1.5, 1]] as Point[] };
const U_STAIR = { id: "stair-003", line: [[-4.5, 2.2], [-1.5, 2.2], [-1.5, 3.4], [-4.5, 3.4]] as Point[] };
const WINDER = { id: "stair-004", line: [[1.5, -2], [4, -2], [4, 0.5]] as Point[] };
/** The Antritt and the centre: a radius of 0.7 m leaves a column of 0.2 m. */
const SPIRAL = { id: "stair-005", line: [[3.7, 2.5], [3, 2.5]] as Point[] };
const FIRST_STAIRS = [STRAIGHT, L_STAIR, U_STAIR] as const;

/** On the runs, beside the Walking Line and the edges, where a click selects the stair. */
const ON_STRAIGHT: PlanPoint = { x: -1, y: -3.75 };
const ON_L: PlanPoint = { x: -3, y: -1.75 };

/** Where the Austritt of the L stair goes, and the edge of its first run before and after. */
const L_END: PlanPoint = { x: -1.5, y: 1 };
const L_NEW_END: PlanPoint = { x: -1.5, y: 1.3 };
const L_EDGE: PlanPoint = { x: -3, y: -2.5 };
const L_NEW_EDGE: PlanPoint = { x: -3, y: -2.6 };

// The slab of the Obergeschoss and its cut-out over the straight stair, 1.20 m wide.
const SLAB_ID = "slab-001";
const SLAB_CORNERS = [{ x: -5, y: -4.8 }, { x: 5, y: 4.5 }] as const;
const CUTOUT_CORNERS = [{ x: -3, y: -4.6 }, { x: 0, y: -3.4 }] as const;
const IN_SLAB: PlanPoint = { x: 0.5, y: -1 };

/**
 * Where the break line of a stair running along x from `x = -4.5` crosses it: the stair reaches
 * the cut height 1.1 m at 1.1 / riser − 1 = 5.6 goings, of 4.5 / 17 m for the straight stair and of
 * 0.3125 m for the first run of the L and the U stair.
 */
const BREAK_X: Readonly<Record<string, number>> = {
  [STRAIGHT.id]: -4.5 + (5.6 * 4.5) / 17,
  [L_STAIR.id]: -4.5 + 5.6 * 0.3125,
  [U_STAIR.id]: -4.5 + 5.6 * 0.3125,
};

/** The numbers 1 to 17 of the treads of the straight stair, one polyline per digit. */
const DIGITS = 25;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m6-"));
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
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M6: a straight, an L and a U stair with break line and numbers, changed in the settings dialog and the Pet Palette, seen in 3D, with a cut-out drawn by hand above; a winder and a spiral stair, both experimental", async () => {
  await step("„Neues Projekt“, „Rasterfang“ on and „Fang“ off; „Treppe“ says that no Storey lies above the Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    for (const [name, on] of [["Rasterfang", true], ["Fang", false]] as const) {
      const button = snapButton(browser(), name);
      await button.click();
      expect(await button.getAttribute("aria-pressed"), name).toBe(String(on));
    }
    await chooseTool("Treppe");
    await expectHint(/^Über „Erdgeschoss“ gibt es kein Geschoss, zu dem eine Treppe führen kann\./);
    await savePicture("0-hinweis-ohne-obergeschoss");
    await chooseTool("Auswahl");
  });

  await step("the popup „Geschosse“ inserts „Obergeschoss“ above the Erdgeschoss", async () => {
    await chooseFromMenu(browser(), "Projekt", "Geschosse");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("button=Darüber einfügen").click();
    await typeOver(dialog.$('tbody tr:nth-child(1) input[aria-label="Name"]'), UPPER);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Geschosse ändern", redo: null });
    await openPlan(GROUND);
  });

  await step("„Treppe“ with „Einzeln“ draws a straight, an L and a U stair up to the Obergeschoss, each ended with Enter", async () => {
    await chooseTool("Treppe");
    await waitForInfobox();
    expect(await methodButton(browser(), "Einzeln").getAttribute("aria-pressed")).toBe("true");
    await expectHint("Treppe bis Obergeschoss: Laufbreite 1.00 m. Antritt klicken.");
    for (const [index, stair] of FIRST_STAIRS.entries()) {
      const plan = await floorPlan();
      await clickPoints(plan, ...(await offsets(plan, stair.line.map(point))));
      if (stair === STRAIGHT) {
        await expectHint(/18 × 0\.167 m, Auftritt 0\.265 m\. Nächsten Punkt klicken; Doppelklick oder Enter beendet/);
        await savePicture("1a-vorschau");
      }
      await browser().keys(Key.Enter);
      await expectStairs(index + 1);
      await expectHistory({ undo: "Treppe anlegen", redo: null });
      const record = stairRecord(stair.id);
      expect(record.type).toBe("stair");
      expect(record.placement.walkingLine).toEqual(stair.line);
      expect(record.references).toMatchObject({ baseStorey: GROUND_ID, topStorey: UPPER_ID });
      expect(record.parameters).toMatchObject({ form: "landing", width: 1, construction: "solid" });
    }
    await chooseTool("Auswahl");
    // The list of the components follows the scene a moment later.
    await expect
      .poll(() => browser().$$("button.component-list-quantities").length, { timeout: WAIT_TIMEOUT_MS })
      .toBe(FIRST_STAIRS.length);
    await savePicture("1b-drei-treppen");
  });

  await step("the floor plan shows of each the break line at 1.1 m, the dot and the Walking Line with its arrow, the part beyond dashed, no numbers", async () => {
    for (const stair of FIRST_STAIRS) {
      const { breakLines, solid, dashed, dots } = await stairPlan(stair.id);
      expect(breakLines, stair.id).toHaveLength(1);
      expect(Math.abs(meanX(breakLines[0]!) - BREAK_X[stair.id]!), `break line of ${stair.id}`).toBeLessThan(0.15);
      expect(dots, `dot of ${stair.id}`).toBe(1);
      // The Walking Line starts solid at the Antritt and goes on dashed beyond the break line.
      expect(solid.some((line) => near(line[0]!, stair.line[0]!)), `Walking Line of ${stair.id}`).toBe(true);
      expect(dashed.length, `dashed lines of ${stair.id}`).toBeGreaterThan(0);
      // Walking Line and arrow only: a handful of lines, not one per digit.
      expect(solid.length, `solid lines of ${stair.id}`).toBeLessThan(5);
      // The arrow at the Austritt.
      const end = stair.line.at(-1)!;
      expect(
        [...solid, ...dashed].some((line) => line.some((at) => near(at, end))),
        `arrow of ${stair.id}`,
      ).toBe(true);
    }
  });

  await step("the settings dialog of the straight stair (Strg+T): „Laufbreite“ 1.20 m, „Wangentreppe“, „Handlauf“ and „Stufennummern“ change its file and the floor plan", async () => {
    const solidBefore = (await stairPlan(STRAIGHT.id)).solid.length;
    const plan = await floorPlan();
    const pictureBefore = await planPicture(plan);
    await selectAt(plan, (await offsets(plan, [ON_STRAIGHT]))[0], STRAIGHT.id);
    await browser().keys([Key.Ctrl, "t"]);
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    const width = dialog.$('input[aria-label="Laufbreite (m)"]');
    await width.waitForDisplayed();
    await typeOver(width, "1.20");
    await dialog.$('select[aria-label="Konstruktionsart"]').selectByAttribute("value", "stringer");
    await dialog.$('select[aria-label="Seite der Wange"]').waitForDisplayed();
    for (const name of ["Handlauf", "Stufennummern"]) {
      const box = dialog.$(`input[aria-label="${name}"]`);
      await box.click();
      expect(await box.isSelected(), name).toBe(true);
    }
    await savePicture("2a-einstellungen");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(stairRecord(STRAIGHT.id).parameters).toMatchObject({
      width: 1.2,
      construction: "stringer",
      handrail: { enabled: true },
      plan: { numbers: true },
    });
    // One line per digit more; the other stairs keep none.
    expect((await stairPlan(STRAIGHT.id)).solid.length).toBe(solidBefore + DIGITS);
    expect((await stairPlan(L_STAIR.id)).solid.length).toBeLessThan(5);
    await browser().keys(Key.Escape);
    await expectHint("Bereit.");
    await browser().$('[role="group"][aria-label="Infobox"]').waitForDisplayed({ reverse: true });
    expect(await planPicture(await floorPlan().getElement()), "the floor plan looks different").not.toBe(pictureBefore);
    await savePicture("2b-grundriss-mit-nummern");
  });

  await step("the panel „Bauteile“ shows of the stair its risers and its volume, and opens all its quantities", async () => {
    // Shown from the start in the tab „KI“ of the right side.
    const panel = browser().$(".component-list");
    await panel.waitForDisplayed();
    // The straight stair comes first; all three climb the 3 m in 18 risers.
    const line = panel.$$("button.component-list-quantities")[0]!;
    await expect.poll(() => line.getText(), { timeout: WAIT_TIMEOUT_MS }).toMatch(/^Steigungen 18 · Volumen \d+,\d\d m³$/);
    await line.click();
    const list = await panel.$(".component-list-quantity-list").getText();
    for (const label of ["Lauflänge", "Trittfläche", "Podestfläche", "Höhe", "Volumen"]) {
      expect(list).toContain(label);
    }
    // A straight stair has no landing.
    expect(list).toMatch(/Podestfläche\s+0,00 m²/);
    await savePicture("2c-mengen");
    await line.click();
  });

  await step("the tab 3D shows the three stairs from floor to floor: the straight one with stringers and handrail, L and U with waist and landing", async () => {
    await browser().$("button.shell-tab=3D · main").click();
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    const straight = await stairBody(STRAIGHT.id);
    expect(straight.faces).toEqual(expect.arrayContaining(["tread", "riser", "stringer-left", "stringer-right", "handrail"]));
    expect(straight.faces).not.toContain("soffit");
    expect(straight.bottom).toBeCloseTo(0, 3);
    // The handrail reaches above the upper floor.
    expect(straight.top).toBeGreaterThan(3.5);
    for (const stair of [L_STAIR, U_STAIR]) {
      const body = await stairBody(stair.id);
      expect(body.faces, stair.id).toEqual(expect.arrayContaining(["tread", "riser", "soffit", "landing-top", "landing-bottom"]));
      expect(body.bottom, stair.id).toBeCloseTo(0, 3);
      expect(body.top, stair.id).toBeCloseTo(3, 3);
    }
    await savePicture("3-drei-treppen-in-3d");
    await openPlan(GROUND);
  });

  await step("the Pet Palette of the L stair moves the last point of its Walking Line, the Undo Step „Punkt der Lauflinie verschieben“", async () => {
    await chooseTool("Auswahl");
    const plan = await floorPlan();
    await selectAt(plan, (await offsets(plan, [ON_L]))[0], L_STAIR.id);
    const [end, newEnd] = await offsets(plan, [L_END, L_NEW_END]);
    await plan.click(end);
    await expectHint(/Neue Lage des Punkts klicken, Escape bricht ab\./);
    const palette = browser().$('[role="toolbar"][aria-label="Pet Palette"]');
    await palette.waitForDisplayed();
    for (const name of ["Punkt der Lauflinie verschieben", "Knick löschen"]) {
      expect(await palette.$(`button[aria-label="${name}"]`).isExisting(), name).toBe(true);
    }
    await savePicture("4a-pet-palette");
    await plan.click(newEnd);
    await expectHistory({ undo: "Punkt der Lauflinie verschieben", redo: null });
    expect(stairRecord(L_STAIR.id).placement.walkingLine).toEqual([[-4.5, -2], [-1.5, -2], [-1.5, 1.3]]);
  });

  await step("a click on the edge of its first run and one 0.1 m beyond change its width to 1.20 m; the Walking Line stays", async () => {
    const plan = await floorPlan();
    const [edge, newEdge] = await offsets(plan, [L_EDGE, L_NEW_EDGE]);
    await plan.click(edge);
    await expectHint(/Neue Lage der Kante klicken oder Laufbreite tippen/);
    await plan.click(newEdge);
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    const record = stairRecord(L_STAIR.id);
    expect(record.parameters.width).toBe(1.2);
    expect(record.placement.walkingLine).toEqual([[-4.5, -2], [-1.5, -2], [-1.5, 1.3]]);
    // The landing reaches as far out as half the new width.
    const { dashed, solid } = await stairPlan(L_STAIR.id);
    expect(Math.max(...[...solid, ...dashed].flat().map(([x]) => x))).toBeCloseTo(-0.9, 3);
    await browser().keys(Key.Escape);
    await expectHint("Bereit.");
    await savePicture("4b-l-treppe-breiter");
  });

  await step("„Form“ „Gewendelt (experimentell)“ in the infobox of „Treppe“: the hint names the wound steps, the stair has no landing", async () => {
    await chooseTool("Treppe");
    await chooseForm("winder", "Gewendelt (experimentell)");
    const plan = await floorPlan();
    const [antritt, turn, austritt] = await offsets(plan, WINDER.line.map(point));
    await clickPoints(plan, antritt!);
    await expectHint(/an einem Knick liegen gewendelte Stufen \(experimentell\)/);
    await clickPoints(plan, turn!, austritt!);
    await browser().keys(Key.Enter);
    await expectStairs(4);
    const record = stairRecord(WINDER.id);
    expect(record.parameters.form).toBe("winder");
    expect(record.placement.walkingLine).toEqual(WINDER.line);
    const { faces } = await stairBody(WINDER.id);
    expect(faces).toEqual(expect.arrayContaining(["tread", "riser", "soffit"]));
    expect(faces).not.toContain("landing-top");
    await savePicture("5a-gewendelt");
  });

  await step("„Spindel (experimentell)“: two clicks, the Antritt and the centre, make a spiral stair round its column", async () => {
    await chooseForm("spiral", "Spindel (experimentell)");
    const plan = await floorPlan();
    const [antritt, centre] = await offsets(plan, SPIRAL.line.map(point));
    await clickPoints(plan, antritt!);
    await expectHint(/Mitte der Spindeltreppe \(experimentell\) klicken/);
    await clickPoints(plan, centre!);
    await expectStairs(5);
    const record = stairRecord(SPIRAL.id);
    expect(record.parameters.form).toBe("spiral");
    expect(record.placement.walkingLine).toEqual(SPIRAL.line);
    const body = await stairBody(SPIRAL.id);
    expect(body.faces).toEqual(expect.arrayContaining(["tread", "column"]));
    expect(body.bottom).toBeCloseTo(0, 3);
    await chooseTool("Auswahl");
    await savePicture("5b-spindel");
    await browser().$("button.shell-tab=3D · main").click();
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    await savePicture("5c-alle-in-3d");
    await openPlan(GROUND);
  });

  await step("„Rückgängig“ twice takes back spiral and winder stair, „Wiederholen“ twice brings their files back byte for byte", async () => {
    const files = [stairText(WINDER.id), stairText(SPIRAL.id)];
    for (const gone of [SPIRAL, WINDER]) {
      await browser().keys([Key.Ctrl, "z"]);
      await expect.poll(() => existsSync(stairFile(gone.id)), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
      expect((await stairPlan(gone.id)).dots, gone.id).toBe(0);
    }
    await savePicture("6-rueckgaengig");
    for (const [index, back] of [WINDER, SPIRAL].entries()) {
      await browser().keys([Key.Ctrl, Key.Shift, "z"]);
      await expect.poll(() => existsSync(stairFile(back.id)), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
      expect(stairText(back.id), back.id).toBe(files[index]);
      expect((await stairPlan(back.id)).dots, back.id).toBe(1);
    }
    await expectHistory({ undo: "Treppe anlegen", redo: null });
  });

  await step("in the Obergeschoss „Decke“ with „Rechteck“ draws a slab, and on the selected slab a cut-out over the straight stair; the files of the stairs stay as they are", async () => {
    const stairFiles = FIRST_STAIRS.map(({ id }) => stairText(id));
    await openPlan(UPPER);
    const plan = await planOf(UPPER).getElement();
    await chooseTool("Decke");
    await methodButton(browser(), "Rechteck").click();
    await clickPoints(plan, ...(await offsets(plan, SLAB_CORNERS)));
    await expectHistory({ undo: "Decke anlegen", redo: null });

    await chooseTool("Auswahl");
    await selectAt(plan, (await offsets(plan, [IN_SLAB]))[0], SLAB_ID);
    await chooseTool("Decke");
    await methodButton(browser(), "Rechteck").click();
    await clickPoints(plan, ...(await offsets(plan, CUTOUT_CORNERS)));
    await expectHistory({ undo: "Aussparung anlegen", redo: null });
    const slab = readRecord<SlabRecord>(path.join("objects", SLAB_ID, "object.json"));
    expect(slab.placement.cutouts?.map((ring) => ring.map(({ point: at }) => at))).toEqual([
      [
        [-3, -4.6],
        [0, -4.6],
        [0, -3.4],
        [-3, -3.4],
      ],
    ]);
    expect(FIRST_STAIRS.map(({ id }) => stairText(id))).toEqual(stairFiles);
    // The slab without the tool, as the backend counts it now.
    await chooseTool("Auswahl");
    await expect
      .poll(() => browser().$(".component-list").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain("Fläche netto 89,40 m²");
    await savePicture("7a-aussparung");

    // In 3D the slab has corners where the cut-out is.
    await browser().$("button.shell-tab=3D · main").click();
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    const { corners } = await stairBody(SLAB_ID);
    expect(corners.some(([x, y]) => near([x, y], [0, -3.4]))).toBe(true);
    await savePicture("7b-aussparung-in-3d");
    await openPlan(GROUND);
  });

  await step("a Geschosshöhe of 3.30 m for the Erdgeschoss takes every stair up to the raised Obergeschoss, one „Rückgängig“ takes it back", async () => {
    const files = [L_STAIR, WINDER, SPIRAL].map(({ id }) => stairText(id));
    await chooseFromMenu(browser(), "Projekt", "Geschosse");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The highest storey comes first.
    await typeOver(dialog.$('tbody tr:nth-child(2) input[aria-label="Geschosshöhe"]'), "3.30");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Geschosse ändern", redo: null });
    await browser().$("button.shell-tab=3D · main").click();
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    for (const stair of [L_STAIR, WINDER, SPIRAL]) {
      await expect.poll(async () => (await stairBody(stair.id)).top, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(3.3, 3);
    }
    await savePicture("8-geschoss-hoeher");
    await openPlan(GROUND);
    await browser().keys([Key.Ctrl, "z"]);
    await expectHistory({ undo: "Aussparung anlegen", redo: "Geschosse ändern" });
    expect([L_STAIR, WINDER, SPIRAL].map(({ id }) => stairText(id))).toEqual(files);
    expect((await stairBody(L_STAIR.id)).top).toBeCloseTo(3, 3);
  });

  await step("no errors, no warnings; „Model Commit“ records the five stairs and the slab", async () => {
    await expect
      .poll(() => browser().$(".statusbar-counters").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("0 Fehler · 0 Warnungen");
    await modelCommit("Treppen und Deckenausschnitt");
    const tracked = git("ls-files", "objects").trim().split("\n");
    expect(tracked).toEqual(
      expect.arrayContaining(
        [...FIRST_STAIRS, WINDER, SPIRAL, { id: SLAB_ID }].map(({ id }) => `objects/${id}/object.json`),
      ),
    );
  });

  passed = true;
});

/** The parts of the `object.json` of a stair the demo reads. */
interface StairRecord {
  type: string;
  references: Record<string, unknown>;
  placement: { walkingLine: Point[] };
  parameters: Record<string, unknown>;
}

/** The parts of the `object.json` of a slab the demo reads. */
interface SlabRecord {
  placement: { cutouts?: { point: Point }[][] };
}

/** The file of the stair `entityId`. */
function stairFile(entityId: string): string {
  return path.join(projectFolder, "objects", entityId, "object.json");
}

/** The text of the file of the stair `entityId`, byte for byte. */
function stairText(entityId: string): string {
  return readFileSync(stairFile(entityId), "utf8");
}

/** The file of the stair `entityId`, as JSON. */
function stairRecord(entityId: string): StairRecord {
  return readRecord<StairRecord>(path.join("objects", entityId, "object.json"));
}

/** Waits until the project has `count` stairs, by the counter in `id-counters.json`. */
async function expectStairs(count: number): Promise<void> {
  await expect
    .poll(() => readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.stair, {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toBe(count);
}

function point([x, y]: Point): PlanPoint {
  return { x, y };
}

/** Whether `a` and `b` are the same point, to the millimetre. */
function near(a: Point, b: Point): boolean {
  return Math.hypot(a[0] - b[0], a[1] - b[1]) < 0.001;
}

/** The mean x of the points of `line`: the place of a break line across a stair along x. */
function meanX(line: readonly Point[]): number {
  return line.reduce((sum, [x]) => sum + x, 0) / line.length;
}

/** The parts of the state of the project the demo reads. */
interface State {
  scenes: {
    storeyId: string;
    lines: { entityId: string; kind: string; lineType?: string | null; points: Point[] }[];
    cutPolygons: { entityId: string }[];
  }[];
  allStoreysScene: {
    meshes: { entityId: string; meshKey: string }[];
  };
}

/**
 * What the floor plan of the Erdgeschoss draws of the stair `entityId`: its break line (the one
 * contour), its solid symbol lines (Walking Line, arrow, numbers), its dashed lines beyond the
 * break line and the dot at the Antritt.
 */
async function stairPlan(entityId: string): Promise<{
  breakLines: Point[][];
  solid: Point[][];
  dashed: Point[][];
  dots: number;
}> {
  const state = await projectState<State>();
  const scene = state.scenes.find(({ storeyId }) => storeyId === GROUND_ID)!;
  const lines = scene.lines.filter((line) => line.entityId === entityId);
  const of = (wanted: (line: (typeof lines)[number]) => boolean) =>
    lines.filter(wanted).map(({ points }) => points);
  return {
    breakLines: of(({ kind }) => kind === "contour"),
    solid: of(({ kind, lineType }) => kind === "symbol" && (lineType ?? null) === null),
    dashed: of(({ lineType }) => lineType === "builtin:hidden"),
    dots: scene.cutPolygons.filter((polygon) => polygon.entityId === entityId).length,
  };
}

/** The bodies of the component `entityId` in the tab 3D: face names, heights and corners. */
async function stairBody(entityId: string): Promise<{
  faces: string[];
  bottom: number;
  top: number;
  corners: [number, number, number][];
}> {
  const state = await projectState<State>();
  const meshes = state.allStoreysScene.meshes.filter((mesh) => mesh.entityId === entityId);
  expect(meshes.length, `the body of ${entityId}`).toBeGreaterThan(0);
  const geometries = await geometriesOf(meshes);
  const corners = geometries.flatMap(({ positions }) =>
    Array.from(
      { length: positions.length / 3 },
      (_, index) => [...positions.slice(3 * index, 3 * index + 3)] as [number, number, number],
    ),
  );
  const heights = corners.map((corner) => corner[2]);
  return {
    faces: [...new Set(geometries.flatMap(({ groups }) => groups.map(({ name }) => name)))],
    bottom: Math.min(...heights),
    top: Math.max(...heights),
    corners,
  };
}

/** How close to its edge a point of the plan may lie for a click. */
const EDGE_PIXELS = 30;

/** Keeps an offset in px on the plan. */
const clamp = (offset: number) => Math.max(-200, Math.min(200, offset));

/** The scale in px per metre from which the plan draws, and „Rasterfang“ takes, lines every 0.1 m. */
const FINE_GRID_SCALE = 41;

/**
 * The offsets in px from the middle of `plan` to the project points `points`, as it shows them
 * now; before, the middle button and the wheel bring {@link EXTENT} into it, at a scale where
 * „Rasterfang“ takes the grid of 0.1 m. Read anew for every use: a plan opened again shows its
 * scene at a scale of its own, and the infobox moves it.
 */
async function offsets(
  plan: WebdriverIO.Element,
  points: readonly PlanPoint[],
): Promise<{ x: number; y: number }[]> {
  for (let attempt = 0; ; attempt += 1) {
    const { width, height } = await plan.getSize();
    const frame = await readFrame(plan);
    const offset = ({ x, y }: PlanPoint) => ({
      x: Math.round((x - frame.x) * frame.pixelsPerMetre),
      // Up in the plan is down on the screen.
      y: Math.round((frame.y - y) * frame.pixelsPerMetre),
    });
    const inside = EXTENT.map(offset).every(
      ({ x, y }) => Math.abs(x) < width / 2 - EDGE_PIXELS && Math.abs(y) < height / 2 - EDGE_PIXELS,
    );
    const fine = frame.pixelsPerMetre >= FINE_GRID_SCALE;
    if (inside && fine) {
      return points.map(offset);
    }
    if (attempt === 12) {
      throw new Error(`the plan does not show the whole demo on the grid of 0.1 m: ${JSON.stringify(frame)}`);
    }
    // The pauses let the plan draw what it shows now before the pointer measures it.
    const middle = offset({ x: (EXTENT[0]!.x + EXTENT[1]!.x) / 2, y: (EXTENT[0]!.y + EXTENT[1]!.y) / 2 });
    if (Math.hypot(middle.x, middle.y) > 10) {
      await browser()
        .action("pointer")
        .move({ origin: plan, x: 0, y: 0 })
        .down({ button: 1 })
        .move({ origin: plan, x: clamp(-middle.x), y: clamp(-middle.y), duration: 100 })
        .up({ button: 1 })
        .pause(150)
        .perform();
    } else {
      const deltaY = fine ? 60 : -60;
      await browser().action("wheel").scroll({ origin: plan, x: 0, y: 0, deltaY }).pause(150).perform();
    }
  }
}

/** Shows the tab of the floor plan of `storey`. */
async function openPlan(storey: string): Promise<void> {
  await browser().$(`button.shell-tab=Grundriss ${storey} · main`).click();
  await planOf(storey).waitForDisplayed();
}

/** The floor plan of `storey`: the viewport, named by the title of its tab. */
function planOf(storey: string): ChainablePromiseElement {
  return browser().$(`[role="img"][aria-label="Grundriss ${storey}"]`);
}

/** A picture of `plan` with the pointer away from it, as base64. */
async function planPicture(plan: WebdriverIO.Element): Promise<string> {
  await browser().$(".statusbar-hint").moveTo();
  return browser().takeElementScreenshot(plan.elementId);
}

/** Waits until the infobox of the tool „Treppe“ shows the values of the next stair. */
async function waitForInfobox(): Promise<void> {
  await formChoice().waitForDisplayed();
}

/** The field „Form“ of the infobox. */
function formChoice(): ChainablePromiseElement {
  return browser().$('[role="group"][aria-label="Infobox"] select[aria-label="Form"]');
}

/**
 * Chooses the Form `value`, shown as `label`, for the next stair in the infobox of the tool and
 * waits until it is saved in its Werkzeug-Voreinstellungen.
 */
async function chooseForm(value: "winder" | "spiral", label: string): Promise<void> {
  await waitForInfobox();
  expect(await formChoice().$(`option[value="${value}"]`).getText()).toBe(label);
  await formChoice().selectByAttribute("value", value);
  const presets = path.join(temporary, "user-data", "tool-presets.json");
  await expect
    .poll(
      () =>
        existsSync(presets)
          ? (JSON.parse(readFileSync(presets, "utf8")) as { stair?: { form?: string } }).stair?.form
          : undefined,
      { timeout: WAIT_TIMEOUT_MS },
    )
    .toBe(value);
  await expect.poll(() => formChoice().getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(value);
}

/** Leaves a picture of the window as `name`.png in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}
