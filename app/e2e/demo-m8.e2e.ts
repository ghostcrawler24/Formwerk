/**
 * End-to-end test of the „Fertig, wenn“ demo of M8 Teil A in the running desktop app (ADR 0001,
 * Seam D, #371), the case of P2 (ADR 0016), in the panel „Git“ built like „Source Control“ of
 * VS Code (#373–#379): new project → a wall with a window, a Model Commit from the fields
 * „Titel“ and „Beschreibung“ of the panel → „Neuer Branch…“ in the head of the history
 * makes `variante`: the wall 3.20 m high, the window moved along it, the height in the unfolded
 * row of the wall, a Model Commit → a click on `main` in that list: the wall 3.00 m high, a
 * Model Commit → „In main mergen“ in the context menu of `variante` there: the list of the
 * merge in the tab „Merge“ of the left panel, the views in the middle; step 1 with target and
 * incoming side by side, one of them in 3D and back, „Alle behalten“; step 2 the contradiction
 * at the height „wie variante“, the rest „Alle ohne Widerspruch übernehmen“; the result is the
 * large view, it has no error, „Merge abschließen“ → the history shows the merge commit with a
 * line and a curve to its two parents.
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
import { chooseLeftTab, methodButton, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  clickOnGrid,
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
/** The Branch Code the core suggests for `variante` (#455), shown grey beside its name. */
const VARIANT_CODE = "VA";

/** The titles of the three Model Commits and the one of the merge commit. */
const FIRST_COMMIT = "Wand mit Fenster";
const FIRST_DESCRIPTION = "Der Stand vor den Varianten.";
const VARIANT_COMMIT = "Wand 3,20 m, Fenster verschoben";
const MAIN_COMMIT = "Wand 3,00 m";
const MERGE_COMMIT = `Merge ${VARIANT} in ${MAIN}`;
/** The commit of the Branch Code that creating `variante` makes (#455). */
const BRANCH_COMMIT = `Branch ${VARIANT} angelegt (Kürzel ${VARIANT_CODE})`;

/** The refusal of the core for a Model Commit without a title (review of 19.11.2026). */
const NO_TITLE = "Ein Model Commit braucht einen Titel.";

/** The first entry of the list of the branch button (#376). */

/** The title of the merge: of its tab in the middle and of its list at the left (#377). */
const MERGE_TITLE = `Merge ${VARIANT} → ${MAIN}`;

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

/**
 * How far below the top of its row the node of a commit sits in the history graph: level with
 * its first line of text, as `NODE_Y` in `GitHistory.tsx` (#425). Its lines to its parents
 * start there: a `line` in its own lane, a `path` (curve) to another lane (#373).
 */
const NODE_Y = "13";

/** The views of the merge in the middle, by side, as their groups are named (#378). */
const TARGET_VIEW = `${MAIN} (Ziel)`;
const INCOMING_VIEW = `${VARIANT} (hereinkommend)`;
const RESULT_VIEW = "Ergebnis";

/** The Storey of the floor plan the demo draws in, the only one of a new project. */
const SHOWN_STOREY = "Erdgeschoss";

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


test("the demo of M8 Teil A: two branches change the height of the same wall, one of them moves its window; the merge keeps the target in step 1, takes the height of variante and the rest in step 2 with the views side by side, one of them in 3D, then the large result, and the merge commit has two parents in the history and in git", async () => {
  // The window where `variante` puts it, read from its file there.
  let variantCentre = NaN;
  // The last commit of `main` before the merge, its first parent.
  let mainTip = "";

  await step("„Neues Projekt“ and „Rasterfang“ on; the branch button of the panel „Git“ shows main", async () => {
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

  await step("„Wand“ draws a wall of 6 m and „Fenster“ sets a window into it; „Commit“ under the fields „Titel“ and „Beschreibung“ of the panel records both", async () => {
    const plan = await floorPlan();
    await chooseTool("Wand");
    await methodButton(browser(), "Einzeln").click();
    await clickOnGrid(plan, WALL.start, WALL.end);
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

    // Without a title the core makes no Model Commit and says why under „Commit“.
    await gitPanel().$("button.git-commit-button").click();
    await gitPanel().$(`p[role="alert"]=${NO_TITLE}`).waitForDisplayed();
    expect(git("rev-list", "--all", "--count").trim()).toBe("0");
    await modelCommit(FIRST_COMMIT, FIRST_DESCRIPTION);
    expect(await gitPanel().$('p[role="alert"]').isExisting()).toBe(false);
    expect(git("log", "--format=%s").trimEnd().split("\n")).toEqual([FIRST_COMMIT]);
    expect(git("log", "-1", "--format=%b")).toContain(FIRST_DESCRIPTION);
  });

  await step(`„Neuer Branch…“ in the head of the history creates ${VARIANT}, which becomes the current branch`, async () => {
    await openBranchList();
    expect(await branchOptions()).toEqual([MAIN]);
    await browser().keys(Key.Escape);
    await newBranchButton().click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The field „Name“; „Kürzel“ under it takes the Branch Code the core suggests (#455).
    await dialog.$$("input")[0].setValue(VARIANT);
    const create = dialog.$("button=Anlegen");
    await expect.poll(() => create.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await create.click();
    await dialog.waitForExist({ reverse: true });
    await expectCurrentBranch(VARIANT);
    await browser().$(`button[aria-label="Branch ${VARIANT}"]`).waitForDisplayed();
    expect(git("branch", "--show-current").trim()).toBe(VARIANT);

    // The list shows both branches, the new one marked as the current one; Escape folds it in.
    await openBranchList();
    expect(await branchOptions()).toEqual([MAIN, `${VARIANT} ${VARIANT_CODE}`]);
    expect(await branchList().$('li[aria-current="true"]').getText()).toBe(`${VARIANT} ${VARIANT_CODE}`);
    await browser().keys(Key.Escape);
    await branchList().waitForExist({ reverse: true });
  });

  await step(`on ${VARIANT} the window moves 2 m along the wall and the wall gets the height ${VARIANT_HEIGHT} in the infobox; the row of the wall, unfolded, shows the height; a Model Commit records both`, async () => {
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
    // One row per component with its letter; its parameters only once its arrow unfolds it.
    const changes = gitPanel().$('ul[aria-label="Working Changes"]');
    const unfold = changes.$(`button[aria-label="Parameter von ${WALL_ID}"]`);
    await unfold.waitForDisplayed();
    const row = unfold.parentElement();
    expect(await row.$(".git-change-title").getText()).toBe(`Wand ${WALL_ID}`);
    expect(await row.$(".git-change-letter").getAttribute("aria-label")).toBe("geändert");
    const parameters = changes.$(`ul[aria-label="Parameter von ${WALL_ID}"]`);
    expect(await parameters.isExisting()).toBe(false);
    await unfold.click();
    // The parameter as its field, the values in the units of the project.
    await expect
      .poll(() => parameters.getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain(HEIGHT_CHANGE);

    await modelCommit(VARIANT_COMMIT);
    expect(git("log", "-1", "--format=%s", VARIANT).trim()).toBe(VARIANT_COMMIT);
  });

  await step(`a click on ${MAIN} in the list of the branch button switches to it: the wall and the window are as in its last commit; the wall gets the height ${MAIN_HEIGHT}, and a Model Commit records it`, async () => {
    await openBranchList();
    await branchOption(MAIN).click();
    await expectCurrentBranch(MAIN);
    await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(DRAWN_HEIGHT, 9);
    expectNear(centreOfWindow(), DRAWN_CENTRE);

    await setWallHeight(MAIN_HEIGHT);
    await modelCommit(MAIN_COMMIT);
    mainTip = git("rev-parse", MAIN).trim();
    expect(git("log", "-1", "--format=%s", MAIN).trim()).toBe(MAIN_COMMIT);
  });

  await step(`„In ${MAIN} mergen“ in the context menu of ${VARIANT} in the list shows the list of the merge in the tab „Merge“ at the left, at step 1 with the height of ${MAIN}, and the views of target and incoming side by side in the middle`, async () => {
    await chooseFromBranchMenu(VARIANT, `In ${MAIN} mergen`);
    await mergeList().waitForDisplayed();
    await browser().$("aside.shell-left").$(`h2=${MERGE_TITLE}`).waitForDisplayed();
    expect(await leftTabs()).toEqual(["Git", "Merge (gewählt)", "Panels"]);
    expect(await browser().$(`button.shell-tab=${MERGE_TITLE}`).getAttribute("aria-selected")).toBe("true");
    expect(await mergeList().$('[aria-current="step"]').getText()).toBe("Schritt 1 · 0/1");
    expect(await entryTitles("Schritt 1")).toEqual([`Wand ${WALL_ID} geändert (offen)`]);

    // A splitscreen of the two branches; the result waits for both steps.
    await mergePlan(`Grundriss ${TARGET_VIEW}`).waitForDisplayed();
    await mergePlan(`Grundriss ${INCOMING_VIEW}`).waitForDisplayed();
    expect(await mergeViews().$(".merge-plans-row--split").isExisting()).toBe(true);
    expect(await viewNames()).toEqual([TARGET_VIEW, INCOMING_VIEW]);
    expect(await mergePlan(`Grundriss ${RESULT_VIEW}`).isExisting()).toBe(false);
  });

  await step(`the choice „Ansicht“ of the view ${INCOMING_VIEW} starts on the Storey of the floor plan shown last, shows it in 3D and back as a floor plan; the other view stays`, async () => {
    const choice = mergeView(INCOMING_VIEW).$("select.merge-plan-view");
    // Every view starts on the Storey of the floor plan shown last.
    const shownStorey = await choice.getValue();
    expect(await choice.$(`option[value="${shownStorey}"]`).getText()).toBe(SHOWN_STOREY);
    expect(await mergeView(TARGET_VIEW).$("select.merge-plan-view").getValue()).toBe(shownStorey);
    await choice.selectByVisibleText("3D");
    await mergePlan(`3D ${INCOMING_VIEW}`).waitForDisplayed();
    expect(await mergePlan(`Grundriss ${INCOMING_VIEW}`).isExisting()).toBe(false);
    expect(await mergePlan(`Grundriss ${TARGET_VIEW}`).isDisplayed()).toBe(true);

    await choice.selectByAttribute("value", shownStorey);
    await mergePlan(`Grundriss ${INCOMING_VIEW}`).waitForDisplayed();
    expect(await mergePlan(`3D ${INCOMING_VIEW}`).isExisting()).toBe(false);
  });

  await step(`„Alle behalten“ keeps the height of ${MAIN} in step 1`, async () => {
    await mergeList().$("button=Alle behalten").click();
    await expect
      .poll(() => mergeList().$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toMatch(/^Schritt 2 · /);
    expect(await mergeList().$("button*=Schritt 1").getText()).toBe("Schritt 1 · 1/1");
  });

  await step(`step 2: the height of the wall is a contradiction, answered „wie ${VARIANT}“; „Alle ohne Widerspruch übernehmen“ takes the moved window`, async () => {
    expect(await entryTitles("Schritt 2")).toEqual([
      `Wand ${WALL_ID} geändert (offen)`,
      `Fenster ${WINDOW_ID} in ${WALL_ID} geändert (kommt nach ${WALL_ID})`,
    ]);
    const contradiction = mergeList().$(`[role="group"][aria-label="${HEIGHT_LABEL}"]`);
    expect(await contradiction.$$("button").map((button) => button.getText())).toEqual([
      `wie ${MAIN}: ${MAIN_HEIGHT}`,
      `wie ${VARIANT}: ${VARIANT_HEIGHT}`,
    ]);
    // The result waits until every contradiction is answered.
    expect(await mergeList().$("button=Ergebnis").isEnabled()).toBe(false);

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
    // Still the splitscreen while a step is open.
    expect(await viewNames()).toEqual([TARGET_VIEW, INCOMING_VIEW]);

    await mergeList().$("button=Alle ohne Widerspruch übernehmen").click();
    await expect
      .poll(() => mergeList().$('[aria-current="step"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("Ergebnis");
    expect(await mergeList().$("button*=Schritt 2").getText()).toBe("Schritt 2 · 2/2");
  });

  await step("the result is the large view beside the two branches; the wall and the window changed against the common state, no error; „Merge abschließen“ closes both tabs „Merge“", async () => {
    for (const name of [RESULT_VIEW, TARGET_VIEW, INCOMING_VIEW]) {
      await mergePlan(`Grundriss ${name}`).waitForDisplayed();
    }
    expect(await mergeViews().$(".merge-plans-row--result").isExisting()).toBe(true);
    expect(await viewNames()).toEqual([RESULT_VIEW, TARGET_VIEW, INCOMING_VIEW]);
    const resultArea = await areaOf(RESULT_VIEW);
    expect(resultArea, "the result is larger than the target").toBeGreaterThan(await areaOf(TARGET_VIEW));
    expect(resultArea, "the result is larger than the incoming").toBeGreaterThan(await areaOf(INCOMING_VIEW));

    const result = mergeList().$('ul[aria-label="Ergebnis"]');
    await result.waitForDisplayed();
    const titles = await result.$$("li.merge-entry > span.merge-entry-title").map((title) => title.getText());
    expect(titles).toContain(`Wand ${WALL_ID} geändert`);
    expect(titles).toContain(`Fenster ${WINDOW_ID} geändert`);
    expect(await result.$(`ul[aria-label="Parameter von ${WALL_ID}"]`).getText()).toContain(
      HEIGHT_CHANGE,
    );
    // No error in the check of the result: „Merge abschließen“ is not greyed out.
    expect(await mergeList().$$(".merge-report-error").length).toBe(0);
    const finish = mergeList().$("button=Merge abschließen");
    expect(await finish.isEnabled()).toBe(true);

    await finish.click();
    await mergeList().waitForExist({ reverse: true });
    await mergeViews().waitForExist({ reverse: true });
    await expect.poll(leftTabs, { timeout: WAIT_TIMEOUT_MS }).toEqual(["Git (gewählt)", "Panels"]);
    await expectCurrentBranch(MAIN);
    await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(Number(VARIANT_HEIGHT), 9);
  });

  await step("the history in the panel „Git“ shows the merge commit on top, with a line in its lane and a curve into the other one down to its two parents", async () => {
    const history = gitPanel().$('section[aria-label="Verlauf"]').$('ol[aria-label="Verlauf"]');
    await expect
      .poll(() => history.$$("button.git-commit-head").map((head) => head.getText()), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toHaveLength(5);
    const heads = await history.$$("button.git-commit-head").map((head) => head.getText());
    expect(heads[0]).toBe(MERGE_COMMIT);
    expect(heads[4]).toBe(FIRST_COMMIT);
    // Creating `variante` committed its Branch Code (#455).
    expect([...heads.slice(1, 4)].sort()).toEqual([MAIN_COMMIT, VARIANT_COMMIT, BRANCH_COMMIT].sort());

    const mergeRow = (await history.$$("li.git-commit-item"))[0];
    // No Working Changes after the merge: no mark above it.
    expect(await mergeRow.$(".git-working-changes-mark").isExisting()).toBe(false);
    expect(await mergeRow.$$("span.git-branch-tag").map((tag) => tag.getText())).toEqual([MAIN]);
    const graph = mergeRow.$("svg.git-graph");
    const lineStarts = await graph.$$("line").map((line) => line.getAttribute("y1"));
    // A curve „M x y C …“ starts at y.
    const curveStarts = await graph
      .$$("path")
      .map(async (curve) => (await curve.getAttribute("d"))?.split(" ")[2]);
    expect(
      lineStarts.filter((y1) => y1 === NODE_Y),
      "the line from the merge commit down to its first parent",
    ).toHaveLength(1);
    expect(
      curveStarts.filter((y) => y === NODE_Y),
      "the curve from the merge commit down to its second parent",
    ).toHaveLength(1);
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

/** The panel „Git“ at the left (#376): the branch button, the Working Changes, the history. */
function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/** The tabs of the left side by their names, the chosen one with „(gewählt)“. */
async function leftTabs(): Promise<string[]> {
  return browser()
    .$("aside.shell-left")
    .$$("button.shell-side-tab")
    .map(async (tab) => {
      // The name as written, not as shown: CSS puts the tabs in capitals.
      const name = String(await tab.getProperty("textContent"));
      return (await tab.getAttribute("aria-selected")) === "true" ? `${name} (gewählt)` : name;
    });
}

/** The list of the branch button „⎇ <Branch> ▾“ (#376), there while it is folded out. */
function branchList(): ChainablePromiseElement {
  return gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
}

/** The symbol button „Neuer Branch…“ in the head of the history (#427). */
function newBranchButton(): ChainablePromiseElement {
  return gitPanel().$('button[aria-label="Neuer Branch…"]');
}

/** The entry `name` of the {@link branchList}: a branch, beside its Branch Code. */
function branchOption(name: string): ChainablePromiseElement {
  return branchList().$(`li.git-branch-option*=${name}`);
}

/** The entries of the {@link branchList} in their order. */
async function branchOptions(): Promise<string[]> {
  return branchList()
    .$$("li.git-branch-option")
    .map((option) => option.getText());
}

/** Folds out the list of the branch button, unless it is. */
async function openBranchList(): Promise<void> {
  if (!(await branchList().isExisting())) {
    await gitPanel().$("button.git-branch-button").click();
  }
  await branchList().waitForDisplayed();
}

/** Waits until the branch button names `name` as the current branch. */
async function expectCurrentBranch(name: string): Promise<void> {
  await expect
    .poll(() => gitPanel().$("button.git-branch-button").getAttribute("aria-label"), {
      timeout: WAIT_TIMEOUT_MS,
    })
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

/**
 * A Model Commit from the panel „Git“ (#374): `title` and `description` in its fields, then
 * „Commit“; the panel confirms it, the field „Titel“ is empty again, and nothing is left to
 * commit.
 */
async function modelCommit(title: string, description = ""): Promise<void> {
  const titleField = gitPanel().$('input[aria-label="Titel"]');
  await titleField.setValue(title);
  if (description !== "") {
    await gitPanel().$('textarea[aria-label="Beschreibung"]').setValue(description);
  }
  await gitPanel().$("button.git-commit-button").click();
  await gitPanel().$(`p[role="status"]=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  expect(await titleField.getValue()).toBe("");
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

/** The list of the merge in the tab „Merge“ of the left panel (#377). */
function mergeList(): ChainablePromiseElement {
  return browser().$("aside.shell-left .merge-panel");
}

/** The views of the merge in its tab in the middle (#378). */
function mergeViews(): ChainablePromiseElement {
  return browser().$(".shell-tabpanel .merge-plans");
}

/** The view `name` of the merge, e.g. „main (Ziel)“, with its choice „Ansicht“ (#379). */
function mergeView(name: string): ChainablePromiseElement {
  return mergeViews().$(`[role="group"][aria-label="${name}"]`);
}

/** The names of the views of the merge, in their order. */
async function viewNames(): Promise<string[]> {
  return mergeViews()
    .$$('.merge-plans-row > [role="group"]')
    .map(async (view) => (await view.getAttribute("aria-label")) ?? "");
}

/** The area of the view `name` of the merge on the screen, in px². */
async function areaOf(name: string): Promise<number> {
  const { width, height } = await mergeView(name).getSize();
  return width * height;
}

/** The floor plan or 3D view `label` of the merge, e.g. „Grundriss Ergebnis“, „3D main (Ziel)“. */
function mergePlan(label: string): ChainablePromiseElement {
  return mergeViews().$(`[role="img"][aria-label="${label}"]`);
}

/** The titles of the entries of the list `step` („Schritt 1“, „Schritt 2“) with their status. */
async function entryTitles(step: string): Promise<string[]> {
  return mergeList()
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
