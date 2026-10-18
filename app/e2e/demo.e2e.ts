/**
 * End-to-end test of the „Fertig, wenn“ demo of M1 in the running desktop app (ADR 0001,
 * Seam D): start → new project → draw a wall → Model Commit → close the project → open it
 * again through „Zuletzt verwendet“ → the wall is in the floor plan → `git log` in the
 * project folder shows the commit. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * Everything lives in a temporary folder: the project, the user-local data (so the user's
 * own „Zuletzt verwendet“ stays as it is) and the data of the WebView2.
 */

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";

import { startDesktopApp, type DesktopApp } from "./desktopApp";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt";
const COMMIT_MESSAGE = "Erste Wand";
/**
 * The author of the Model Commit. The app takes it from the Git configuration, the
 * repository's own before the user's, so the test sets it in the new project's repository
 * and does not depend on the identity of the machine.
 */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };
/** The first wall of a project. */
const WALL_ID = "wall-001";

/** The floor plan of the ground storey: the viewport, named by the title of its tab. */
const FLOOR_PLAN = '[role="img"][aria-label="Grundriss Erdgeschoss"]';

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-"));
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

test("the demo of M1: a wall drawn and committed is still there after reopening the project, and git log shows the commit", async () => {
  const browser = app!.browser;

  await step("the start screen shows no recently used project of the user", async () => {
    await browser.$("h2=Zuletzt verwendet").waitForDisplayed();
    await browser.$("p=Noch keine Projekte verwendet.").waitForDisplayed();
  });

  await step("„Neues Projekt“ creates the project in the folder the dialog answers with", async () => {
    await browser.$("button=Neues Projekt").click();
    await browser.$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
  });

  await step("the wall tool draws a wall with two clicks into the floor plan", async () => {
    const plan = browser.$(FLOOR_PLAN);
    await plan.waitForDisplayed();
    const wallTool = browser.$("button=Wand");
    await wallTool.click();
    expect(await wallTool.getAttribute("aria-pressed")).toBe("true");
    // The empty plan shows the project origin in its middle at 50 px per metre: a wall
    // from x = -2 m to x = 2 m along y = 0.
    await plan.click({ x: -100, y: 0 });
    await plan.click({ x: 100, y: 0 });
    // Without the tool, a click shows the ID of the wall hit.
    await wallTool.click();
    expect(await wallTool.getAttribute("aria-pressed")).toBe("false");
    await expectWallInFloorPlan();
  });

  await step("„Model Commit“ records the project with a message", async () => {
    await browser.$("button=Model Commit").click();
    const dialog = browser.$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$("input").setValue(COMMIT_MESSAGE);
    await dialog.$("button=Commit").click();
    await browser.$(`div.toast=Model Commit „${COMMIT_MESSAGE}“ erstellt.`).waitForDisplayed();
    await dialog.waitForExist({ reverse: true });
  });

  await step("„Projekt schließen“ leads to the start screen, with the project under „Zuletzt verwendet“", async () => {
    await browser.$("button=Projekt schließen").click();
    const entries = browser.$$(".recent-project");
    await browser.$(".recent-project").waitForDisplayed();
    expect(await entries.length).toBe(1);
    expect(await browser.$(".recent-project-name").getText()).toBe(PROJECT_NAME);
    expect(await browser.$(".recent-project-folder").getText()).toBe(projectFolder);
  });

  await step("the entry under „Zuletzt verwendet“ opens the project, and the wall is in the floor plan", async () => {
    await browser.$(".recent-project").click();
    await browser.$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expectWallInFloorPlan();
  });

  await step("`git log` in the project folder shows the Model Commit with the wall", () => {
    const log = git("log", "--format=%an <%ae>%x09%s");
    expect(log.trimEnd().split("\n")).toEqual([`${AUTHOR.name} <${AUTHOR.email}>\t${COMMIT_MESSAGE}`]);
    const files = git("show", "--name-only", "--format=", "HEAD");
    expect(files.trimEnd().split("\n")).toContain(`objects/${WALL_ID}/object.json`);
    return Promise.resolve();
  });

  passed = true;
});

/**
 * Clicks into the middle of the floor plan until the status bar shows the ID of the wall:
 * the new scene comes from the backend a moment after the change. In the empty plan the
 * middle is the project origin, the middle of the wall; a plan opened anew shows the whole
 * scene in its middle.
 */
async function expectWallInFloorPlan(): Promise<void> {
  const browser = app!.browser;
  const plan = browser.$(FLOOR_PLAN);
  const hint = browser.$(".statusbar-hint");
  await browser.waitUntil(
    async () => {
      await plan.click();
      return (await hint.getText()) === WALL_ID;
    },
    {
      timeoutMsg: `a click into the middle of the floor plan does not show ${WALL_ID} in the status bar`,
    },
  );
}

/** Runs one step of the demo; a failure names the step. */
async function step(name: string, run: () => Promise<void>): Promise<void> {
  try {
    await run();
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    throw new Error(`Step „${name}“ failed: ${reason}`, { cause: error });
  }
  console.log(`✓ ${name}`);
}

/**
 * Runs Git in the project folder and returns what it prints; fails with Git's message
 * if Git fails, e.g. `git log` without any commit.
 */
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
