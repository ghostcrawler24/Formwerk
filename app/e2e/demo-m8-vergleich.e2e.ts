/**
 * End-to-end test of the „Fertig, wenn“ demo of M8 Teil B in the running desktop app (ADR 0001,
 * Seam D, #397): the Compare Mode, a view on another branch, taking a component over from it,
 * a comment and a note. New project → a wall with a window, a Model Commit → on `variante` the
 * window is moved and a second wall drawn, a Model Commit → back on `main`, „View auf Branch
 * öffnen“ in the context menu of `variante` → in that view the switch „Vergleich“ against the
 * base „main“ (the choice „Branch…“): the panel „Änderungen“ lists the new wall as added and
 * the window as changed, and the core marks them so (the viewport draws added blue, changed
 * old and new) → the new wall is selected in the view and „Auswahl in main übernehmen“ takes it
 * over → a comment on the wall from the context menu of its floor plan, a note with `#wall-002`
 * in the panel „Notizblock“ → a Model Commit. On `variante` the new wall has a Branch ID
 * (`wall~VA-…`, M9.3); taken over into `main` it gets the Main ID `wall-002`.
 *
 * What it reads outside the window it reads from the project folder: `git show --stat` of the
 * last commit with the files under `objects/`, `comments/` and `notes/`, and the records of
 * the comment and the note. The colours are drawn by WebGL, which a WebDriver test cannot read;
 * the demo reads what the core gives the viewport to colour (the marks of `compare_scene`), the
 * colours themselves the unit tests check (`tests/compare-*.test.tsx`).
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import type { ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseLeftTab, methodButton, panelSwitch, snapButton, titleBar } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  expectHint,
  expectHistory,
  git,
  readRecord,
  selectAt,
  tabTitles,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M8-Vergleich";

/** The author of the Model Commits, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** The branches of the demo: the one every project starts on, and the one it creates. */
const MAIN = "main";
const VARIANT = "variante";

/** The titles of the Model Commits. */
const FIRST_COMMIT = "Wand mit Fenster";
const VARIANT_COMMIT = "Neue Wand, Fenster verschoben";
const LAST_COMMIT = "Wand übernommen, kommentiert, notiert";

/** The first entry of the list of the branch button (#376). */

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle, y downwards, so a point (x, y) in
 * metres is at (50 x, −50 y). With „Rasterfang“ every click lands on the grid of 0.1 m.
 */
const PX_PER_METRE = 50;
function px(x: number, y: number): { x: number; y: number } {
  return { x: Math.round(x * PX_PER_METRE), y: Math.round(-y * PX_PER_METRE) };
}

// The first wall, 6 m from (-2, -2) to (4, -2), with a window 1.5 m along it, moved on
// `variante` by 2 m; the new wall of `variante`, 6 m from (-2, 1) to (4, 1), well away from it.
const WALL_ID = "wall-001";
const WINDOW_ID = "window-001";
const WALL = { start: px(-2, -2), end: px(4, -2) };
const WINDOW = { at: px(-0.5, -2), exterior: px(-0.5, -2.6), inHole: px(-0.5, -2.04) };
const WINDOW_TARGET = px(1.5, -2.04);
const DRAWN_CENTRE = 1.5;
const MOVED_CENTRE = 3.5;
/**
 * The new wall has a Branch ID in `variante` (`wall~VA-…`, ADR 0019, read from its folder) and
 * gets the next Main ID when it is taken over into `main` (#460).
 */
const NEW_WALL_ID = "wall-002";
const NEW_WALL_BRANCH_PREFIX = "wall~VA-";
const NEW_WALL = { start: px(-2, 1), end: px(4, 1) };
const ON_NEW_WALL = px(1, 1);

/** The Storey of the floor plan the demo draws in, the only one of a new project. */
const STOREY_ID = "storey-ground";

/** The base of the Compare Mode as its choice „Basis“ names it (#394). */
const BASE_VALUE = `branch:${MAIN}`;

/** What the Compare Mode says about what it compares (#394). */
const COMPARE_CAPTION = `Branch ${VARIANT} gegen Branch ${MAIN}`;

/** The comment and the note. */
const COMMENT_TEXT = "Diese Wand noch mit der Statik abstimmen.";
const NOTE_TITLE = "Nächste Schritte";
const NOTE_TEXT = `Zuerst #${NEW_WALL_ID} prüfen, dann das Fenster.`;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;
/** The Branch ID of the new wall in `variante`. */
let newWallBranchId = "";

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m8v-"));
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

test("the demo of M8 Teil B: a view on variante next to main, the Compare Mode of that view against main colours the new wall and the moved window, the new wall is taken over into main, a comment and a note with #wall-002 follow, and the Model Commit holds their files", async () => {
  await step("„Neues Projekt“ and „Rasterfang“ on; the branch button of the panel „Git“ shows main", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await mainPlan().waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
    await chooseLeftTab(browser(), "Git");
    await expectCurrentBranch(MAIN);
  });

  await step("„Wand“ draws a wall of 6 m, „Fenster“ sets a window into it; a Model Commit records both", async () => {
    const plan = await mainPlan();
    await chooseTool("Wand");
    await methodButton(browser(), "Einzeln").click();
    await plan.click(WALL.start);
    await plan.click(WALL.end);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await chooseTool("Fenster");
    await plan.click(WINDOW.at);
    await expectHint(/auf die Außenseite der Wand klicken/);
    await plan.click(WINDOW.exterior);
    await expectHistory({ undo: "Fenster anlegen", redo: null });
    expectNear(centreOfWindow(), DRAWN_CENTRE);
    await modelCommit(FIRST_COMMIT);
    expect(git("log", "--format=%s").trimEnd().split("\n")).toEqual([FIRST_COMMIT]);
  });

  await step(`„Neuer Branch…“ makes ${VARIANT}: the window moves 2 m along the wall, a second wall is drawn, a Model Commit records both`, async () => {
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

    const plan = await mainPlan();
    await chooseTool("Auswahl");
    await selectAt(plan, WINDOW.inHole, WINDOW_ID);
    // On a selected window the click on its body starts „Entlang der Wand verschieben“.
    await plan.click(WINDOW.inHole);
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await plan.click(WINDOW_TARGET);
    await expectHistory({ undo: "Öffnung verschieben", redo: null });
    expectNear(centreOfWindow(), MOVED_CENTRE);

    await chooseTool("Wand");
    await plan.click(NEW_WALL.start);
    await plan.click(NEW_WALL.end);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    // Drawn in `variante`, the wall has a Branch ID with the Branch Code of `variante`.
    await expect.poll(newWallFolders, { timeout: WAIT_TIMEOUT_MS }).toHaveLength(1);
    [newWallBranchId] = newWallFolders();
    expect(axisOf(newWallBranchId)).toEqual([
      [-2, 1],
      [4, 1],
    ]);
    await modelCommit(VARIANT_COMMIT);
    expect(git("log", "-1", "--format=%s", VARIANT).trim()).toBe(VARIANT_COMMIT);
  });

  await step(`a click on ${MAIN} in the list of the branch button switches back: it has no second wall, its window is where it was drawn`, async () => {
    await openBranchList();
    await branchOption(MAIN).click();
    await expectCurrentBranch(MAIN);
    await expect.poll(() => existsSync(recordPath(newWallBranchId)), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
    expectNear(centreOfWindow(), DRAWN_CENTRE);
  });

  await step(`„View auf Branch öffnen“ in the context menu of ${VARIANT} opens its view in a tab next to the floor plan of ${MAIN}`, async () => {
    await chooseFromBranchMenu(VARIANT, "View auf Branch öffnen");
    await viewPlan().waitForDisplayed();
    const titles = (await tabTitles()).map((title) => title.toLowerCase());
    expect(titles.some((title) => title.startsWith("grundriss erdgeschoss") && title.includes(VARIANT))).toBe(true);
    expect(titles.some((title) => title.startsWith("grundriss erdgeschoss") && !title.includes(VARIANT))).toBe(true);
    // Read only: the band names the branch.
    expect(await view().$(".read-only-band").getText()).toContain(`Nur lesbar: ${VARIANT}`);
  });

  await step(`the switch „Vergleich“ of the view with the base „${MAIN}“ (branch): the panel „Änderungen“ lists the new wall as added and the window as changed, and the core marks them so`, async () => {
    const compare = view().$('[role="group"][aria-label="Vergleich"]');
    const toggle = compare.$(namedButton("Vergleich"));
    expect(await toggle.getAttribute("aria-pressed")).toBe("false");
    await toggle.click();
    await expect.poll(() => toggle.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("true");

    const base = compare.$('select[aria-label="Basis"]');
    expect(await base.getValue()).toBe("lastCommit");
    expect(await base.$$("optgroup").map((group) => group.getAttribute("label"))).toEqual(["Branch…", "Commit…"]);
    await base.selectByAttribute("value", BASE_VALUE);
    await expect
      .poll(() => compare.$(".compare-switch-caption").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(COMPARE_CAPTION);

    // The panel „Änderungen“ shows up beside the view.
    const changes = browser().$('.changes-panel ul[aria-label="Änderungen"]');
    await changes.waitForDisplayed();
    // One row per component with its letter, sorted: the order is the core's.
    const rows = async () =>
      (
        await changes.$$("li.git-change").map(async (row) => [
          await row.$(".git-change-title").getText(),
          await row.$(".git-change-letter").getAttribute("aria-label"),
        ])
      ).sort();
    await expect.poll(rows, { timeout: WAIT_TIMEOUT_MS }).toEqual([
      [`Fenster ${WINDOW_ID} in ${WALL_ID}`, "geändert"],
      [`Wand ${newWallBranchId}`, "neu"],
    ]);

    // What the viewport colours: the new wall blue (added), the window old and new (changed).
    const comparison = await compareScene();
    expect(comparison.marks).toEqual(
      expect.arrayContaining([
        { entityId: newWallBranchId, change: "added" },
        { entityId: WINDOW_ID, change: "changed" },
      ]),
    );
    expect(comparison.marks).toHaveLength(2);

    // „Geändert violett“ is the other way of drawing the window; it switches on and off.
    const violet = compare.$(namedButton("Geändert violett"));
    expect(await violet.getAttribute("aria-pressed")).toBe("false");
    await violet.click();
    await expect.poll(() => violet.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("true");
    await violet.click();
    await expect.poll(() => violet.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("false");
  });

  await step(`the new wall is selected in the view; „Auswahl in ${MAIN} übernehmen“ takes it over: it is a Working Change of ${MAIN}, the window stays`, async () => {
    const takeOver = view().$(`button=Auswahl in ${MAIN} übernehmen`);
    expect(await takeOver.isEnabled()).toBe(false);
    await selectAt(await viewPlan(), ON_NEW_WALL, newWallBranchId);
    await expect.poll(() => takeOver.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await takeOver.click();
    // Arrived in `main`, it has the next Main ID and keeps its Branch ID as `branchId` (#460).
    await expect.poll(() => existsSync(recordPath(NEW_WALL_ID)), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    expect(axisOf(NEW_WALL_ID)).toEqual([
      [-2, 1],
      [4, 1],
    ]);
    expect(readRecord<{ branchId?: string }>(path.join("objects", NEW_WALL_ID, "object.json")).branchId).toBe(
      newWallBranchId,
    );
    expect(newWallFolders()).toEqual([]);
    expectNear(centreOfWindow(), DRAWN_CENTRE);
    expect(git("status", "--porcelain")).toContain(`objects/${NEW_WALL_ID}/`);
    const changes = gitPanel().$('ul[aria-label="Working Changes"]');
    await expect
      .poll(() => changes.$$(".git-change-title").map((title) => title.getText()), { timeout: WAIT_TIMEOUT_MS })
      .toContain(`Wand ${NEW_WALL_ID}`);
  });

  await step(`„Kommentar…“ in the context menu of the taken-over wall in the floor plan of ${MAIN} attaches a Comment Thread to it`, async () => {
    // The title may name the branch („· main“), so the tab is found by its start.
    await clickMainTab();
    const plan = await mainPlan();
    await plan.waitForDisplayed();
    await chooseTool("Auswahl");
    // The floor plan keeps no scale of 50 px per metre once it was hidden: the row of the wall in
    // the Working Changes selects it and moves the view to it, so it lies in the middle.
    await gitPanel().$(`button=Wand ${NEW_WALL_ID}`).click();
    await expectHint(NEW_WALL_ID);
    // The selection fills the infobox a moment later (#430) and the floor plan loses height, so the
    // wall no longer lies in the middle: the row moves the view to it once more, at its final size.
    await browser().$('[role="group"][aria-label="Infobox"]').waitForDisplayed();
    await gitPanel().$(`button=Wand ${NEW_WALL_ID}`).click();
    await plan.click({ button: "right" });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Kommentar…").click();
    await menu.waitForExist({ reverse: true });
    const dialog = await browser().$("dialog[open]").getElement();
    await dialog.waitForDisplayed();
    await dialog.$("textarea").setValue(COMMENT_TEXT);
    await dialog.$("button=Anlegen").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Kommentar anlegen", redo: null });

    const thread = readRecord<CommentRecord>(path.join("comments", "comment-001.json"));
    expect(thread.references.objectRefs).toEqual([NEW_WALL_ID]);
    expect(thread.resolved).toBe(false);
    expect(Object.values(thread.entries).map((entry) => [entry.author, entry.text])).toEqual([
      [AUTHOR.name, COMMENT_TEXT],
    ]);
  });

  await step(`the panel „Notizblock“: „Neue Notiz“ gets a title and a text with #${NEW_WALL_ID}, saved when the field is left`, async () => {
    // The panel is there from the start (right tab „Panels“); its switch hides it, so it only
    // switches the panel on if it is not there.
    const notes = browser().$(".notes");
    if (!(await notes.isDisplayed())) {
      await panelSwitch(browser(), "Notizblock").click();
    }
    await notes.waitForDisplayed();
    await notes.$('button[aria-label="Neue Notiz"]').click();
    const title = notes.$(".note-editor").$("input");
    await title.waitForDisplayed();
    await title.setValue(NOTE_TITLE);
    await notes.$(".note-editor").$("textarea").setValue(NOTE_TEXT);
    // Leaving the field saves it.
    await title.click();
    await expect
      .poll(() => existsSync(path.join(projectFolder, "notes", "note-001.json")), { timeout: WAIT_TIMEOUT_MS })
      .toBe(true);
    await expect
      .poll(() => readRecord<NoteRecord>(path.join("notes", "note-001.json")).text, { timeout: WAIT_TIMEOUT_MS })
      .toBe(NOTE_TEXT);
    const note = readRecord<NoteRecord>(path.join("notes", "note-001.json"));
    expect(note.title).toBe(NOTE_TITLE);
    expect(note.author).toBe(AUTHOR.name);
    await notes.$('li[aria-label="note-001"]').waitForDisplayed();
  });

  await step("a Model Commit records the wall, the comment and the note", async () => {
    await chooseLeftTab(browser(), "Git");
    await modelCommit(LAST_COMMIT);
    expect(git("log", "-1", "--format=%s").trim()).toBe(LAST_COMMIT);
  });

  await step("outside the app: `git show --stat` of the commit lists the files of the wall, the comment and the note, and not the window of the other branch", async () => {
    const stat = git("show", "--stat", "--format=", "HEAD");
    const files = stat
      .split("\n")
      .map((line) => line.split("|")[0].trim())
      .filter((file) => file !== "");
    expect(files.filter((file) => file.startsWith(`objects/${NEW_WALL_ID}/`)).length).toBeGreaterThan(0);
    expect(files).toContain("comments/comment-001.json");
    expect(files).toContain("notes/note-001.json");
    expect(files.some((file) => file.includes(WINDOW_ID))).toBe(false);
    expect(git("status", "--porcelain")).toBe("");
    // The branches: variante is as its own commit left it.
    expect(git("log", "-1", "--format=%s", VARIANT).trim()).toBe(VARIANT_COMMIT);
    expect(git("branch", "--show-current").trim()).toBe(MAIN);
  });

  passed = true;
});

/** The comment and note records the demo reads. */
interface CommentRecord {
  references: { objectRefs: string[] };
  resolved: boolean;
  entries: Record<string, { author: string; time: string; text: string }>;
}
interface NoteRecord {
  title: string;
  text: string;
  author: string;
}

/** The view on `variante`: its floor plan and head. */
function view(): ChainablePromiseElement {
  return browser().$(".branch-floor-plan");
}

/** The floor plan in the view on `variante`, named by the title of its tab. */
function viewPlan(): ChainablePromiseElement {
  return browser().$(`[role="img"][aria-label="Grundriss Erdgeschoss · ${VARIANT}"]`);
}

/** The panel „Git“ at the left (#376): the branch button, the Working Changes, the history. */
function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/** The list of the branch button „⎇ <Branch> ▾“ (#376), there while it is folded out. */
function branchList(): ChainablePromiseElement {
  return gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
}

/** The symbol button „Neuer Branch…“ in the head of the history (#427). */
function newBranchButton(): ChainablePromiseElement {
  return gitPanel().$('button[aria-label="Neuer Branch…"]');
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
 * A Model Commit from the panel „Git“ (#374): `title` in its field, then „Commit“; the panel
 * confirms it, the field is empty again, and nothing is left to commit.
 */
async function modelCommit(title: string): Promise<void> {
  const titleField = gitPanel().$('input[aria-label="Titel"]');
  await titleField.setValue(title);
  await gitPanel().$("button.git-commit-button").click();
  await gitPanel().$(`p[role="status"]=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  expect(await titleField.getValue()).toBe("");
  expect(git("status", "--porcelain")).toBe("");
}

/** What the core gives the viewport to colour in the Compare Mode of the view on `variante`. */
async function compareScene(): Promise<{ marks: { entityId: string; change: string }[] }> {
  return browser().execute(
    (storeyId, base, branch) => {
      const internals = (window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }).__TAURI_INTERNALS__;
      return internals.invoke("compare_scene", { storeyId, base, branch });
    },
    STOREY_ID,
    { kind: "branch", name: MAIN },
    VARIANT,
  ) as Promise<{ marks: { entityId: string; change: string }[] }>;
}

/** The folders under `objects/` of walls with a Branch ID of `variante`. */
function newWallFolders(): string[] {
  const objects = path.join(projectFolder, "objects");
  return existsSync(objects)
    ? readdirSync(objects).filter((name) => name.startsWith(NEW_WALL_BRANCH_PREFIX))
    : [];
}

/** The path of the record of the wall `entityId` in the project folder. */
function recordPath(entityId: string): string {
  return path.join(projectFolder, "objects", entityId, "object.json");
}

/** The distance of the centre of the window from the start of the wall in its file, in metres. */
function centreOfWindow(): number {
  return readRecord<{ parameters: { opening: { centerDistanceAlongHost: number } } }>(
    path.join("objects", WALL_ID, `${WINDOW_ID}.json`),
  ).parameters.opening.centerDistanceAlongHost;
}

/**
 * The floor plan of the Erdgeschoss of the current branch, named by the title of its tab; the
 * title may name the branch („· main“), the view on `variante` is another one.
 */
function mainPlan(): ChainablePromiseElement {
  return browser().$(
    `[role="img"][aria-label^="Grundriss Erdgeschoss"]:not([aria-label*="· ${VARIANT}"])`,
  );
}

/** Clicks the tab of the floor plan of the current branch, not that of the view on `variante`. */
async function clickMainTab(): Promise<void> {
  for (const tab of await browser().$$("button.shell-tab")) {
    // The name as written, not as shown: CSS may put the tabs in capitals.
    const name = String(await tab.getProperty("textContent")).toLowerCase();
    if (name.startsWith("grundriss erdgeschoss") && !name.includes(VARIANT)) {
      await tab.click();
      return;
    }
  }
  throw new Error("no tab of the floor plan of the current branch");
}

/** Checks that `metres` is within a pixel of the floor plan of `expected`. */
function expectNear(metres: number, expected: number): void {
  expect(Math.abs(metres - expected), `${metres} m, expected ${expected} m`).toBeLessThanOrEqual(1 / PX_PER_METRE);
}

/** XPath of the button `name`, whether it is a text button or a symbol with an accessible name. */
function namedButton(name: string): string {
  return `.//button[@aria-label="${name}" or normalize-space(.)="${name}"]`;
}
