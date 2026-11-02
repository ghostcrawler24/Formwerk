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
 * The second test is the part of the test runs (#299): in a second app the user's folder holds
 * prepared conversations with `testRun`, as a run against a real provider leaves them (#296);
 * no provider is asked. It opens the test project (`ai/tests/project/`) → *Verlauf* has the
 * filter, with *Testläufe* the runs are there, the newest first, with their orders and ✓/✗ →
 * one order is read, its earlier results are named, *Zurück zum Chat*.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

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
let firstPassed = false;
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

  firstPassed = true;
});

test("the test runs of the AI: the test project shows them in the Verlauf with ✓/✗, a conversation can be read", async () => {
  expect(firstPassed).toBe(true);
  const testUserData = path.join(temporary, "user-data-runs");
  const testProject = path.join(testUserData, "ai", "tests", "project");
  await step("a second app opens the test project, whose archive holds prepared test runs", async () => {
    await app?.close();
    app = undefined;
    cpSync(fileURLToPath(new URL("../../fixtures/ai-tasks/project", import.meta.url)), testProject, { recursive: true });
    const archive = path.join(testUserData, "ai", "chats", TEST_PROJECT_ID);
    mkdirSync(archive, { recursive: true });
    for (const chat of PREPARED_CHATS) {
      writeFileSync(path.join(archive, `${chat.id}.json`), JSON.stringify(chat, null, 2));
    }
    app = await startDesktopApp({
      pickedFolder: testProject,
      userDataFolder: testUserData,
      webviewDataFolder: path.join(temporary, "webview-runs"),
    });
    await browser().$("button=Projekt öffnen").click();
    await browser().$("h1=Testaufträge der KI").waitForDisplayed();
    const chatSwitch = panelSwitch(browser(), "KI");
    await chatSwitch.waitForDisplayed();
    if ((await chatSwitch.getAttribute("aria-pressed")) !== "true") {
      await chatSwitch.click();
    }
    await messageField().waitForDisplayed();
  });

  await step("*Verlauf* has the filter; it starts with the conversations of the user", async () => {
    await historyButton().click();
    const filter = browser().$('[role="group"][aria-label="Filter"]');
    await filter.waitForDisplayed();
    const chats = filter.$('button[aria-label="Gespräche"]');
    expect(await chats.getAttribute("aria-pressed")).toBe("true");
    await expect.poll(async () => (await historyRows()).length, { timeout: WAIT_TIMEOUT_MS }).toBe(1);
    expect(await (await historyRows())[0]!.getText()).toContain(USER_ORDER);
  });

  await step("*Testläufe* lists the two runs, the newest first, each with its orders and ✓/✗", async () => {
    const filter = browser().$('[role="group"][aria-label="Filter"]');
    await filter.$('button[aria-label="Testläufe"]').click();
    const runs = browser().$$('ul[aria-label="Testläufe"] > li[aria-label^="Testlauf vom"]');
    await expect.poll(async () => (await runs).length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    const newest = await (await runs)[0]!.getText();
    expect(newest).toContain("Meilenstein M3.8");
    expect(newest).toContain("claude-sonnet-5-5");
    expect(newest).toContain("2 von 3 erreicht");
    // The orders of the run as they were played, with their category.
    expect(newest.indexOf("wand-parallel-nord")).toBeLessThan(newest.indexOf("frage-ganz-rechts"));
    expect(newest).toContain("✓ wand-parallel-nord");
    expect(newest).toContain("✓ frage-ganz-rechts");
    expect(newest).toContain("✗ gartenmauer-sockel");
    expect(newest).toContain("zeichnen");
    const earlier = await (await runs)[1]!.getText();
    expect(earlier).toContain("0 von 1 erreicht");
    expect(earlier).toContain("✗ wand-parallel-nord");
  });

  await step("one order of the newest run is read: its lines with ✓/✗, no field to write in, the earlier results named", async () => {
    // Both runs played the order; the first button is the one of the newest run.
    const readButtons = browser().$$('button[aria-label^="Testgespräch wand-parallel-nord vom"]');
    await expect.poll(async () => (await readButtons).length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    await (await readButtons)[0]!.click();
    const lines = browser().$('ol[aria-label="Verlauf"]');
    await expect.poll(() => lines.getText(), { timeout: WAIT_TIMEOUT_MS }).toContain(PREPARED_ORDER);
    expect(await lines.getText()).toContain("✓ Achse von einer Wand bei (8, 8)–(0, 8)");
    expect(await browser().$('[role="note"]').getText()).toBe("Auftrag wand-parallel-nord · zeichnen · ✓");
    expect(await messageField().isExisting()).toBe(false);
    const others = browser().$('ul[aria-label="Frühere Ergebnisse dieses Auftrags"]');
    await others.waitForDisplayed();
    expect(await others.getText()).toContain("✗");
    await browser().$(".ai-chat").$("button=Zurück zum Chat").click();
    await messageField().waitForDisplayed();
  });

  await step("the user's folder keeps what it had: the run only reads the archive", async () => {
    const folder = path.join(testUserData, "ai", "chats", TEST_PROJECT_ID);
    // The panel saves the conversation of the user it opened as the current one, with its
    // `.md`; the conversations of the test runs stay as they were.
    const expected = PREPARED_CHATS.flatMap((chat) =>
      chat.id === "20261101-100000-aaaaaa" ? [`${chat.id}.json`, `${chat.id}.md`] : [`${chat.id}.json`],
    );
    expect(readdirSync(folder).sort()).toEqual(expected.sort());
  });

  passed = true;
});

/** The ID of the project in `fixtures/ai-tasks/project/project.json`; the archive lies below it. */
const TEST_PROJECT_ID = "project-ai-tasks";

/** The order of the prepared conversation of a user, and the one the first test order plays. */
const USER_ORDER = "Wie dick ist die Südwand?";
const PREPARED_ORDER = "Lege eine Wand an, die parallel zur Aussenwand Nord verläuft";

/** A prepared conversation of a test run, as the app finds it in the archive. */
function testChat(options: {
  id: string;
  started: string;
  run: string;
  task: { id: string; category: string };
  success: boolean;
  text: string;
  check: { check: string; found: string };
}) {
  const ids = ["wand-parallel-nord", "frage-ganz-rechts", "gartenmauer-sockel"];
  return {
    id: options.id,
    started: options.started,
    provider: "claude",
    model: "claude-sonnet-5-5",
    lines: [
      { kind: "user", text: options.text, mode: "fullAccess" },
      { kind: "ai", text: "Ich habe es erledigt." },
      { kind: "system", ok: options.success, text: `${options.check.check}: ${options.check.found}` },
    ],
    testRun: {
      run: options.run,
      selection: options.run === "lauf-1793626682" ? { milestone: "M3.8", ids } : { milestone: null, ids: ids.slice(0, 1) },
      task: { ...options.task, milestone: "M3.8" },
      variant: "lesen",
      success: options.success,
      checks: [{ check: options.check.check, met: options.success, found: options.check.found }],
      toolCalls: ["read_component", "propose_change"],
      usage: { input: 33701, output: 463, cost: 0.072032 },
    },
  };
}

/**
 * The archive of the test project: a run of the milestone with three orders (two met, one
 * missed), an earlier run of the first order (missed) and a conversation of a user.
 */
const PREPARED_CHATS = [
  {
    id: "20261101-100000-aaaaaa",
    started: "2026-11-01T10:00:00Z",
    lines: [
      { kind: "user", text: USER_ORDER, mode: "ask" },
      { kind: "ai", text: "24 cm." },
    ],
  },
  testChat({
    id: "20261101-180000-bbbbbb",
    started: "2026-11-01T18:00:00Z",
    run: "lauf-1793540000",
    task: { id: "wand-parallel-nord", category: "zeichnen" },
    success: false,
    text: `${PREPARED_ORDER}.`,
    check: { check: "Achse von einer Wand bei (8, 8)–(0, 8) (± 0.01 m)", found: "keine" },
  }),
  testChat({
    id: "20261102-133807-fc4a52",
    started: "2026-11-02T13:38:07Z",
    run: "lauf-1793626682",
    task: { id: "wand-parallel-nord", category: "zeichnen" },
    success: true,
    text: `${PREPARED_ORDER}; ihre Achse liegt 2 m nördlich.`,
    check: { check: "Achse von einer Wand bei (8, 8)–(0, 8) (± 0.01 m)", found: "wall-007" },
  }),
  testChat({
    id: "20261102-133823-1e768b",
    started: "2026-11-02T13:38:23Z",
    run: "lauf-1793626682",
    task: { id: "frage-ganz-rechts", category: "raum" },
    success: true,
    text: "Welche Wand liegt im Grundriss ganz rechts?",
    check: { check: "Antwort enthält wall-006", found: "Ganz rechts liegt #wall-006" },
  }),
  testChat({
    id: "20261102-133838-3e493f",
    started: "2026-11-02T13:38:38Z",
    run: "lauf-1793626682",
    task: { id: "gartenmauer-sockel", category: "raum" },
    success: false,
    text: "Stell die Gartenmauer auf einen 30 cm hohen Sockel.",
    check: { check: "wall-006 über dem Projektnullpunkt von 0.3 bis 1.5", found: "von 0 bis 1.2" },
  }),
];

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
