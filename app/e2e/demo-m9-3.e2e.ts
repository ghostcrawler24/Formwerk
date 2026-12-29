/**
 * End-to-end test of the „Fertig, wenn“ demo of M9.3 in the running desktop app (ADR 0001,
 * Seam D, #466, ADR 0019): two computers, each a project folder with a user-local data folder of
 * its own, work on one repository on the fake GitHub of a debug build, as in the demo of M9.
 *
 * Computer A: new project → a wall on `main` (`wall-001`), a Model Commit, „Mit GitHub
 * verbinden“ → „Neuer Branch…“ `dachvariante` with the Branch Code `DV` → a wall with a window
 * (`wall~DV-…`, `window~DV-…`) and a comment on the wall that names it `#wall~DV-…` → a Model
 * Commit, „Push“. Computer B: „Von GitHub öffnen…“ → switches to `dachvariante` → a second wall
 * (`wall~DV-…`), a Model Commit, „Push“ → switches to `main` → a wall there (`wall-002`), a Model
 * Commit, „Push“. Computer A again: „Pull“ on `dachvariante` → „In main mergen“ on `main`: right
 * before its Push someone else pushes `main` (`FORMWERK_E2E_REJECT_MERGE_PUSH`), GitHub refuses
 * it, the app merges again on the new state with the old answers and pushes; the walls and the
 * window get the next Main IDs (`wall-003`, `wall-004`, `window-001`), hosts before subblocks.
 * Computer B again: „Branch aktualisieren“ on `dachvariante` takes these Main IDs in, without a
 * second copy of any wall; the comment written with `#wall~DV-…` shows `#wall-003` with the
 * tooltip „früher wall~DV-…“, and its link selects the wall.
 *
 * Outside the app, `git log` in the bare repository has the refused Push (the commit of someone
 * else under the merge commit), and the files of `main` there have the Main IDs with `branchId`,
 * the window its `hostRef` on the Main ID of its wall and the Provenance file of the merge the
 * `mainIds`.
 *
 * The Branch IDs have a random part from the system, so the test reads them from the files.
 * Only one app runs at a time (tauri-driver listens on one port), so the computers take turns.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import {
  chooseLeftTab,
  chooseRightTab,
  methodButton,
  panelSwitch,
  snapButton,
  titleBar,
  toolButton,
} from "./shellButtons";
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
  git,
  gitIn,
  movePointer,
  readRecord,
  release,
  selectAt,
  typeOver,
} from "./support";

/** The folder of the project of A; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M9-3";
/** The new, empty folder B clones into. */
const CLONE_NAME = "E2E-Projekt-M9-3-B";

/** The bare repository of the fake GitHub, and its name there (login of the fake account). */
const REPOSITORY_FOLDER = "haus-m9-3.git";
const REPOSITORY_NAME = "formwerk-e2e/haus-m9-3";

/** The authors of the Model Commits of the two computers, set in their repositories. */
const AUTHOR_A = { name: "Rechner A", email: "a@formwerk.invalid" };
const AUTHOR_B = { name: "Rechner B", email: "b@formwerk.invalid" };
/** The author of the commit the debug build pushes before the first Push of „In main mergen“. */
const SOMEONE_ELSE = "Jemand anderes";
const FOREIGN_COMMIT = "Fremder Commit auf main";

const MAIN = "main";
/** The branch of A, with the Branch Code A gives it instead of the one suggested. */
const VARIANT = "dachvariante";
const CODE = "DV";
const SUGGESTED_CODE = "DA";

/** The Model Commits. */
const COMMIT_A_MAIN = "Erste Wand";
const COMMIT_A_VARIANT = "Wand mit Fenster";
const COMMIT_B_VARIANT = "Zweite Wand im Dach";
const COMMIT_B_MAIN = "Wand auf main";
const MERGE_COMMIT = `Merge ${VARIANT} in ${MAIN}`;

/** The Main IDs: drawn on `main`, and given out by the merge into `main`. */
const FIRST_WALL = "wall-001";
const MAIN_WALL_B = "wall-002";
const VARIANT_WALL_A = "wall-003";
const VARIANT_WALL_B = "wall-004";
const VARIANT_WINDOW = "window-001";

/**
 * The points the demo clicks, in metres of the project. A floor plan opened empty shows the
 * origin in its middle at 50 px per metre, but one opened with walls (B after the clone) shows
 * them all at a scale of its own, and the infobox moves the plan: before its clicks the demo
 * reads from the status bar where the plan shows the project ({@link planView}). With
 * „Rasterfang“ every click lands on the grid of 0.1 m. The walls lie well apart, so none snaps
 * to another.
 */
interface PlanPoint {
  x: number;
  y: number;
}
interface Wall {
  start: PlanPoint;
  end: PlanPoint;
}
/** The wall of A on `main`, 6 m from (-2, -3) to (4, -3). */
const FIRST: Wall = { start: { x: -2, y: -3 }, end: { x: 4, y: -3 } };
/** The wall of A on `dachvariante`, 6 m from (-2, 0) to (4, 0), its window 3 m along it. */
const VARIANT_A: Wall = { start: { x: -2, y: 0 }, end: { x: 4, y: 0 } };
const ON_VARIANT_A: PlanPoint = { x: 3, y: 0 };
const WINDOW = { at: { x: 1, y: 0 }, exterior: { x: 1, y: -0.6 } };
/** The wall of B on `dachvariante`, 6 m from (-2, 3) to (4, 3). */
const VARIANT_B: Wall = { start: { x: -2, y: 3 }, end: { x: 4, y: 3 } };
/** The wall of B on `main`, 6 m from (-2, -1.5) to (4, -1.5). */
const MAIN_B: Wall = { start: { x: -2, y: -1.5 }, end: { x: 4, y: -1.5 } };

/** The folders of a computer: its project, its user-local data, the data of its WebView2. */
interface Computer {
  readonly project: string;
  readonly userData: string;
  readonly webview: string;
}

let temporary = "";
let repository = "";
let computerA: Computer;
let computerB: Computer;
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

/** The Branch IDs A and B drew, read from their files. */
let wallOfA = "";
let windowOfA = "";
let wallOfB = "";
let commentId = "";
/** The comment of A on its wall, naming it by its Branch ID. */
let commentText = "";

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(() => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m9-3-"));
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
  const computer = (name: string, project: string): Computer => ({
    project: path.join(temporary, name, project),
    userData: path.join(temporary, name, "user-data"),
    webview: path.join(temporary, name, "webview"),
  });
  computerA = computer("a", PROJECT_NAME);
  computerB = computer("b", CLONE_NAME);
  mkdirSync(computerA.project, { recursive: true });
  mkdirSync(computerB.project, { recursive: true });
  // The repository on GitHub, empty, with `main` as its standard branch.
  const remote = path.join(temporary, "remote");
  mkdirSync(remote);
  repository = path.join(remote, REPOSITORY_FOLDER);
  gitIn(remote, "init", "--bare", "--initial-branch=main", repository);
});

afterAll(async () => {
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M9.3: a wall with a window in dachvariante (DV) on computer A, a second wall there and one on main from computer B; „In main mergen“ on A gets a refused Push, merges again and gives the Main IDs, hosts before subblocks; „Branch aktualisieren“ on B takes them in without a second copy, and a comment with #wall~DV-… shows the Main ID with „früher …“", async () => {
  await step("computer A: „Neues Projekt“, a wall on main gets the Main ID wall-001, a Model Commit; „Mit GitHub verbinden“ pushes main", async () => {
    await start(computerA, computerA.project);
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    setAuthor(AUTHOR_A);
    await gridSnapOn();
    expect(await drawWall(FIRST)).toBe(FIRST_WALL);
    expectAxis(FIRST_WALL, FIRST);
    expect(objectFolders()).toEqual([FIRST_WALL]);

    await chooseLeftTab(browser(), "Git");
    await modelCommit(COMMIT_A_MAIN);
    const list = gitPanel().$("select.git-connect-field");
    await list.$(`option=${REPOSITORY_NAME}`).waitForExist();
    await list.selectByVisibleText(REPOSITORY_NAME);
    await list.parentElement().$("button=Verbinden").click();
    await expect
      .poll(() => gitPanel().$("a.git-remote-link").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(REPOSITORY_NAME);
    expect(repositoryLog(MAIN)).toEqual([`${AUTHOR_A.name}: ${COMMIT_A_MAIN}`]);
  });

  await step(`computer A: „Neuer Branch…“ ${VARIANT} suggests the Branch Code ${SUGGESTED_CODE}; with ${CODE} instead it becomes the current branch`, async () => {
    await gitPanel().$('button[aria-label="Neuer Branch…"]').click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The fields „Name“ and „Kürzel“; the code follows the name until it is typed over.
    const name = dialog.$$("input")[0];
    const code = dialog.$$("input")[1];
    await name.setValue(VARIANT);
    await expect.poll(() => code.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(SUGGESTED_CODE);
    await typeOver(code, CODE);
    const create = dialog.$("button=Anlegen");
    await expect.poll(() => create.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await create.click();
    await dialog.waitForExist({ reverse: true });
    await expectCurrentBranch(VARIANT);
    expect(git("branch", "--show-current").trim()).toBe(VARIANT);
    expect(readRecord<{ codes: Record<string, string> }>("branch-codes.json").codes).toEqual({
      [VARIANT]: CODE,
    });
  });

  await step(`computer A: in ${VARIANT} a wall and a window in it get Branch IDs wall~${CODE}-… and window~${CODE}-…; „Kommentar…“ attaches a comment that names the wall #wall~${CODE}-…; a Model Commit and „Push“`, async () => {
    wallOfA = await drawWall(VARIANT_A);
    expect(wallOfA).toMatch(new RegExp(`^wall~${CODE}-[0-9a-z]+$`));
    expectAxis(wallOfA, VARIANT_A);

    const plan = await floorPlan();
    await chooseTool("Fenster");
    let view = await planView(plan);
    await plan.click(offsetOf(view, WINDOW.at));
    await expectHint(/auf die Außenseite der Wand klicken/);
    await plan.click(offsetOf(view, WINDOW.exterior));
    await expectHistory({ undo: "Fenster anlegen", redo: null });
    const windows = subblocksOf(wallOfA);
    expect(windows).toHaveLength(1);
    windowOfA = windows[0];
    expect(windowOfA).toMatch(new RegExp(`^window~${CODE}-[0-9a-z]+$`));
    expect(windowRecord(wallOfA, windowOfA).references.hostRef).toBe(wallOfA);

    commentText = `#${wallOfA} mit der Statik abstimmen.`;
    await chooseTool("Auswahl");
    view = await planView(plan);
    await selectAt(plan, offsetOf(view, ON_VARIANT_A), wallOfA);
    // The infobox of the selection may have moved the plan.
    view = await planView(plan);
    await plan.click({ button: "right", ...offsetOf(view, ON_VARIANT_A) });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Kommentar…").click();
    await menu.waitForExist({ reverse: true });
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("textarea").setValue(commentText);
    await dialog.$("button=Anlegen").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Kommentar anlegen", redo: null });
    const comments = recordsIn("comments");
    expect(comments).toHaveLength(1);
    commentId = comments[0];
    expect(commentId).toMatch(new RegExp(`^comment~${CODE}-[0-9a-z]+$`));
    const thread = comment(commentId);
    expect(thread.references.objectRefs).toEqual([wallOfA]);
    expect(Object.values(thread.entries).map((entry) => entry.text)).toEqual([commentText]);

    await chooseLeftTab(browser(), "Git");
    await modelCommit(COMMIT_A_VARIANT);
    await exchange("Push");
    expect(gitIn(repository, "rev-parse", VARIANT).trim()).toBe(git("rev-parse", VARIANT).trim());
  });

  await step(`computer B: „Von GitHub öffnen…“ clones ${REPOSITORY_NAME}; ${VARIANT} from the Remote becomes the current branch, a second wall there gets a Branch ID wall~${CODE}-…; a Model Commit and „Push“`, async () => {
    await stop();
    await start(computerB, computerB.project);
    await browser().$("button=Von GitHub öffnen…").click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$('ul[aria-label="Repositorys"]').$(`button=${REPOSITORY_NAME}`).click();
    await dialog.$("button=Ordner wählen…").click();
    await expect
      .poll(() => dialog.$('input[placeholder="Neuer oder leerer Ordner"]').getValue(), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe(computerB.project);
    await dialog.$("button=Öffnen").click();
    await dialog.waitForExist({ reverse: true, timeout: WAIT_TIMEOUT_MS });
    await expect
      .poll(async () => (await projectState<{ folder: string }>()).folder, { timeout: WAIT_TIMEOUT_MS })
      .toBe(computerB.project);
    projectFolder = computerB.project;
    await floorPlan().waitForDisplayed();
    setAuthor(AUTHOR_B);

    await chooseLeftTab(browser(), "Git");
    await switchTo(VARIANT);
    await expect.poll(objectFolders, { timeout: WAIT_TIMEOUT_MS }).toEqual([FIRST_WALL, wallOfA]);
    await gridSnapOn();
    wallOfB = await drawWall(VARIANT_B);
    expectAxis(wallOfB, VARIANT_B);
    expect(wallOfB).toMatch(new RegExp(`^wall~${CODE}-[0-9a-z]+$`));

    await chooseLeftTab(browser(), "Git");
    await modelCommit(COMMIT_B_VARIANT);
    await exchange("Push");
    expect(repositoryLog(VARIANT)[0]).toBe(`${AUTHOR_B.name}: ${COMMIT_B_VARIANT}`);
  });

  await step(`computer B: on ${MAIN} a wall gets the next Main ID ${MAIN_WALL_B}; a Model Commit and „Push“`, async () => {
    await switchTo(MAIN);
    await expect.poll(objectFolders, { timeout: WAIT_TIMEOUT_MS }).toEqual([FIRST_WALL]);
    expect(await drawWall(MAIN_B)).toBe(MAIN_WALL_B);
    expectAxis(MAIN_WALL_B, MAIN_B);
    expect(objectFolders()).toEqual([FIRST_WALL, MAIN_WALL_B]);

    await chooseLeftTab(browser(), "Git");
    await modelCommit(COMMIT_B_MAIN);
    await exchange("Push");
    expect(repositoryLog(MAIN)).toEqual([
      `${AUTHOR_B.name}: ${COMMIT_B_MAIN}`,
      `${AUTHOR_A.name}: ${COMMIT_A_MAIN}`,
    ]);
  });

  await step(`computer A again: „Pull“ on ${VARIANT} brings the wall of B`, async () => {
    await stop();
    await start(computerA, computerA.project);
    await browser().$(`.recent-project-name=${PROJECT_NAME}`).click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    projectFolder = computerA.project;
    await floorPlan().waitForDisplayed();
    await chooseLeftTab(browser(), "Git");
    await expectCurrentBranch(VARIANT);

    await exchange("Pull");
    await expect
      .poll(objectFolders, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([FIRST_WALL, wallOfA, wallOfB].sort());
  });

  await step(`computer A: on ${MAIN} „In ${MAIN} mergen“ of ${VARIANT} fetches ${MAIN} with the wall of B; „Merge abschließen“ pushes, GitHub refuses the first Push, the merge runs again and is pushed; the walls get ${VARIANT_WALL_A} and ${VARIANT_WALL_B}, the window ${VARIANT_WINDOW}`, async () => {
    await switchTo(MAIN);
    await expect.poll(objectFolders, { timeout: WAIT_TIMEOUT_MS }).toEqual([FIRST_WALL]);
    await chooseFromBranchMenu(VARIANT, `In ${MAIN} mergen`);
    await answerAllAndFinish();
    await expectCurrentBranch(MAIN);
    expect(await gitPanel().$('p[role="alert"]').isExisting()).toBe(false);

    await expect
      .poll(objectFolders, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([FIRST_WALL, MAIN_WALL_B, VARIANT_WALL_A, VARIANT_WALL_B]);
    expectAxis(VARIANT_WALL_A, VARIANT_A);
    expectAxis(VARIANT_WALL_B, VARIANT_B);
    expect(readRecord<{ branchId?: string }>(objectFile(VARIANT_WALL_A)).branchId).toBe(wallOfA);
    expect(readRecord<{ branchId?: string }>(objectFile(VARIANT_WALL_B)).branchId).toBe(wallOfB);
    expect(subblocksOf(VARIANT_WALL_A)).toEqual([VARIANT_WINDOW]);
    const window = windowRecord(VARIANT_WALL_A, VARIANT_WINDOW);
    expect(window.references.hostRef).toBe(VARIANT_WALL_A);
    expect(window.branchId).toBe(windowOfA);
    expect(git("status", "--porcelain")).toBe("");
    // Pushed: `main` of GitHub is the merge commit of A.
    expect(gitIn(repository, "rev-parse", MAIN).trim()).toBe(git("rev-parse", MAIN).trim());
  });

  await step(`computer B again: on ${VARIANT} „Branch aktualisieren“ takes the merge of ${MAIN} in: the same Main IDs, no wall twice; the comment shows #${VARIANT_WALL_A} with „früher wall~${CODE}-…“, and its link selects the wall`, async () => {
    await stop();
    await start(computerB, computerB.project);
    // The clone keeps the name of the project, whatever its folder is called.
    await browser().$(`.recent-project-name=${PROJECT_NAME}`).click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    expect((await projectState<{ folder: string }>()).folder).toBe(computerB.project);
    projectFolder = computerB.project;
    await floorPlan().waitForDisplayed();
    await chooseLeftTab(browser(), "Git");
    await expectCurrentBranch(MAIN);
    await switchTo(VARIANT);
    await expect
      .poll(objectFolders, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([FIRST_WALL, wallOfA, wallOfB].sort());

    await chooseFromBranchMenu(VARIANT, "Branch aktualisieren");
    await answerAllAndFinish();
    await expectCurrentBranch(VARIANT);
    await expect
      .poll(objectFolders, { timeout: WAIT_TIMEOUT_MS })
      .toEqual([FIRST_WALL, MAIN_WALL_B, VARIANT_WALL_A, VARIANT_WALL_B]);
    expect(subblocksOf(VARIANT_WALL_A)).toEqual([VARIANT_WINDOW]);
    expect(git("status", "--porcelain")).toBe("");
    expect(git("log", "-1", "--format=%s").trim()).toBe(`${MAIN} in ${VARIANT} aktualisiert`);

    // The comment keeps its text, and is attached to the wall by its Main ID now.
    const [threadId] = recordsIn("comments");
    const thread = comment(threadId);
    expect(thread.references.objectRefs).toEqual([VARIANT_WALL_A]);
    expect(Object.values(thread.entries).map((entry) => entry.text)).toEqual([commentText]);

    await chooseRightTab(browser(), "Panels");
    const comments = browser().$("ul.comments-threads");
    if (!(await comments.isDisplayed())) {
      await panelSwitch(browser(), "Kommentare").click();
    }
    await comments.waitForDisplayed();
    const link = comments.$("button.ai-ref-link");
    await expect.poll(() => link.getText(), { timeout: WAIT_TIMEOUT_MS }).toBe(`#${VARIANT_WALL_A}`);
    expect(await link.getAttribute("title")).toBe(`früher ${wallOfA} · Im Modell auswählen`);
    await chooseTool("Auswahl");
    await link.click();
    await expectHint(VARIANT_WALL_A);
  });

  await step("outside the app: `git log` in the bare repository has the commit of someone else under the merge commit of A, which names the Main IDs; the files of main there have them with branchId, the window its hostRef, the Provenance file of the merge its mainIds, hosts before subblocks", async () => {
    expect(repositoryLog(MAIN, "--first-parent")).toEqual([
      `${AUTHOR_A.name}: ${MERGE_COMMIT}`,
      `${SOMEONE_ELSE}: ${FOREIGN_COMMIT}`,
      `${AUTHOR_B.name}: ${COMMIT_B_MAIN}`,
      `${AUTHOR_A.name}: ${COMMIT_A_MAIN}`,
    ]);
    // The merge commit has the commit of someone else and the last commit of B in dachvariante
    // as its parents: the first Push was refused, the second merge went on the new state.
    const [, ...parents] = gitIn(repository, "rev-list", "--parents", "-n", "1", MAIN).trim().split(" ");
    expect(parents).toEqual([
      gitIn(repository, "rev-parse", `${MAIN}~1`).trim(),
      gitIn(repository, "rev-parse", VARIANT).trim(),
    ]);
    const body = gitIn(repository, "log", "-1", "--format=%b", MAIN);
    expect(body).toContain(`- ${wallOfA} heißt jetzt ${VARIANT_WALL_A}`);
    expect(body).toContain(`- ${wallOfB} heißt jetzt ${VARIANT_WALL_B}`);
    expect(body).toContain(`- ${windowOfA} heißt jetzt ${VARIANT_WINDOW}`);

    const objects = gitIn(repository, "ls-tree", "-d", "--name-only", `${MAIN}:objects`).trim().split("\n");
    expect(objects).toEqual([FIRST_WALL, MAIN_WALL_B, VARIANT_WALL_A, VARIANT_WALL_B]);
    expect(fileOnMain<{ branchId?: string }>(objectFile(VARIANT_WALL_A)).branchId).toBe(wallOfA);
    expect(fileOnMain<{ branchId?: string }>(objectFile(VARIANT_WALL_B)).branchId).toBe(wallOfB);
    expect(fileOnMain<{ branchId?: string }>(objectFile(FIRST_WALL)).branchId).toBeUndefined();
    const window = fileOnMain<WindowRecord>(`objects/${VARIANT_WALL_A}/${VARIANT_WINDOW}.json`);
    expect(window.id).toBe(VARIANT_WINDOW);
    expect(window.branchId).toBe(windowOfA);
    expect(window.references.hostRef).toBe(VARIANT_WALL_A);

    const logs = gitIn(repository, "ls-tree", "--name-only", `${MAIN}:provenance/merge`).trim().split("\n");
    expect(logs).toHaveLength(1);
    const log = fileOnMain<{ target: string; source: string; mainIds: { branchId: string; mainId: string }[] }>(
      `provenance/merge/${logs[0]}`,
    );
    expect(log.target).toBe(MAIN);
    expect(log.source).toBe(VARIANT);
    const components = log.mainIds.filter(({ mainId }) => !mainId.startsWith("comment-"));
    expect(components).toEqual([
      { branchId: wallOfA, mainId: VARIANT_WALL_A },
      { branchId: wallOfB, mainId: VARIANT_WALL_B },
      { branchId: windowOfA, mainId: VARIANT_WINDOW },
    ]);
    expect(log.mainIds).toContainEqual({ branchId: commentId, mainId: "comment-001" });
  });

  passed = true;
});

/** The parts of the record of a window the demo reads. */
interface WindowRecord {
  id: string;
  branchId?: string;
  references: { hostRef: string };
}

/** The parts of a Comment Thread the demo reads. */
interface CommentRecord {
  references: { objectRefs: string[] };
  entries: Record<string, { author: string; text: string }>;
}

/** Starts the app as `computer`, every folder dialog answering `pickedFolder`. */
async function start(computer: Computer, pickedFolder: string): Promise<void> {
  projectFolder = computer.project;
  app = await startDesktopApp({
    pickedFolder,
    userDataFolder: computer.userData,
    webviewDataFolder: computer.webview,
    githubRepository: repository,
    // Someone else pushes `main` right before the first Push of „In main mergen“ (#464).
    rejectMergePush: true,
  });
}

/** Closes the app running now. */
async function stop(): Promise<void> {
  await app?.close();
  app = undefined;
}

/** Sets `author` in the repository of the project, as in the demo of M1. */
function setAuthor(author: { name: string; email: string }): void {
  git("config", "user.name", author.name);
  git("config", "user.email", author.email);
}

/** The commits of `branch` in the bare repository, newest first, as „author: title“. */
function repositoryLog(branch: string, ...options: string[]): string[] {
  return gitIn(repository, "log", ...options, "--format=%an: %s", branch).trimEnd().split("\n");
}

/** The file `relativePath` of `main` in the bare repository, as JSON. */
function fileOnMain<T>(relativePath: string): T {
  return JSON.parse(gitIn(repository, "show", `${MAIN}:${relativePath}`)) as T;
}

/** The state of the open project as the backend gives it to the UI (`project_state`). */
async function projectState<State>(): Promise<State> {
  return browser().execute(() => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> };
    }).__TAURI_INTERNALS__;
    return internals.invoke("project_state");
  }) as Promise<State>;
}

/** Switches „Rasterfang“ on, unless it is. */
async function gridSnapOn(): Promise<void> {
  const gridSnap = snapButton(browser(), "Rasterfang");
  if ((await gridSnap.getAttribute("aria-pressed")) !== "true") {
    await gridSnap.click();
  }
  expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
}

/**
 * Draws a wall from `start` to `end` with „Wand“, method „Einzeln“, and answers with its ID, the
 * name of its new folder under `objects/` (the Undo Step may still name the wall before).
 */
async function drawWall(wall: Wall): Promise<string> {
  const before = objectFolders();
  const plan = await floorPlan();
  // A click on the tool chosen switches it off.
  if ((await toolButton(browser(), "Wand").getAttribute("aria-pressed")) !== "true") {
    await chooseTool("Wand");
  }
  await methodButton(browser(), "Einzeln").click();
  await expectHint(/Anfangspunkt klicken\.$/);
  const view = await viewShowing(plan, [wall.start, wall.end]);
  await clickPoints(plan, offsetOf(view, wall.start), offsetOf(view, wall.end));
  await expect
    .poll(() => objectFolders().length, { timeout: WAIT_TIMEOUT_MS })
    .toBe(before.length + 1);
  await expectHistory({ undo: "Wand anlegen", redo: null });
  return onlyNew(objectFolders(), before);
}

/** Where a floor plan shows the project: the point in its middle, and its scale. */
interface PlanView {
  middle: PlanPoint;
  pixelsPerMetre: number;
}

/** How far left and right of the middle {@link planView} puts the pointer to measure the scale. */
const SCALE_PIXELS = 100;

/**
 * What `plan` shows now, read from the status bar with the pointer in the middle and on both
 * sides of it (the coordinates there follow the pointer, never a snap point).
 */
async function planView(plan: WebdriverIO.Element): Promise<PlanView> {
  const left = await pointerPoint(plan, { x: -SCALE_PIXELS, y: 0 });
  const right = await pointerPoint(plan, { x: SCALE_PIXELS, y: 0 });
  const middle = await pointerPoint(plan, { x: 0, y: 0 });
  return { middle, pixelsPerMetre: (2 * SCALE_PIXELS) / (right.x - left.x) };
}

/** How close to its edge a point of the plan may lie for a click. */
const EDGE_PIXELS = 40;

/**
 * What `plan` shows once `points` lie in it: a plan opened with walls shows them at a scale of
 * its own, which may leave a new point outside; the wheel over the middle zooms out until they
 * are in.
 */
async function viewShowing(plan: WebdriverIO.Element, points: readonly PlanPoint[]): Promise<PlanView> {
  const { width, height } = await plan.getSize();
  for (let zoomedOut = 0; ; zoomedOut += 1) {
    const view = await planView(plan);
    const inside = points.every((point) => {
      const offset = offsetOf(view, point);
      return Math.abs(offset.x) < width / 2 - EDGE_PIXELS && Math.abs(offset.y) < height / 2 - EDGE_PIXELS;
    });
    if (inside) {
      return view;
    }
    if (zoomedOut === 10) {
      throw new Error(`the plan does not show ${JSON.stringify(points)} at ${JSON.stringify(view)}`);
    }
    await browser().action("wheel").scroll({ origin: plan, x: 0, y: 0, deltaY: 300 }).perform();
  }
}

/** The offset in px from the middle of a plan that shows `view` to the project point `point`. */
function offsetOf(view: PlanView, point: PlanPoint): { x: number; y: number } {
  return {
    x: Math.round((point.x - view.middle.x) * view.pixelsPerMetre),
    // Up in the plan is down on the screen.
    y: Math.round((view.middle.y - point.y) * view.pixelsPerMetre),
  };
}

/**
 * The project point the status bar shows with the pointer `offset` px from the middle of `plan`.
 * Alt keeps the snap off meanwhile: the middle may be the „Mitte“ of a wall, and resting there
 * for 500 ms has it kept for the track, whose lines catch the next click beside its place (#451).
 */
async function pointerPoint(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<PlanPoint> {
  await movePointer(plan, offset, { hold: Key.Alt });
  const text = await browser().$(".statusbar-coordinates").getText();
  await release(Key.Alt);
  const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
  if (match === null) {
    throw new Error(`the status bar shows no coordinates: ${text}`);
  }
  return { x: Number(match[1]), y: Number(match[2]) };
}

/** The folders under `objects/` of the project, sorted: one per host. */
function objectFolders(): string[] {
  const objects = path.join(projectFolder, "objects");
  if (!existsSync(objects)) {
    return [];
  }
  return readdirSync(objects, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
}

/** The one entry of `now` that is not in `before`. */
function onlyNew(now: string[], before: string[]): string {
  const added = now.filter((name) => !before.includes(name));
  expect(added).toHaveLength(1);
  return added[0];
}

/** The path of the `object.json` of the host `id`. */
function objectFile(id: string): string {
  return `objects/${id}/object.json`;
}

/** The IDs of the subblocks of the host `id`: the files beside its `object.json`, sorted. */
function subblocksOf(id: string): string[] {
  return readdirSync(path.join(projectFolder, "objects", id))
    .filter((name) => name.endsWith(".json") && name !== "object.json")
    .map((name) => name.slice(0, -".json".length))
    .sort();
}

/** The record of the window `id` in the wall `host`. */
function windowRecord(host: string, id: string): WindowRecord {
  return readRecord<WindowRecord>(path.join("objects", host, `${id}.json`));
}

/** The IDs of the records in the folder `folder` of the project (`comments`), sorted. */
function recordsIn(folder: string): string[] {
  return readdirSync(path.join(projectFolder, folder))
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .sort();
}

/** The Comment Thread `id`. */
function comment(id: string): CommentRecord {
  return readRecord<CommentRecord>(path.join("comments", `${id}.json`));
}

/** The panel „Git“ at the left (#376). */
function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/**
 * Clicks the icon `name` („Push“, „Pull“) in the head of the history once it may be used, and
 * waits until the exchange with the Remote has ended without a refusal.
 */
async function exchange(name: "Push" | "Pull"): Promise<void> {
  const button = gitPanel().$(`button[aria-label="${name}"]`);
  await browser().waitUntil(async () => (await button.getAttribute("aria-disabled")) === null, {
    timeoutMsg: `„${name}“ stays greyed out: ${await button.getAttribute("title")}`,
  });
  await button.click();
  await gitPanel().$(`p[role="status"]=${name} läuft…`).waitForExist({ reverse: true });
  const refusal = gitPanel().$('p[role="alert"]');
  expect(await refusal.isExisting(), (await refusal.isExisting()) ? await refusal.getText() : "").toBe(false);
}

/**
 * A Model Commit from the panel „Git“ (#374): `title` in its field, then „Commit“; the panel
 * confirms it, and nothing is left to commit.
 */
async function modelCommit(title: string): Promise<void> {
  await gitPanel().$('input[aria-label="Titel"]').setValue(title);
  await gitPanel().$("button.git-commit-button").click();
  await gitPanel().$(`p[role="status"]=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  expect(git("status", "--porcelain")).toBe("");
  expect(git("log", "-1", "--format=%s").trim()).toBe(title);
}

/** The list of the branch button „⎇ <Branch> ▾“ (#376), there while it is folded out. */
function branchList(): ChainablePromiseElement {
  return gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
}

/** The entry of the branch `name` in the {@link branchList}, beside its Branch Code. */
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

/** A click on the branch `name` in the list switches to it. */
async function switchTo(name: string): Promise<void> {
  await openBranchList();
  await branchOption(name).click();
  await expectCurrentBranch(name);
  expect(git("branch", "--show-current").trim()).toBe(name);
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

/** The list of the merge in the tab „Merge“ of the left panel (#377). */
function mergeList(): ChainablePromiseElement {
  return browser().$("aside.shell-left .merge-panel");
}

/**
 * Answers the merge that starts: „Alle behalten“ in step 1, „Alle ohne Widerspruch
 * übernehmen“ in step 2, then „Merge abschließen“ in the result; waits until the merge is over.
 */
async function answerAllAndFinish(): Promise<void> {
  await mergeList().waitForDisplayed({ timeout: WAIT_TIMEOUT_MS });
  const steps = mergeList().$('nav[aria-label="Schritte"]');
  await steps.$("button*=Schritt 1").click();
  // Each button is greyed out once its step is done, also while the core answers.
  const keepAll = mergeList().$("button=Alle behalten");
  await keepAll.waitForDisplayed();
  if (await keepAll.isEnabled()) {
    await keepAll.click();
  }
  await expectMerge(async () => !(await keepAll.isExisting()) || !(await keepAll.isEnabled()), "step 1 stays open");
  await steps.$("button*=Schritt 2").click();
  const takeAll = mergeList().$("button=Alle ohne Widerspruch übernehmen");
  await expectMerge(() => takeAll.isEnabled(), "step 2 cannot be answered");
  await takeAll.click();
  const result = steps.$("button=Ergebnis");
  await expectMerge(() => result.isEnabled(), "the result stays greyed out");
  await result.click();
  expect(await mergeList().$$(".merge-report-error").length).toBe(0);
  const finish = mergeList().$("button=Merge abschließen");
  await expectMerge(() => finish.isEnabled(), "„Merge abschließen“ stays greyed out");
  await finish.click();
  // The list goes once the merge is over; a refusal stays in it. The list may go between two
  // questions to it, so the text is read in the window in one go.
  const refusal = () =>
    browser().execute(
      () => document.querySelector('aside.shell-left .merge-panel p[role="alert"]')?.textContent ?? null,
    );
  await browser().waitUntil(
    async () => !(await mergeList().isExisting()) || (await refusal()) !== null,
    { timeout: 2 * WAIT_TIMEOUT_MS, timeoutMsg: "the merge does not end" },
  );
  expect(await refusal()).toBeNull();
}

/** Waits until `condition` holds, or fails with `message` and what the list of the merge shows. */
async function expectMerge(condition: () => Promise<boolean>, message: string): Promise<void> {
  const held = await browser()
    .waitUntil(condition, { timeout: WAIT_TIMEOUT_MS })
    .then(
      () => true,
      () => false,
    );
  if (!held) {
    throw new Error(`${message}: ${await mergeList().getText()}`);
  }
}

/**
 * Checks that the axis of the wall `id` in its file runs from `wall.start` to `wall.end`, within
 * a pixel of a plan B zoomed out ({@link viewShowing}: its grid may be too fine to snap to).
 */
function expectAxis(id: string, wall: Wall): void {
  const axis = axisOf(id);
  const ends = [wall.start, wall.end];
  for (const [index, [x, y]] of axis.entries()) {
    const distance = Math.hypot(x - ends[index].x, y - ends[index].y);
    expect(distance, `${id} point ${index} at (${x}, ${y})`).toBeLessThanOrEqual(0.02);
  }
  expect(axis).toHaveLength(2);
}
