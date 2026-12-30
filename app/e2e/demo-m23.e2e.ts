/**
 * End-to-end test of the „Fertig, wenn“ demo of M23 in the running desktop app (ADR 0001,
 * Seam D, #524), one small house furnished by talking to the AI, with the scripted fake AI
 * provider instead of a model: no key, no network.
 *
 * New project → the four outer walls with „Rechteck“ →
 *
 * 1. a first conversation: „Merke dir: Innenwände immer 12,5 cm.“, the AI asks, *Merken*
 *    (#517); *Neuer Chat*: the chat is empty, *Vorgaben* (#518) has the directive.
 * 2. a second conversation: „Zeichne eine Innenwand von (0,0) nach (4,0).“, *Annehmen*: the
 *    wall is 12.5 cm thick.
 * 3. the question after it, „Mach sie höher.“ (#565): the same wall becomes higher.
 * 4. a garden wall far off the window: a click on its entry moves the floor plan there (#522).
 *    Then the AI names the partition wall, a field without a command, by an AI Patch (#513): a
 *    click on that entry selects the wall and moves the floor plan back to it.
 * 5. in the tab 3D the AI changes the colour of the Surface of all walls by an AI Patch: the
 *    entry has the old and the new value, *Details* the JSON Pointer (#514), *Annehmen*, then
 *    *Rückgängig*: the colour is the old one, the Provenance Log keeps the entry (#227).
 *
 * What the fake does and what the app does: the script says beforehand what the AI answers, so
 * that the AI follows the directive (0.125 m) and knows which wall „sie“ is, is only played.
 * That it could know both is real: the answers to 2 and 3 begin with the system text of their
 * request (`echoSystem`), which has the directive, and in 3 the order before.
 *
 * Outside the window it reads the project folder, the AI Memory under `<user data>/ai/memory/`
 * and the scene the backend gives the tab 3D. A picture per step is left in
 * `target/demo-m23/`. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import type { ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { commandButton, methodButton, panelSwitch, snapButton } from "./shellButtons";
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
  expectWallCount,
  floorPlan,
  folderContents,
  messageField,
  projectState,
  proposal,
  proposalList,
  proposeWall,
  provenanceEntries,
  provenanceFiles,
  readFrame,
  readRecord,
  sendOrder,
  wallIds,
  wallRecord,
} from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "Gartenhaus";

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m23/", import.meta.url));

/** A point in the plan, x and y in metres. */
type Point = readonly [number, number];

/** The empty floor plan shows the project origin in its middle, at 50 px per metre. */
const PIXELS_PER_METRE = 50;

/** The outer walls, wall-001 to wall-004, 4 × 6 m, by two opposite corners. */
const HOUSE_CORNERS: readonly [Point, Point] = [[0, -3], [4, 3]];

/** The orders, as the user types them into the chat. */
const DIRECTIVE_ORDER = "Merke dir: Innenwände immer 12,5 cm.";
const WALL_ORDER = "Zeichne eine Innenwand von (0,0) nach (4,0).";
const HIGHER_ORDER = "Mach sie höher.";
const GARDEN_ORDER = "Setz im Süden eine Gartenmauer.";
const NAME_ORDER = "Nenne die Innenwand „Trennwand Bad“.";
const COLOUR_ORDER = "Streich die Wände in warmem Lehmton.";

const DIRECTIVE = "Innenwände immer 12,5 cm";

/** The partition wall: the fifth wall of the project. */
const PARTITION = {
  id: "wall-005",
  axis: { start: [0, 0], end: [4, 0] },
  thickness: 0.125,
  height: 2.8,
  higher: 3.2,
  name: "Trennwand Bad",
} as const;

/** The garden wall, so far south that the window shows either it or the house. */
const GARDEN = {
  id: "wall-006",
  axis: { start: [-3, -16], end: [7, -16] },
  height: 1.2,
} as const;

/**
 * The Surface of every new wall, that of the Building Material „Allgemein“: the sixth entry of
 * `cad/surfaces.json` in a new project. The patch itself tests that it is this one.
 */
const SURFACE = { index: 5, name: "Weiß", colour: "#ffffff", newColour: "#c98a5e" } as const;
const SURFACES_FILE = "cad/surfaces.json";
const COLOUR_POINTER = `/entries/${SURFACE.index}/color`;
const COLOUR_PATCH = [
  { op: "test", path: `/entries/${SURFACE.index}/name`, value: SURFACE.name },
  { op: "replace", path: COLOUR_POINTER, value: SURFACE.newColour },
];

/**
 * The script of the fake provider: per order one answer with the tool call and one with the
 * text that ends it. With `echoSystem` the text of the first is the system text it got.
 */
const SCRIPT = [
  {
    toolCalls: [{ id: "call-1", name: "remember", arguments: { text: DIRECTIVE } }],
    tokens: { input: 1800, output: 40 },
  },
  { text: "Soll ich mir das für dieses Projekt merken?", tokens: { input: 1900, output: 20 } },
  {
    echoSystem: true,
    toolCalls: [proposeWall("call-2", PARTITION.axis, PARTITION)],
    tokens: { input: 1900, output: 120 },
  },
  { text: "Ich schlage die Innenwand vor, 12,5 cm dick nach deiner Vorgabe.", tokens: { input: 2100, output: 30 } },
  {
    echoSystem: true,
    toolCalls: [
      {
        id: "call-3",
        name: "propose_change",
        arguments: {
          change: {
            type: "changeObjectParameters",
            entityIds: [PARTITION.id],
            settings: [{ key: "height", value: PARTITION.higher }],
          },
        },
      },
    ],
    tokens: { input: 2200, output: 90 },
  },
  { text: "Die Innenwand wird 3,20 m statt 2,80 m hoch.", tokens: { input: 2300, output: 20 } },
  {
    toolCalls: [proposeWall("call-4", GARDEN.axis, GARDEN)],
    tokens: { input: 2300, output: 120 },
  },
  { text: "Ich schlage 13 m südlich des Hauses eine Gartenmauer vor, 1,20 m hoch.", tokens: { input: 2400, output: 30 } },
  {
    toolCalls: [
      {
        id: "call-5",
        name: "propose_patch",
        arguments: {
          path: `objects/${PARTITION.id}/object.json`,
          patch: [{ op: "replace", path: "/name", value: PARTITION.name }],
        },
      },
    ],
    tokens: { input: 2400, output: 80 },
  },
  { text: "Die Innenwand heißt dann „Trennwand Bad“.", tokens: { input: 2500, output: 20 } },
  {
    toolCalls: [
      { id: "call-6", name: "propose_patch", arguments: { path: SURFACES_FILE, patch: COLOUR_PATCH } },
    ],
    tokens: { input: 2500, output: 90 },
  },
  { text: "Alle Wände zeigen die Oberfläche „Weiß“; ich schlage für sie einen Lehmton vor.", tokens: { input: 2600, output: 30 } },
];

let temporary = "";
let projectFolder = "";
let userData = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m23-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  userData = path.join(temporary, "user-data");
  mkdirSync(projectFolder);
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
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

test("the demo of M23: a directive holds in a new conversation, a question after it means the wall before, a click on an entry of the AI brings its component into view, and an AI Patch shows its values, is accepted and taken back", async () => {
  await step("„Neues Projekt“; the outer walls with „Rechteck“; the chat „KI“ is there in the Approval Mode", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    const plan = await floorPlan();
    await plan.waitForDisplayed();
    // The left panel makes room for the plan.
    await panelSwitch(browser(), "Linkes Panel").click();
    await browser().$("aside.shell-left").waitForDisplayed({ reverse: true });
    const gridSnap = snapButton(browser(), "Rasterfang");
    await gridSnap.click();
    expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");

    await chooseTool("Wand");
    await methodButton(browser(), "Rechteck").click();
    const [corner, opposite] = HOUSE_CORNERS;
    await clickPoints(plan, px(corner), px(opposite));
    await expectWallCount(4);
    await expectHistory({ undo: "Wände anlegen", redo: null });
    await chooseTool("Auswahl");

    const chatSwitch = panelSwitch(browser(), "KI");
    if ((await chatSwitch.getAttribute("aria-pressed")) !== "true") {
      await chatSwitch.click();
    }
    await messageField().waitForDisplayed();
    expect(await browser().$('select[aria-label="Modus"]').getValue()).toBe("approval");
  });

  await step(`1. „${DIRECTIVE_ORDER}“: the AI asks, *Merken* keeps the directive, for the user and not in the project`, async () => {
    await sendOrder(DIRECTIVE_ORDER);
    const question = browser().$('[role="group"][aria-label="Vorgabe merken?"]');
    await question.waitForDisplayed();
    expect(await question.getText()).toContain(`„${DIRECTIVE}“`);
    // Only a question: nothing is kept yet.
    expect(memory()).toEqual([]);
    await savePicture("1a-vorgabe-merken");

    await question.$("button=Merken").click();
    await browser().$('[role="group"][aria-label="✓ Vorgabe gemerkt"]').waitForDisplayed();
    expect(memory()).toEqual([{ text: DIRECTIVE, scope: "project" }]);
    expect(Object.values(folderContents()).filter((text) => text.includes(DIRECTIVE))).toEqual([]);
    expect(provenanceFiles()).toEqual([]);
  });

  await step("*Neuer Chat*: the chat is empty, *Vorgaben* has the directive under „Dieses Projekt“", async () => {
    await chat().$("button=Neuer Chat").click();
    await expect
      .poll(() => browser().$$('ol[aria-label="Verlauf"] > li').length, { timeout: WAIT_TIMEOUT_MS })
      .toBe(0);
    await chat().$('button[aria-label="Vorgaben"]').click();
    const directives = browser().$('ul[aria-label="Vorgaben: Dieses Projekt"]');
    await directives.waitForDisplayed();
    expect(await directives.getText()).toContain(DIRECTIVE);
    await savePicture("1b-vorgaben");
    await chat().$("button=Zurück zum Chat").click();
    await messageField().waitForDisplayed();
  });

  await step(`2. „${WALL_ORDER}“ in the new conversation: the provider gets the directive, not the first conversation; *Annehmen*: the wall is 12.5 cm thick`, async () => {
    await sendOrder(WALL_ORDER);
    await proposal(1).waitForDisplayed();
    expect(await proposal(1).getText()).toContain("Wand anlegen");
    const received = await receivedSystemText();
    expect(received).toContain(`- [dieses Projekt] ${DIRECTIVE}`);
    expect(received).not.toContain(HISTORY_HEADING);
    expect(received).not.toContain(DIRECTIVE_ORDER);
    expect(wallIds()).toHaveLength(4);
    await savePicture("2a-innenwand-vorgeschlagen");

    await accept();
    await expect.poll(wallIds, { timeout: WAIT_TIMEOUT_MS }).toContain(PARTITION.id);
    expect(axisOf(PARTITION.id)).toEqual([[...PARTITION.axis.start], [...PARTITION.axis.end]]);
    expect(wallRecord(PARTITION.id).parameters).toMatchObject({
      thickness: PARTITION.thickness,
      height: PARTITION.height,
    });
    await expectHistory({ undo: undoStep(WALL_ORDER), redo: null });
    await savePicture("2b-innenwand");
  });

  await step(`3. „${HIGHER_ORDER}“ in the same conversation: the provider gets the order before, the partition wall becomes higher`, async () => {
    await sendOrder(HIGHER_ORDER);
    await proposal(1).waitForDisplayed();
    expect(await proposal(1).getText()).toContain(PARTITION.id);
    const received = await receivedSystemText();
    expect(received).toContain(HISTORY_HEADING);
    expect(received).toContain(`"order":"${WALL_ORDER}"`);
    expect(received).toContain(`- [dieses Projekt] ${DIRECTIVE}`);

    await accept();
    await expect
      .poll(() => wallRecord(PARTITION.id).parameters, { timeout: WAIT_TIMEOUT_MS })
      .toMatchObject({ thickness: PARTITION.thickness, height: PARTITION.higher });
    await expectHistory({ undo: undoStep(HIGHER_ORDER), redo: null });
    await savePicture("3-hoeher");
  });

  await step("4. a garden wall far off the window: a click on its entry moves the floor plan to it, *Annehmen*", async () => {
    const plan = await floorPlan();
    await sendOrder(GARDEN_ORDER);
    await proposal(1).waitForDisplayed();
    expect(await shows(plan, PARTITION.axis)).toBe(true);
    expect(await shows(plan, GARDEN.axis)).toBe(false);

    await entryButton(1).click();
    await expect.poll(() => shows(plan, GARDEN.axis), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await savePicture("4a-gartenmauer-im-bild");
    await accept();
    await expect.poll(wallIds, { timeout: WAIT_TIMEOUT_MS }).toContain(GARDEN.id);
    expect(axisOf(GARDEN.id)).toEqual([[...GARDEN.axis.start], [...GARDEN.axis.end]]);
    await expectHistory({ undo: undoStep(GARDEN_ORDER), redo: null });
  });

  await step(`„${NAME_ORDER}“ by an AI Patch: a click on its entry selects the partition wall and moves the floor plan back to it, *Annehmen*`, async () => {
    const plan = await floorPlan();
    await sendOrder(NAME_ORDER);
    await proposal(1).waitForDisplayed();
    expect(await proposal(1).getText()).toContain(`Name: „Wand“ → „${PARTITION.name}“`);
    expect(await shows(plan, PARTITION.axis)).toBe(false);

    await entryButton(1).click();
    await expectHint(PARTITION.id);
    await expect.poll(() => shows(plan, PARTITION.axis), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
    await savePicture("4b-innenwand-ausgewaehlt");
    await accept();
    await expect
      .poll(() => readRecord<{ name: string }>(`objects/${PARTITION.id}/object.json`).name, {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe(PARTITION.name);
    await expectHistory({ undo: undoStep(NAME_ORDER), redo: null });
  });

  let surfacesBefore = "";
  await step(`5. „${COLOUR_ORDER}“ in the tab 3D: the entry has the old and the new colour, *Details* the JSON Pointer; nothing changed yet`, async () => {
    const tab = browser().$("button.shell-tab=3D · main");
    await tab.click();
    expect(await tab.getAttribute("aria-selected")).toBe("true");
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    surfacesBefore = surfacesFile();
    await savePicture("5a-weiss");

    await sendOrder(COLOUR_ORDER);
    await proposal(1).waitForDisplayed();
    const text = await proposal(1).getText();
    expect(text).toContain(`Oberfläche „${SURFACE.name}“ ändern`);
    expect(text).toMatch(new RegExp(`Farbe:\\s*${SURFACE.colour}\\s*→\\s*${SURFACE.newColour}`));
    expect(text).toContain(`Datei ${SURFACES_FILE}`);
    expect(text).toContain("Verwendet von 6 Bauteilen");

    await proposal(1).$("button=Details").click();
    const details = browser().$('ul[aria-label="Felder von Eintrag 1"]');
    await details.waitForDisplayed();
    const fields = await details.$$("li").map((field) => field.getText());
    expect(fields).toHaveLength(1);
    expect(fields[0]).toContain(COLOUR_POINTER);
    expect(fields[0]).toMatch(
      new RegExp(`Vorher\\s*"${SURFACE.colour}"\\s*Nachher\\s*"${SURFACE.newColour}"`),
    );
    expect(surfacesFile()).toBe(surfacesBefore);
    await savePicture("5b-patch-mit-details");
  });

  await step("*Annehmen*: every wall has the new colour, one Undo Step, the Provenance Log has the patch", async () => {
    await accept();
    await expect.poll(wallColours, { timeout: WAIT_TIMEOUT_MS }).toEqual([SURFACE.newColour]);
    expect(surfaceInFile()).toMatchObject({ name: SURFACE.name, color: SURFACE.newColour });
    await expectHistory({ undo: undoStep(COLOUR_ORDER), redo: null });
    await savePicture("5c-lehmton");

    // One log per order that proposed something; the one with the directive did not.
    await expect.poll(() => provenanceFiles().length, { timeout: WAIT_TIMEOUT_MS }).toBe(5);
    const entry = provenanceEntries().find(({ request }) => request === COLOUR_ORDER);
    expect(entry, "a Provenance Log with the order of the colour").toBeDefined();
    expect(entry!.mode).toBe("approval");
    expect(entry!.result.entries).toHaveLength(1);
    expect(entry!.result.entries[0]).toMatchObject({
      decision: "accepted",
      patch: { path: SURFACES_FILE, operations: COLOUR_PATCH },
    });
  });

  await step("*Rückgängig*: the walls are white again, the entry in the Provenance Log stays", async () => {
    const logged = provenanceEntries();
    await commandButton(browser(), "Rückgängig").click();
    await expectHistory({ undo: undoStep(NAME_ORDER), redo: undoStep(COLOUR_ORDER) });
    await expect.poll(wallColours, { timeout: WAIT_TIMEOUT_MS }).toEqual([SURFACE.colour]);
    expect(surfacesFile()).toBe(surfacesBefore);
    expect(provenanceEntries()).toEqual(logged);
    // Only the colour went back.
    expect(wallIds()).toHaveLength(6);
    expect(wallRecord(PARTITION.id).parameters).toMatchObject({
      thickness: PARTITION.thickness,
      height: PARTITION.higher,
    });
    await savePicture("5d-wieder-weiss");
  });

  passed = true;
});

/** The heading of the history of the conversation in the system text (#565). */
const HISTORY_HEADING = "Verlauf dieses Gesprächs, der älteste Auftrag zuerst";

/** Where `point` lies in the floor plan as it opens, in px from its middle, y downwards. */
function px([x, y]: Point): { x: number; y: number } {
  return { x: x * PIXELS_PER_METRE, y: -y * PIXELS_PER_METRE };
}

/** Whether both ends of `axis` lie in what `plan` shows now. */
async function shows(
  plan: WebdriverIO.Element,
  axis: { readonly start: Point; readonly end: Point },
): Promise<boolean> {
  const frame = await readFrame(plan);
  const { width, height } = await plan.getSize();
  return [axis.start, axis.end].every(
    ([x, y]) =>
      Math.abs(x - frame.x) * frame.pixelsPerMetre <= width / 2 &&
      Math.abs(y - frame.y) * frame.pixelsPerMetre <= height / 2,
  );
}

/** The panel „KI“. */
function chat(): ChainablePromiseElement {
  return browser().$(".ai-chat");
}

/** The button of entry `number` in „Vorschläge der KI“ that shows its components. */
function entryButton(number: number): ChainablePromiseElement {
  return proposalList().$(`button[aria-label^="Eintrag ${number}:"]`);
}

/** *Annehmen* of the only entry; the list goes with it. */
async function accept(): Promise<void> {
  await proposal(1).$("button=Annehmen").click();
  await proposalList().waitForExist({ reverse: true });
}

/**
 * The system text the provider got with the last order, which the script lets it say
 * (`echoSystem`): the line of the AI before the one that ends the order.
 */
async function receivedSystemText(): Promise<string> {
  const lines = await browser()
    .$$('ol[aria-label="Verlauf"] > li.ai-chat-from-ai')
    .map((line) => line.getProperty("textContent"));
  return String(lines.at(-2));
}

/** The name of the Undo Step of `order`: „KI: “ and its text, cut after 40 characters. */
function undoStep(order: string): string {
  return `KI: ${order.length > 40 ? `${order.slice(0, 39).trimEnd()}…` : order}`;
}

/** The AI Directives in the user's folder, those of the project and those for all. */
function memory(): { text: string; scope: string }[] {
  const folder = path.join(userData, "ai", "memory");
  if (!existsSync(folder)) {
    return [];
  }
  return readdirSync(folder).flatMap((name) => {
    const { directives } = JSON.parse(readFileSync(path.join(folder, name), "utf8")) as {
      directives: { text: string; scope: string }[];
    };
    return directives.map(({ text, scope }) => ({ text, scope }));
  });
}

/** The text of `cad/surfaces.json`, byte for byte. */
function surfacesFile(): string {
  return readFileSync(path.join(projectFolder, SURFACES_FILE), "utf8");
}

/** The Surface of the walls in `cad/surfaces.json`. */
function surfaceInFile(): { name: string; color: string } | undefined {
  return readRecord<{ entries: { name: string; color: string }[] }>(SURFACES_FILE).entries[SURFACE.index];
}

/** The parts of the project state the demo reads. */
interface State {
  allStoreysScene: { surfaces: { color: string }[] };
}

/** The colours of the Surfaces in the scene of the tab 3D, which has only walls. */
async function wallColours(): Promise<string[]> {
  const { allStoreysScene } = await projectState<State>();
  return allStoreysScene.surfaces.map(({ color }) => color);
}

/** Leaves a picture of the whole window as `name` in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}
