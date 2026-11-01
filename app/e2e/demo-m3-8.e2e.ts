/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.8 in the running desktop app (ADR 0001,
 * Seam D, #291), with the scripted fake AI provider instead of a model: no key, no network.
 *
 * New project → it has the `AGENTS.md` and the `schema/` for agents (#288) → a first
 * conversation: an order, to which the fake proposes a wall, *Annehmen* → *Neuer Chat* →
 * the settings dialog of the wall gives it a description (#283) → a second conversation: an
 * order, to which the fake answers with the system text it got (`echoSystem` in the script):
 * the overview of the model in it has the description (#284) → *Verlauf* (#282) lists both
 * conversations, the first can be read, the second is deleted after the question.
 *
 * Outside the app it reads the files of the conversations under `<user data>/ai/chats/` (#281):
 * after the deletion exactly the `.json` and the `.md` of the first are there.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { panelSwitch } from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  bindDemo,
  browser,
  expectHistory,
  floorPlan,
  messageField,
  proposal,
  proposeWall,
  readRecord,
  selectAt,
  sendOrder,
  wallIds,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-8";

/** The two orders of the two conversations, as the user types them into the chat. */
const WALL_ORDER = "Eine Wand an der Nordseite";
const OVERVIEW_ORDER = "Was weißt du über meine Wand?";

/** The wall the fake proposes, from (-2 m, 0) to (2 m, 0), and its ID once accepted. */
const WALL_AXIS = { start: [-2, 0], end: [2, 0] } as const;
const WALL = "wall-001";

/** A point on its axis, away from its middle and ends (50 px per metre, as in the other demos). */
const ON_WALL = { x: -50, y: 0 };

/** The description the user gives the wall in its settings dialog. */
const DESCRIPTION = "Tragende Wand zur Straße";

/**
 * The script of the fake provider: for the first order the call and the text that ends it,
 * for the second one answer that says the system text.
 */
const SCRIPT = [
  { toolCalls: [proposeWall("call-1", WALL_AXIS)], tokens: { input: 1800, output: 120 } },
  { text: "Ich schlage eine Wand vor.", tokens: { input: 2000, output: 20 } },
  { echoSystem: true, tokens: { input: 2200, output: 400 } },
];

let temporary = "";
let projectFolder = "";
let userData = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-8-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  userData = path.join(temporary, "user-data");
  mkdirSync(projectFolder);
  const aiScript = path.join(temporary, "ai-script.json");
  writeFileSync(aiScript, JSON.stringify(SCRIPT, null, 2));
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: userData,
    webviewDataFolder: path.join(temporary, "webview"),
    aiScript,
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

test("the demo of M3.8: the new project has AGENTS.md; two conversations, the first read in the Verlauf and the second deleted; the AI gets the description of a wall in the overview", async () => {
  await step("„Neues Projekt“ creates the project with `AGENTS.md` and the `schema/` for agents", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    expect(existsSync(path.join(projectFolder, "AGENTS.md"))).toBe(true);
    expect(readFileSync(path.join(projectFolder, "AGENTS.md"), "utf8")).toContain("describe_type");
    expect(existsSync(path.join(projectFolder, "schema", "project.schema.json"))).toBe(true);
    expect(existsSync(path.join(projectFolder, "schema", "object.wall.schema.json"))).toBe(true);
  });

  await step("the first conversation: an order, the AI proposes a wall, *Annehmen*", async () => {
    const chatSwitch = panelSwitch(browser(), "KI");
    await chatSwitch.waitForDisplayed();
    if ((await chatSwitch.getAttribute("aria-pressed")) !== "true") {
      await chatSwitch.click();
    }
    await messageField().waitForDisplayed();
    await sendOrder(WALL_ORDER);
    await proposal(1).waitForDisplayed();
    await proposal(1).$("button=Annehmen").click();
    await expect.poll(wallIds, { timeout: WAIT_TIMEOUT_MS }).toEqual([WALL]);
    await expectHistory({ undo: `KI: ${WALL_ORDER}`, redo: null });
    // The conversation is in the user's folder as soon as it has lines (#281).
    await expect.poll(() => chatFiles().length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
  });

  await step("*Neuer Chat* empties the chat; the first conversation stays in the archive", async () => {
    await browser().$(".ai-chat").$("button=Neuer Chat").click();
    await expect
      .poll(() => browser().$('ol[aria-label="Verlauf"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .not.toContain(WALL_ORDER);
    expect(chatFiles().length).toBe(2);
  });

  await step("the settings dialog of the wall gives it a description: one Undo Step „Einstellungen ändern“", async () => {
    const plan = await floorPlan();
    await selectAt(plan, ON_WALL, WALL);
    await plan.click({ button: "right", ...ON_WALL });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    await menu.$("button=Eigenschaften").click();
    await menu.waitForExist({ reverse: true });
    const dialog = await browser().$("dialog[open]").getElement();
    await dialog.waitForDisplayed();
    const description = dialog.$('input[aria-label="Beschreibung"]');
    await description.waitForDisplayed();
    await description.setValue(DESCRIPTION);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(readRecord<{ description?: string }>(`objects/${WALL}/object.json`).description).toBe(DESCRIPTION);
  });

  await step("the second conversation: the provider gets the description in the overview of its system text", async () => {
    await sendOrder(OVERVIEW_ORDER);
    // The fake answers with the system text: the wall and its description are in it.
    const lines = await browser().$('ol[aria-label="Verlauf"]').getText();
    expect(lines).toContain(WALL);
    expect(lines).toContain(DESCRIPTION);
    await expect.poll(() => chatFiles().length, { timeout: WAIT_TIMEOUT_MS }).toBe(4);
  });

  let firstId = "";
  await step("*Verlauf* lists both conversations; the first can be read, *Zurück zum Chat* leads back", async () => {
    await historyButton().click();
    const rows = historyRows();
    await expect.poll(async () => (await rows).length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    // The newest first: the second conversation, then the first.
    expect(await (await rows)[0]!.getText()).toContain(OVERVIEW_ORDER);
    expect(await (await rows)[1]!.getText()).toContain(WALL_ORDER);

    await (await rows)[1]!.$('button[aria-label^="Gespräch vom"][aria-label$="lesen"]').click();
    await expect
      .poll(() => browser().$('ol[aria-label="Verlauf"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain(WALL_ORDER);
    // Reading shows no field to write in.
    expect(await messageField().isExisting()).toBe(false);
    await browser().$(".ai-chat").$("button=Zurück zum Chat").click();
    await messageField().waitForDisplayed();

    // The id of the first conversation: the older of the two files.
    firstId = chatIds().find((id) => readChat(id).includes(WALL_ORDER)) ?? "";
    expect(firstId).not.toBe("");
  });

  await step("the second conversation is deleted after the question: the user's folder holds just the files of the first", async () => {
    await historyButton().click();
    const rows = historyRows();
    await expect.poll(async () => (await rows).length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    await (await rows)[0]!.$('button[aria-label$="löschen"]').click();
    // Asks first, with *Abbrechen* as the way out; nothing is deleted yet.
    const question = browser().$('[role="group"][aria-label="Löschen bestätigen"]');
    await question.waitForDisplayed();
    expect(chatFiles().length).toBe(4);
    await question.$("button=Löschen").click();
    await expect.poll(async () => (await historyRows()).length, { timeout: WAIT_TIMEOUT_MS }).toBe(1);

    await expect.poll(() => chatFiles().sort(), { timeout: WAIT_TIMEOUT_MS }).toEqual([
      `${firstId}.json`,
      `${firstId}.md`,
    ]);
    expect(readChat(firstId)).toContain(WALL_ORDER);
  });

  passed = true;
});

/** The button „Verlauf“ of the chat (the list of the lines has the same name, but is no button). */
function historyButton() {
  return browser().$('.ai-chat button[aria-label="Verlauf"]');
}

/** The rows of the list „Frühere Gespräche“. */
function historyRows() {
  return browser().$$('ul[aria-label="Frühere Gespräche"] > li');
}

/**
 * The folder of the conversations of the project in the user's folder: `ai/chats/<project>/`;
 * the project has one folder there, whatever its ID is.
 */
function chatFolder(): string | undefined {
  const chats = path.join(userData, "ai", "chats");
  if (!existsSync(chats)) {
    return undefined;
  }
  const [project] = readdirSync(chats);
  return project === undefined ? undefined : path.join(chats, project);
}

/** The files of the conversations of the project, by name. */
function chatFiles(): string[] {
  const folder = chatFolder();
  return folder === undefined ? [] : readdirSync(folder);
}

/** The IDs of the conversations of the project. */
function chatIds(): string[] {
  return chatFiles()
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length));
}

/** The `.json` of the conversation `id`. */
function readChat(id: string): string {
  return readFileSync(path.join(chatFolder()!, `${id}.json`), "utf8");
}
