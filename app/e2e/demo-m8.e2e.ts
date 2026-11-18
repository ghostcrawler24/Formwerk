/**
 * End-to-end test of the „Fertig, wenn“ demo of M8 Teil A in the running desktop app (ADR 0001,
 * Seam D, #371), the case of P2 (ADR 0016): new project → a wall with a window, a Model Commit →
 * in the panel „Git“ the branch `variante`: the wall 3.20 m high, the window moved along it, a
 * Model Commit → back on `main`: the wall 3.00 m high, a Model Commit → „In main mergen“ of
 * `variante`: step 1 „Alle behalten“; step 2 the contradiction at the height „wie variante“, the
 * rest „Alle ohne Widerspruch übernehmen“; the three floor plans are shown, the result has no
 * error, „Merge abschließen“ → the history shows the merge commit with a line to each of its two
 * parents.
 *
 * What it reads outside the window it reads from the project folder: `git log` with the merge
 * commit and its two parents, the files of the wall (3.20 m) and the window (where `variante`
 * put it), and the one file under `provenance/merge/`. Each step fails the test if it does not
 * work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseLeftTab, commandButton, methodButton, snapButton, titleBar } from "./shellButtons";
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
  wallRecord,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M8";

/** The author of the Model Commits, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** The branches of the demo: the one every project starts on, and the one it creates. */
const MAIN = "main";
const VARIANT = "variante";

/** The titles of the three Model Commits and the one of the merge commit. */
const FIRST_COMMIT = "Wand mit Fenster";
const VARIANT_COMMIT = "Wand 3,20 m, Fenster verschoben";
const MAIN_COMMIT = "Wand 3,00 m";
const MERGE_COMMIT = `Merge ${VARIANT} in ${MAIN}`;

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle, y downwards, so a point (x, y) in
 * metres is at (50 x, −50 y). With „Rasterfang“ every click lands on the grid of 0.1 m.
 */
const PX_PER_METRE = 50;
function px(x: number, y: number): { x: number; y: number } {
  return { x: Math.round(x * PX_PER_METRE), y: Math.round(-y * PX_PER_METRE) };
}

// The wall, 6 m from (-2, -2) to (4, -2), 2.80 m high as drawn; a window 1.5 m along it, moved
// on `variante` by 2 m to 3.5 m along it. The point on the wall is clear of the window at both
// places.
const WALL_ID = "wall-001";
const WALL = { start: px(-2, -2), end: px(4, -2) };
const ON_WALL = px(3.2, -2.08);
const WINDOW_ID = "window-001";
const WINDOW = { at: px(-0.5, -2), exterior: px(-0.5, -2.6), inHole: px(-0.5, -2.04) };
const WINDOW_TARGET = px(1.5, -2.04);
const DRAWN_CENTRE = 1.5;
const MOVED_CENTRE = 3.5;

const DRAWN_HEIGHT = 2.8;
const VARIANT_HEIGHT = "3.20";
const MAIN_HEIGHT = "3.00";

/** The path of the height of the wall in its record, as the Provenance file of the merge names it. */
const HEIGHT_PATH = "parameters.height";
/** The height of the wall as the app names it: the contradiction of step 2, the parameter lists. */
const HEIGHT_LABEL = "Höhe";
/** The height as it is drawn and as `variante` sets it, in the units of the project. */
const HEIGHT_CHANGE = `${HEIGHT_LABEL}: 2.80 → ${VARIANT_HEIGHT}`;

/** The middle of the row of a commit in the history graph, where its lines to its parents start. */
const ROW_MIDDLE = "15";

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m8-"));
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

test("the demo of M8 Teil A: two branches change the height of the same wall, one of them moves its window; the merge keeps the target in step 1, takes the height of variante and the rest in step 2 with the three floor plans, and the merge commit has two parents in the history and in git", async () => {
  // The window where `variante` puts it, read from its file there.
  let variantCentre = NaN;
  // The last commit of `main` before the merge, its first parent.
  let mainTip = "";

  await step("„Neues Projekt“ and „Rasterfang“ on; the panel „Git“ shows the branch main", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
    await chooseLeftTab(browser(), "Git");
    await expectCurrentBranch(MAIN);
  });

  await step("„Wand“ draws a wall of 6 m and „Fenster“ sets a window into it; a Model Commit records both", async () => {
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
    await plan.click(WINDOW.at);
    await expectHint(/auf die Außenseite der Wand klicken/);
    await plan.click(WINDOW.exterior);
    await expectHistory({ undo: "Fenster anlegen", redo: null });
    expectNear(centreOfWindow(), DRAWN_CENTRE);
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);

    await modelCommit(FIRST_COMMIT);
    expect(git("log", "--format=%s").trimEnd().split("\n")).toEqual([FIRST_COMMIT]);
  });

  await step(`„Neuer Branch…“ in the panel „Git“ creates ${VARIANT}, which becomes the current branch`, async () => {
    await gitPart("Branches").$("button=Neuer Branch…").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("input").setValue(VARIANT);
    await dialog.$("button=Anlegen").click();
    await dialog.waitForExist({ reverse: true });
    await expectCurrentBranch(VARIANT);
    await browser().$(`button[aria-label="Branch ${VARIANT}"]`).waitForDisplayed();
    expect(git("branch", "--show-current").trim()).toBe(VARIANT);
  });

  await step(`on ${VARIANT} the window moves 2 m along the wall and the wall gets the height ${VARIANT_HEIGHT} in the infobox; a Model Commit records both`, async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    await selectUnlessSelected(WINDOW.inHole, WINDOW_ID);
    // On a selected window the click on its body starts „Entlang der Wand verschieben“.
    await plan.click(WINDOW.inHole);
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await plan.click(WINDOW_TARGET);
    await expectHistory({ undo: "Öffnung verschieben", redo: null });
    variantCentre = centreOfWindow();
    expectNear(variantCentre, MOVED_CENTRE);

    await setWallHeight(VARIANT_HEIGHT);
    // The Working Changes name the parameter as its field and show the values in the units of the project.
    await expect
      .poll(() => gitPart("Working Changes").$(`ul[aria-label="Parameter von ${WALL_ID}"]`).getText(), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toContain(HEIGHT_CHANGE);

    await modelCommit(VARIANT_COMMIT);
    expect(git("log", "-1", "--format=%s", VARIANT).trim()).toBe(VARIANT_COMMIT);
  });

  await step(`„Wechseln“ in the context menu of ${MAIN}: the wall and the window are as in its last commit; the wall gets the height ${MAIN_HEIGHT}, and a Model Commit records it`, async () => {
    await chooseFromBranchMenu(MAIN, "Wechseln");
    await expectCurrentBranch(MAIN);
    await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(DRAWN_HEIGHT, 9);
    expectNear(centreOfWindow(), DRAWN_CENTRE);

    await setWallHeight(MAIN_HEIGHT);
    await modelCommit(MAIN_COMMIT);
    mainTip = git("rev-parse", MAIN).trim();
    expect(git("log", "-1", "--format=%s", MAIN).trim()).toBe(MAIN_COMMIT);
  });

  await step(`„In ${MAIN} mergen“ in the context menu of ${VARIANT} opens the tab „Merge ${VARIANT} → ${MAIN}“ at step 1 with the height of ${MAIN}; „Alle behalten“ keeps it`, async () => {
    await chooseFromBranchMenu(VARIANT, `In ${MAIN} mergen`);
    await mergeTab().waitForDisplayed();
    expect(await mergeTab().$('[aria-current="step"]').getText()).toBe("Schritt 1 · 0/1");
    expect(await entryTitles("Schritt 1")).toEqual([`Wand ${WALL_ID} geändert (offen)`]);
    // The plans of both sides are there from the start; the result waits for both steps.
    await mergePlan(`Grundriss ${MAIN} (Ziel)`).waitForDisplayed();
    await mergePlan(`Grundriss ${VARIANT} (hereinkommend)`).waitForDisplayed();
    expect(await mergePlan("Grundriss Ergebnis").isExisting()).toBe(false);

    await mergeTab().$("button=Alle behalten").click();
    await expect
      .poll(() => mergeTab().$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toMatch(/^Schritt 2 · /);
    expect(await mergeTab().$("button*=Schritt 1").getText()).toBe("Schritt 1 · 1/1");
  });

  await step(`step 2: the height of the wall is a contradiction, answered „wie ${VARIANT}“; „Alle ohne Widerspruch übernehmen“ takes the moved window`, async () => {
    expect(await entryTitles("Schritt 2")).toEqual([
      `Wand ${WALL_ID} geändert (offen)`,
      `Fenster ${WINDOW_ID} in ${WALL_ID} geändert (kommt nach ${WALL_ID})`,
    ]);
    const contradiction = mergeTab().$(`[role="group"][aria-label="${HEIGHT_LABEL}"]`);
    expect(await contradiction.$$("button").map((button) => button.getText())).toEqual([
      `wie ${MAIN}: ${MAIN_HEIGHT}`,
      `wie ${VARIANT}: ${VARIANT_HEIGHT}`,
    ]);
    // The result waits until every contradiction is answered.
    expect(await mergeTab().$("button=Ergebnis").isEnabled()).toBe(false);

    await contradiction.$(`button=wie ${VARIANT}: ${VARIANT_HEIGHT}`).click();
    await expect
      .poll(() => contradiction.$(`button=wie ${VARIANT}: ${VARIANT_HEIGHT}`).getAttribute("aria-pressed"), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe("true");
    await expect
      .poll(() => entryTitles("Schritt 2"), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([
        `Wand ${WALL_ID} geändert (übernommen)`,
        `Fenster ${WINDOW_ID} in ${WALL_ID} geändert (offen)`,
      ]);

    await mergeTab().$("button=Alle ohne Widerspruch übernehmen").click();
    await expect
      .poll(() => mergeTab().$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("Ergebnis");
    expect(await mergeTab().$("button*=Schritt 2").getText()).toBe("Schritt 2 · 2/2");
  });

  await step("the result: the three floor plans, the wall and the window changed against the common state, no error; „Merge abschließen“ closes the tab", async () => {
    for (const label of [`Grundriss ${MAIN} (Ziel)`, `Grundriss ${VARIANT} (hereinkommend)`, "Grundriss Ergebnis"]) {
      await mergePlan(label).waitForDisplayed();
    }
    const result = mergeTab().$('ul[aria-label="Ergebnis"]');
    await result.waitForDisplayed();
    const titles = await result.$$("li.merge-entry > span.merge-entry-title").map((title) => title.getText());
    expect(titles).toContain(`Wand ${WALL_ID} geändert`);
    expect(titles).toContain(`Fenster ${WINDOW_ID} geändert`);
    expect(await result.$(`ul[aria-label="Parameter von ${WALL_ID}"]`).getText()).toContain(
      HEIGHT_CHANGE,
    );
    // No error in the check of the result: „Merge abschließen“ is not greyed out.
    expect(await mergeTab().$$(".merge-report-error").length).toBe(0);
    const finish = mergeTab().$("button=Merge abschließen");
    expect(await finish.isEnabled()).toBe(true);

    await finish.click();
    await mergeTab().waitForExist({ reverse: true });
    await expectCurrentBranch(MAIN);
    await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(Number(VARIANT_HEIGHT), 9);
  });

  await step("the history in the panel „Git“ shows the merge commit on top, with a line from it to each of its two parents", async () => {
    const history = gitPart("Verlauf").$('ol[aria-label="Verlauf"]');
    await expect
      .poll(() => history.$$("button.git-commit-head").map((head) => head.getText()), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toHaveLength(4);
    const heads = await history.$$("button.git-commit-head").map((head) => head.getText());
    expect(heads[0]).toBe(MERGE_COMMIT);
    expect(heads[3]).toBe(FIRST_COMMIT);
    expect([...heads.slice(1, 3)].sort()).toEqual([MAIN_COMMIT, VARIANT_COMMIT].sort());

    const mergeRow = (await history.$$("li.git-commit-item"))[0];
    // No Working Changes after the merge: no mark above it.
    expect(await mergeRow.$(".git-working-changes-mark").isExisting()).toBe(false);
    expect(await mergeRow.$$("span.git-branch-tag").map((tag) => tag.getText())).toEqual([MAIN]);
    const starts = await mergeRow.$$("svg.git-graph line").map((line) => line.getAttribute("y1"));
    expect(
      starts.filter((y1) => y1 === ROW_MIDDLE),
      "the lines from the merge commit down to its parents",
    ).toHaveLength(2);
  });

  await step("outside the app: `git log` has one merge commit, with the last commits of main and variante as parents; the wall is 3.20 m high, the window where variante put it, and provenance/merge/ has one file", async () => {
    expect(git("status", "--porcelain")).toBe("");
    expect(git("log", "--merges", "--format=%s").trimEnd().split("\n")).toEqual([MERGE_COMMIT]);
    const [merge, ...parents] = git("rev-list", "--parents", "-n", "1", "HEAD").trim().split(" ");
    expect(merge).toBe(git("rev-parse", MAIN).trim());
    expect(parents).toEqual([mainTip, git("rev-parse", VARIANT).trim()]);

    expect(wallHeight()).toBeCloseTo(Number(VARIANT_HEIGHT), 9);
    expect(centreOfWindow()).toBe(variantCentre);
    expect(axisOf(WALL_ID)).toEqual([
      [-2, -2],
      [4, -2],
    ]);

    const logs = readdirSync(path.join(projectFolder, "provenance", "merge"));
    expect(logs).toHaveLength(1);
    const log = readRecord<MergeLog>(path.join("provenance", "merge", logs[0]));
    expect(log.target).toBe(MAIN);
    expect(log.source).toBe(VARIANT);
    expect(log.answers.step2).toContainEqual({ entityId: WALL_ID, path: HEIGHT_PATH, decision: "incoming" });
  });

  passed = true;
});

/** The parts of the Provenance file of a merge the demo reads. */
interface MergeLog {
  target: string;
  source: string;
  answers: { step2: { entityId: string; path?: string; decision: string }[] };
}

/** The part `name` („Working Changes“, „Branches“, „Verlauf“) of the panel „Git“ at the left. */
function gitPart(name: string): ChainablePromiseElement {
  return browser().$("aside.shell-left").$(`section[aria-label="${name}"]`);
}

/** Waits until the part „Branches“ marks `name` as the current branch. */
async function expectCurrentBranch(name: string): Promise<void> {
  await expect
    .poll(() => gitPart("Branches").$('button.git-branch[aria-current="true"]').getText(), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toBe(name);
}

/**
 * Opens the context menu of the branch `name` in the part „Branches“ and chooses `entry`. Right
 * after a Model Commit the part loads the branches anew, and a right click in that moment may
 * open no menu: it clicks again until the menu is there.
 */
async function chooseFromBranchMenu(name: string, entry: string): Promise<void> {
  const branch = gitPart("Branches").$(`button.git-branch=${name}`);
  const menu = browser().$(".context-menu");
  await browser().waitUntil(
    async () => {
      if (await menu.isDisplayed()) {
        return true;
      }
      await branch.click({ button: "right" });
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

/** „Model Commit“ from the topbar with the title `title`; afterwards nothing is left to commit. */
async function modelCommit(title: string): Promise<void> {
  await commandButton(browser(), "Model Commit").click();
  const dialog = browser().$("dialog[open]");
  await dialog.waitForDisplayed();
  await dialog.$("input").setValue(title);
  await dialog.$("button=Commit").click();
  await browser().$(`div.toast=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  await dialog.waitForExist({ reverse: true });
  expect(git("status", "--porcelain")).toBe("");
}

/** Selects the wall with „Auswahl“ and gives it the height `text` in the infobox. */
async function setWallHeight(text: string): Promise<void> {
  await chooseTool("Auswahl");
  await selectUnlessSelected(ON_WALL, WALL_ID);
  const field = browser().$('[role="group"][aria-label="Infobox"] input[aria-label="Höhe"]');
  await field.waitForDisplayed();
  await typeOver(field, text);
  await browser().keys(Key.Enter);
  await expectHistory({ undo: "Einstellungen ändern", redo: null });
  await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(Number(text), 9);
}

/**
 * Selects the component `entityId` at `offset` with „Auswahl“, unless it is (the hint text
 * shows it): a click on the body of the selected component would start an Edit Action.
 */
async function selectUnlessSelected(offset: { x: number; y: number }, entityId: string): Promise<void> {
  if ((await browser().$(".statusbar-hint").getText()) !== entityId) {
    await selectAt(await floorPlan(), offset, entityId);
  }
}

/** The tab of the merge of `variante` into `main` in the middle. */
function mergeTab(): ChainablePromiseElement {
  return browser().$(`section[aria-label="Merge ${VARIANT} → ${MAIN}"]`);
}

/** The floor plan `label` of the tab „Merge“, e.g. „Grundriss Ergebnis“. */
function mergePlan(label: string): ChainablePromiseElement {
  return mergeTab().$(`[role="img"][aria-label="${label}"]`);
}

/** The titles of the entries of the list `step` („Schritt 1“, „Schritt 2“) with their status. */
async function entryTitles(step: string): Promise<string[]> {
  return mergeTab()
    .$(`ul[aria-label="${step}"]`)
    .$$("li.merge-entry > span.merge-entry-title")
    .map((title) => title.getText());
}

/** The height of the wall in its file. */
function wallHeight(): number {
  return wallRecord(WALL_ID).parameters.height as number;
}

/** The distance of the centre of the window from the start of the wall in its file, in metres. */
function centreOfWindow(): number {
  return readRecord<{ parameters: { opening: { centerDistanceAlongHost: number } } }>(
    path.join("objects", WALL_ID, `${WINDOW_ID}.json`),
  ).parameters.opening.centerDistanceAlongHost;
}

/** Checks that `metres` is within a pixel of the floor plan of `expected`. */
function expectNear(metres: number, expected: number): void {
  expect(Math.abs(metres - expected), `${metres} m, expected ${expected} m`).toBeLessThanOrEqual(1 / PX_PER_METRE);
}
