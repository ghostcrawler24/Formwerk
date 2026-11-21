/**
 * End-to-end test of the „Fertig, wenn“ demo of M9 in the running desktop app (ADR 0001,
 * Seam D, #416): two computers, each a project folder with a user-local data folder of its
 * own, work on one repository on GitHub. GitHub is the fake of a debug build
 * (`FORMWERK_E2E_GITHUB`, app/src-tauri/src/test_overrides.rs): signed in, with one repository
 * whose address is a local bare repository, and its issue „#wall-001 zu dünn“.
 *
 * Computer A: new project → a wall, a Model Commit → „Mit GitHub verbinden“ with the
 * repository from the list pushes `main` → „Push“. Computer B: „Von GitHub öffnen…“ in the
 * menu „Projekt“ clones the repository from the list → in the tab „Issues“ a click on
 * `#wall-001` in „#wall-001 zu dünn“ selects the wall → it gets 3.00 m in the infobox → a
 * Model Commit → „Push“. Computer A again: „Pull“ brings the wall of B → in the tab „Issues“
 * a click on `#wall-001` selects the wall, the infobox shows the height of B. Outside the app,
 * `git log` in the bare repository has the commits of both computers.
 *
 * Only one app runs at a time (tauri-driver listens on one port), so the computers take
 * turns: A, then B, then A again with its folders. The menu „Projekt“ exists only with a
 * project open, and every folder dialog of one start answers the same folder; so B starts
 * once before to create a project of its own („B-Anderes-Projekt“), and opens it from
 * „Zuletzt verwendet“ to clone from there.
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
import { chooseFromMenu, chooseLeftTab, methodButton, snapButton, titleBar } from "./shellButtons";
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
  gitIn,
  typeOver,
  wallRecord,
} from "./support";

/** The folder of the project of A; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M9";
/** The project B has open before it clones (see the head of this file). */
const OTHER_PROJECT_NAME = "B-Anderes-Projekt";
/** The new, empty folder B clones into. */
const CLONE_NAME = "E2E-Projekt-M9-B";

/** The bare repository of the fake GitHub, and its name there (login of the fake account). */
const REPOSITORY_FOLDER = "haus-m9.git";
const REPOSITORY_NAME = "formwerk-e2e/haus-m9";

/** The authors of the Model Commits of the two computers, set in their repositories. */
const AUTHOR_A = { name: "Rechner A", email: "a@formwerk.invalid" };
const AUTHOR_B = { name: "Rechner B", email: "b@formwerk.invalid" };

/** The Model Commits of A and of B. */
const COMMIT_A = "Wand";
const COMMIT_B = "Wand 3,00 m hoch";

/** The issue of the fake GitHub and the wall it names. */
const ISSUE_TITLE = "#wall-001 zu dünn";
const WALL_ID = "wall-001";

/** The height of the wall as drawn and as B sets it. */
const DRAWN_HEIGHT = 2.8;
const NEW_HEIGHT = "3.00";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle, y downwards. With „Rasterfang“ every
 * click lands on the grid of 0.1 m. The wall, 6 m from (-2, -2) to (4, -2).
 */
const PX_PER_METRE = 50;
function px(x: number, y: number): { x: number; y: number } {
  return { x: Math.round(x * PX_PER_METRE), y: Math.round(-y * PX_PER_METRE) };
}
const WALL = { start: px(-2, -2), end: px(4, -2) };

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

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(() => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m9-"));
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
  mkdirSync(path.join(temporary, "b", OTHER_PROJECT_NAME));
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

test("the demo of M9: computer A pushes a wall to GitHub, computer B clones it, changes the wall from the link in an issue and pushes, A pulls the change; the link in the issue selects the wall, and the repository has the commits of both", async () => {
  await step("computer A: „Neues Projekt“; signed in at the fake GitHub, the panel „Git“ offers „Mit GitHub verbinden“", async () => {
    await start(computerA, computerA.project);
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    setAuthor(AUTHOR_A);
    await chooseLeftTab(browser(), "Git");
    await gitPanel().$("p=Mit GitHub verbinden").waitForDisplayed();
  });

  await step("computer A: „Wand“ draws a wall of 6 m, a Model Commit records it", async () => {
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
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
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
    await modelCommit(COMMIT_A);
  });

  await step(`computer A: „Mit GitHub verbinden“ with ${REPOSITORY_NAME} from the list „Repository“ and „Verbinden“ pushes main, the panel links the repository; „Push“ goes through`, async () => {
    const list = gitPanel().$("select.git-connect-field");
    await list.$(`option=${REPOSITORY_NAME}`).waitForExist();
    await list.selectByVisibleText(REPOSITORY_NAME);
    await list.parentElement().$("button=Verbinden").click();
    await expect
      .poll(() => gitPanel().$("a.git-remote-link").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(REPOSITORY_NAME);
    expect(git("rev-parse", "--abbrev-ref", "main@{upstream}").trim()).toBe("origin/main");
    expect(repositoryLog()).toEqual([`${AUTHOR_A.name}: ${COMMIT_A}`]);

    await exchange("Push");
    expect(gitIn(repository, "rev-parse", "main").trim()).toBe(git("rev-parse", "main").trim());
  });

  await step(`computer B, before: „Neues Projekt“ ${OTHER_PROJECT_NAME}, a project of its own to have the menu „Projekt“`, async () => {
    await stop();
    await start(computerB, path.join(temporary, "b", OTHER_PROJECT_NAME));
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${OTHER_PROJECT_NAME}`).waitForDisplayed();
    await stop();
  });

  await step(`computer B: „Von GitHub öffnen…“ in the menu „Projekt“ clones ${REPOSITORY_NAME} from the list into a new folder and opens it`, async () => {
    await start(computerB, computerB.project);
    await browser().$(`.recent-project-name=${OTHER_PROJECT_NAME}`).click();
    await titleBar(browser()).$(`h1=${OTHER_PROJECT_NAME}`).waitForDisplayed();
    await chooseFromMenu(browser(), "Projekt", "Von GitHub öffnen…");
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
    expect(git("log", "--format=%s").trimEnd().split("\n")).toEqual([COMMIT_A]);
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);
  });

  await step(`computer B: in the tab „Issues“ a click on #${WALL_ID} in „${ISSUE_TITLE}“ selects the wall; the infobox gives it ${NEW_HEIGHT} m, a Model Commit and „Push“ send it`, async () => {
    await chooseTool("Auswahl");
    await selectFromIssue();
    await setWallHeight(NEW_HEIGHT);
    await chooseLeftTab(browser(), "Git");
    await modelCommit(COMMIT_B);
    await exchange("Push");
    expect(repositoryLog()).toEqual([`${AUTHOR_B.name}: ${COMMIT_B}`, `${AUTHOR_A.name}: ${COMMIT_A}`]);
  });

  await step("computer A again: opened from „Zuletzt verwendet“, „Pull“ brings the wall of B", async () => {
    await stop();
    await start(computerA, computerA.project);
    await browser().$(`.recent-project-name=${PROJECT_NAME}`).click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    projectFolder = computerA.project;
    await floorPlan().waitForDisplayed();
    await chooseLeftTab(browser(), "Git");
    expect(wallHeight()).toBeCloseTo(DRAWN_HEIGHT, 9);

    await exchange("Pull");
    await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(Number(NEW_HEIGHT), 9);
    await expect
      .poll(() => gitPanel().$('section[aria-label="Verlauf"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain(COMMIT_B);
    expect(git("log", "--format=%an: %s").trimEnd().split("\n")).toEqual([
      `${AUTHOR_B.name}: ${COMMIT_B}`,
      `${AUTHOR_A.name}: ${COMMIT_A}`,
    ]);
    expect(git("status", "--porcelain")).toBe("");
  });

  await step(`computer A: in the tab „Issues“ a click on #${WALL_ID} in „${ISSUE_TITLE}“ selects the wall, and the infobox shows the height of B`, async () => {
    await chooseTool("Auswahl");
    await selectFromIssue();
    await expect
      .poll(() => heightField().getValue(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(NEW_HEIGHT);
  });

  await step("outside the app: `git log` in the bare repository has the commits of both computers", async () => {
    expect(repositoryLog()).toEqual([`${AUTHOR_B.name}: ${COMMIT_B}`, `${AUTHOR_A.name}: ${COMMIT_A}`]);
    expect(gitIn(repository, "rev-parse", "main").trim()).toBe(git("rev-parse", "main").trim());
  });

  passed = true;
});

/** Starts the app as `computer`, every folder dialog answering `pickedFolder`. */
async function start(computer: Computer, pickedFolder: string): Promise<void> {
  projectFolder = computer.project;
  app = await startDesktopApp({
    pickedFolder,
    userDataFolder: computer.userData,
    webviewDataFolder: computer.webview,
    githubRepository: repository,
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

/** The commits of `main` in the bare repository, newest first, as „author: title“. */
function repositoryLog(): string[] {
  return gitIn(repository, "log", "--format=%an: %s", "main").trimEnd().split("\n");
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

/**
 * Chooses the tab „Issues“ (there while the Remote lies on GitHub) and clicks the link
 * `#wall-001` in the title of „#wall-001 zu dünn“: the wall is selected.
 */
async function selectFromIssue(): Promise<void> {
  const tab = browser().$("aside.shell-left").$("button.shell-side-tab=Issues");
  await tab.waitForDisplayed();
  await chooseLeftTab(browser(), "Issues");
  const issue = browser().$('ul[aria-label="Issues"]').$("li.issue");
  await expect
    .poll(() => issue.$(".issue-title").getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe(ISSUE_TITLE);
  expect(await issue.$("button.issue-toggle").getText()).toBe("#1");
  // The link of a component of the model (a text selector cannot start with `#`).
  const link = issue.$(".issue-title button.ai-ref-link");
  expect(await link.getText()).toBe(`#${WALL_ID}`);
  await link.click();
  await expectHint(WALL_ID);
}

/** The field „Höhe“ of the selected wall in the infobox. */
function heightField(): ChainablePromiseElement {
  return browser().$('[role="group"][aria-label="Infobox"] input[aria-label="Höhe"]');
}

/** Gives the selected wall the height `text` in the infobox. */
async function setWallHeight(text: string): Promise<void> {
  const field = heightField();
  await field.waitForDisplayed();
  await typeOver(field, text);
  await browser().keys(Key.Enter);
  await expectHistory({ undo: "Einstellungen ändern", redo: null });
  await expect.poll(wallHeight, { timeout: WAIT_TIMEOUT_MS }).toBeCloseTo(Number(text), 9);
}

/** The height of the wall in its file. */
function wallHeight(): number {
  return wallRecord(WALL_ID).parameters.height as number;
}
