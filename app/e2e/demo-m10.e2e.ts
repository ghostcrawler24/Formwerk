/**
 * End-to-end test of the „Fertig, wenn“ demo of M10 in the running desktop app (ADR 0001,
 * Seam D, #232), with the scripted fake AI provider instead of a model: no key, no network.
 * The app gets the script through `FORMWERK_E2E_AI_SCRIPT` (`aiScript` of `startDesktopApp`).
 *
 * New project → the chat „KI“ starts in the Approval Mode (#220) → an order, to which the
 * fake proposes two walls: they stand in „Vorschläge der KI“, the project is still empty →
 * *Annehmen* of the first: the wall is in the model, one Undo Step „KI: <order>“ →
 * *Ablehnen* of the second: it never comes → the Schloss of the accepted wall in the
 * „Bauteile“ locks it for the AI (#225) → an order, to which the fake proposes a new height
 * for it: the entry asks (*Einmalig erlauben*, *Sperre aufheben*, #226), *Ablehnen* leaves the
 * wall unchanged.
 *
 * Outside the app it reads the `object.json` of the walls (axis, the locked wall byte for
 * byte), `id-counters.json` and the files under `provenance/ai/` (#227): one per order, with
 * the text of the order and the decisions. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { commandButton } from "./shellButtons";
import { step } from "./step";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M10";

/** The two orders, as the user types them into the chat. */
const WALLS_ORDER = "Zwei Wände an der Nordseite";
const LOCKED_ORDER = "Erhöhe die Wand wall-001 auf 3,5 m";

/** The two walls the fake proposes, in plan; the first is accepted, the second rejected. */
const ACCEPTED_AXIS = { start: [0, 0], end: [4, 0] } as const;
const REJECTED_AXIS = { start: [0, 3], end: [4, 3] } as const;

/** The ID the accepted wall gets: the first wall of the project. */
const ACCEPTED_WALL = "wall-001";

/**
 * The script of the fake provider: per order one answer with the tool calls and one with
 * the text that ends it.
 */
const SCRIPT = [
  {
    toolCalls: [proposeWall("call-1", ACCEPTED_AXIS), proposeWall("call-2", REJECTED_AXIS)],
    tokens: { input: 1800, output: 220 },
  },
  { text: "Ich schlage zwei Wände vor.", tokens: { input: 2100, output: 30 } },
  {
    toolCalls: [
      {
        id: "call-3",
        name: "propose_change",
        arguments: {
          change: {
            type: "changeObjectParameters",
            entityIds: [ACCEPTED_WALL],
            settings: [{ key: "height", value: 3.5 }],
          },
        },
      },
    ],
    tokens: { input: 1900, output: 90 },
  },
  { text: "Die Wand ist für mich gesperrt.", tokens: { input: 2000, output: 20 } },
];

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m10-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  const aiScript = path.join(temporary, "ai-script.json");
  writeFileSync(aiScript, JSON.stringify(SCRIPT, null, 2));
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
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

test("the demo of M10: in the Approval Mode the AI proposes two walls, one is accepted and one rejected; an order to a wall locked for the AI leaves it unchanged; the Provenance Log holds the orders", async () => {
  await step("„Neues Projekt“ creates the project; the chat „KI“ is there in the Approval Mode", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    const chatSwitch = commandButton(browser(), "KI");
    await chatSwitch.waitForDisplayed();
    if ((await chatSwitch.getAttribute("aria-pressed")) !== "true") {
      await chatSwitch.click();
    }
    await messageField().waitForDisplayed();
    expect(await browser().$('select[aria-label="Modus"]').getValue()).toBe("approval");
    await expectHistory({ undo: null, redo: null });
  });

  await step("an order: the AI proposes two walls in „Vorschläge der KI“, the project stays as it is", async () => {
    await sendOrder(WALLS_ORDER);
    await proposal(1).waitForDisplayed();
    await proposal(2).waitForDisplayed();
    expect(await proposal(1).getText()).toContain("Wand anlegen");
    expect(await proposal(2).getText()).toContain("Wand anlegen");
    // Proposals only: no wall, no Undo Step, no Provenance Log yet.
    expect(wallIds()).toEqual([]);
    expect(wallCounter()).toBeUndefined();
    expect(provenanceFiles()).toEqual([]);
    await expectHistory({ undo: null, redo: null });
  });

  await step("*Annehmen* of the first: the wall is in the model, one Undo Step „KI: …“", async () => {
    await proposal(1).$("button=Annehmen").click();
    await expect.poll(wallIds, { timeout: WAIT_TIMEOUT_MS }).toEqual([ACCEPTED_WALL]);
    expect(axisOf(ACCEPTED_WALL)).toEqual([[...ACCEPTED_AXIS.start], [...ACCEPTED_AXIS.end]]);
    await expectHistory({ undo: `KI: ${WALLS_ORDER}`, redo: null });
    // The second still waits for a decision, and the wall is in the „Bauteile“.
    await proposal(1).waitForExist({ reverse: true });
    await proposal(2).waitForDisplayed();
    await lockButton(ACCEPTED_WALL).waitForDisplayed();
  });

  await step("*Ablehnen* of the second: it never comes; the Provenance Log holds the order with both decisions", async () => {
    await proposal(2).$("button=Ablehnen").click();
    await proposalList().waitForExist({ reverse: true });
    expect(wallIds()).toEqual([ACCEPTED_WALL]);
    expect(wallCounter()).toBe(1);
    await expectHistory({ undo: `KI: ${WALLS_ORDER}`, redo: null });

    await expect.poll(() => provenanceFiles().length, { timeout: WAIT_TIMEOUT_MS }).toBe(1);
    const [entry] = provenanceEntries();
    expect(entry!.request).toContain(WALLS_ORDER);
    expect(entry!.provider).toBe("fake");
    expect(entry!.mode).toBe("approval");
    expect(entry!.result.entries.map((result) => result.decision)).toEqual(["accepted", "rejected"]);
  });

  let lockedRecord = "";
  await step("the Schloss of the wall in „Bauteile“ locks it for the AI: one Undo Step „Für KI sperren“", async () => {
    const lock = lockButton(ACCEPTED_WALL);
    expect(await lock.getAttribute("aria-pressed")).toBe("false");
    await lock.click();
    await expect.poll(() => lock.getAttribute("aria-pressed"), { timeout: WAIT_TIMEOUT_MS }).toBe("true");
    await expectHistory({ undo: "Für KI sperren", redo: null });
    await expect
      .poll(() => (JSON.parse(wallFile(ACCEPTED_WALL)) as { aiAccess?: string }).aiAccess, {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe("locked");
    lockedRecord = wallFile(ACCEPTED_WALL);
  });

  await step("an order to the locked wall: the entry asks, *Ablehnen* leaves the wall unchanged; the Provenance Log holds this order too", async () => {
    await sendOrder(LOCKED_ORDER);
    await proposal(1).waitForDisplayed();
    expect(await proposal(1).getText()).toContain("gesperrt");
    // Instead of *Annehmen*: *Einmalig erlauben* and *Sperre aufheben* (#226).
    expect(await proposal(1).$("button=Annehmen").isExisting()).toBe(false);
    expect(await proposal(1).$("button=Einmalig erlauben").isDisplayed()).toBe(true);
    expect(await proposal(1).$("button=Sperre aufheben").isDisplayed()).toBe(true);
    // The wall is as it was while the entry asks.
    expect(wallFile(ACCEPTED_WALL)).toBe(lockedRecord);

    await proposal(1).$("button=Ablehnen").click();
    await proposalList().waitForExist({ reverse: true });
    await expect.poll(() => provenanceFiles().length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    expect(wallFile(ACCEPTED_WALL)).toBe(lockedRecord);
    expect(wallIds()).toEqual([ACCEPTED_WALL]);
    expect(await lockButton(ACCEPTED_WALL).getAttribute("aria-pressed")).toBe("true");
    await expectHistory({ undo: "Für KI sperren", redo: null });

    const entry = provenanceEntries().find((other) => other.request.includes(LOCKED_ORDER));
    expect(entry, "a Provenance Log with the order to the locked wall").toBeDefined();
    expect(entry!.result.entries.length).toBe(1);
    expect(entry!.result.entries[0]!.decision).not.toBe("accepted");
  });

  passed = true;
});

/** The window of the running app. */
function browser(): WebdriverIO.Browser {
  if (app === undefined) {
    throw new Error("the app is not running");
  }
  return app.browser;
}

/** A call of „Änderung vorschlagen“ for a new straight wall on the Erdgeschoss. */
function proposeWall(id: string, axis: { start: readonly number[]; end: readonly number[] }) {
  return {
    id,
    name: "propose_change",
    arguments: {
      change: {
        type: "createWall",
        baseStorey: "storey-ground",
        start: axis.start,
        end: axis.end,
        parameters: [
          { key: "height", value: 2.8 },
          { key: "thickness", value: 0.24 },
        ],
      },
    },
  };
}

/** The field of the chat for the order. */
function messageField(): ChainablePromiseElement {
  return browser().$('textarea[aria-label="Nachricht an die KI"]');
}

/** Types `text` into the chat and sends it, and waits until the order has ended. */
async function sendOrder(text: string): Promise<void> {
  await messageField().setValue(text);
  await browser().$(".ai-chat").$("button=Senden").click();
  await expect
    .poll(() => browser().$('.ai-chat [role="status"]').getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe("");
  await expect
    .poll(() => browser().$('[aria-label="Verlauf"]').getText(), { timeout: WAIT_TIMEOUT_MS })
    .toContain(text);
}

/** The list „Vorschläge der KI“ of the open AI Change Set. */
function proposalList(): ChainablePromiseElement {
  return browser().$('[aria-label="Vorschläge der KI"]');
}

/** The item of entry `number` in „Vorschläge der KI“, with its buttons. */
function proposal(number: number): ChainablePromiseElement {
  return proposalList().$(`li:has(> button[aria-label^="Eintrag ${number}:"])`);
}

/**
 * The Schloss of the component `entityId` in the panel „Bauteile“, beside its row: the row
 * names the component („Wand“) and has its ID in the tooltip („wall-001 (wall)“).
 */
function lockButton(entityId: string): ChainablePromiseElement {
  return browser().$(
    `.component-list-line:has(> .component-list-row[title^="${entityId} "]) > .component-list-lock`,
  );
}

/**
 * Waits until „Rückgängig“ and „Wiederholen“ name the next Undo Steps `undo` and `redo`,
 * greyed out without one (as in the demo of M2).
 */
async function expectHistory({ undo, redo }: { undo: string | null; redo: string | null }): Promise<void> {
  const shown = async (label: string) => {
    const button = commandButton(browser(), label);
    const title = await button.getAttribute("title");
    return (await button.isEnabled()) ? title : `${title}, greyed out`;
  };
  const expected = (label: string, next: string | null, keys: string) =>
    next === null ? `${label} (${keys}), greyed out` : `${label}: ${next} (${keys})`;
  await expect
    .poll(async () => [await shown("Rückgängig"), await shown("Wiederholen")], {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual([expected("Rückgängig", undo, "Strg+Z"), expected("Wiederholen", redo, "Strg+Shift+Z")]);
}

/** The IDs of the walls in the project folder, sorted. */
function wallIds(): string[] {
  const objects = path.join(projectFolder, "objects");
  if (!existsSync(objects)) {
    return [];
  }
  return readdirSync(objects)
    .filter((name) => name.startsWith("wall-") && existsSync(path.join(objects, name, "object.json")))
    .sort();
}

/** The counter of the walls in `id-counters.json`; `undefined` before the first wall. */
function wallCounter(): number | undefined {
  const counters = JSON.parse(readFileSync(path.join(projectFolder, "id-counters.json"), "utf8")) as {
    counters: Record<string, number>;
  };
  return counters.counters.wall;
}

/** The text of the file of the wall `entityId`, byte for byte. */
function wallFile(entityId: string): string {
  return readFileSync(path.join(projectFolder, "objects", entityId, "object.json"), "utf8");
}

/** The axis of the wall `entityId` from its file, start and end, as points in plan. */
function axisOf(entityId: string): [number, number][] {
  const record = JSON.parse(wallFile(entityId)) as { placement: { axis: [number, number, number][] } };
  return record.placement.axis.map(([x, y]) => [x, y]);
}

/** One line of a Provenance Log of the AI, as far as the demo reads it. */
interface ProvenanceEntry {
  provider: string;
  mode: string;
  request: string;
  result: { entries: { decision: string }[] };
}

/** The files under `provenance/ai/` in the project folder, sorted. */
function provenanceFiles(): string[] {
  const folder = path.join(projectFolder, "provenance", "ai");
  if (!existsSync(folder)) {
    return [];
  }
  return readdirSync(folder)
    .filter((name) => name.endsWith(".jsonl"))
    .sort();
}

/** The entries of all Provenance Logs of the AI, one line per file. */
function provenanceEntries(): ProvenanceEntry[] {
  return provenanceFiles().flatMap((name) =>
    readFileSync(path.join(projectFolder, "provenance", "ai", name), "utf8")
      .split("\n")
      .filter((line) => line.trim() !== "")
      .map((line) => JSON.parse(line) as ProvenanceEntry),
  );
}
