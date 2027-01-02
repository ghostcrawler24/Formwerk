/**
 * The helpers the end-to-end demos share (ADR 0001, Seam D, #241): choose a tool, select at
 * a point, check the hint, move the pointer, type over a field, read the state of the
 * project. Each demo used to carry its own copies.
 *
 * A demo keeps the running app and its folders in module variables of its own and hands
 * them over once with {@link bindDemo}; the helpers read them through the accessors, so they
 * see the app running now, also after a restart.
 */

import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

import { expect } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { meshesFromBytes, type MeshGeometry } from "../src/backend/MeshBytes";
import type { DesktopApp } from "./desktopApp";
import { commandButton, toolButton, type ToolName } from "./shellButtons";
import { recordFailuresOf } from "./step";

/** How long a helper waits until the app shows what the demo expects. */
export const WAIT_TIMEOUT_MS = 15_000;

/** What a demo hands over: where its app, its project folder and its temporary folder are now. */
export interface DemoBinding {
  readonly app: () => DesktopApp | undefined;
  readonly projectFolder: () => string;
  readonly temporary: () => string;
}

let binding: DemoBinding | undefined;

/** Hands the state of the demo to the helpers; call it once at the top of the demo file. */
export function bindDemo(demo: DemoBinding): void {
  binding = demo;
  recordFailuresOf(() => demo.app()?.browser ?? null);
}

function bound(): DemoBinding {
  if (binding === undefined) {
    throw new Error("the demo is not bound to the support: call bindDemo first");
  }
  return binding;
}

/** The window of the app running now. */
export function browser(): WebdriverIO.Browser {
  const app = bound().app();
  if (app === undefined) {
    throw new Error("the app is not running");
  }
  return app.browser;
}

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
export function floorPlan(): ChainablePromiseElement {
  return browser().$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
}

/** The palette „Segment“ of a Polywand. */
export function segmentPalette(): ChainablePromiseElement {
  return browser().$('[role="toolbar"][aria-label="Segment"]');
}

/** The titles of the tabs in the middle, from left to right. */
export async function tabTitles(): Promise<string[]> {
  return browser().$$("button.shell-tab").map((tab) => tab.getText());
}

/** Chooses the tool `label` in the toolbar at the left edge of the middle. */
export async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/**
 * Clicks `offset` px from the middle of `plan` (into the middle without one) with „Auswahl“
 * until the hint text shows `entityId`, the component selected: the new scene comes from the
 * backend a moment after a change. Then waits up to a second for the infobox the selection may
 * bring (#430).
 */
export async function selectAt(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number } | undefined,
  entityId: string,
): Promise<void> {
  const hint = browser().$(".statusbar-hint");
  await browser().waitUntil(
    async () => {
      await plan.click(offset);
      return (await hint.getText()) === entityId;
    },
    { timeoutMsg: `a click into the floor plan does not show ${entityId} in the status bar` },
  );
  // One component selected brings the infobox a moment later, from the backend, and the plan
  // moves down with it (#430): the next click goes to where it is then. Going on without it
  // would let the plan move between two clicks, and the second hit e.g. the Pet Palette.
  await browser().$('[role="group"][aria-label="Infobox"]').waitForDisplayed({
    timeoutMsg: `the infobox of ${entityId} does not appear`,
  });
}

/** Waits until the hint text of the status bar is `text`, or matches it. */
export async function expectHint(text: string | RegExp): Promise<void> {
  const poll = expect.poll(() => browser().$(".statusbar-hint").getText(), {
    timeout: WAIT_TIMEOUT_MS,
  });
  await (typeof text === "string" ? poll.toBe(text) : poll.toMatch(text));
}

/**
 * Waits until the hint texts beside the pointer (snap marker or guide line) are just
 * `text`, or none for `null`.
 */
export async function expectSnapLabel(text: string | null): Promise<void> {
  await expect
    .poll(async () => browser().$$(".viewport-snap-label").map((label) => label.getText()), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual(text === null ? [] : [text]);
}

/** Waits until `count` kept points of the track show their ring in the plan. */
export async function expectKeptPoints(count: number): Promise<void> {
  await expect
    .poll(() => browser().$$(".viewport-kept-point").length, { timeout: WAIT_TIMEOUT_MS })
    .toBe(count);
}

/**
 * Waits until „Rückgängig“ and „Wiederholen“ name the next Undo Steps `undo` and `redo`,
 * greyed out without one: their titles, e.g. „Rückgängig: Löschen (Strg+Z)“, and „greyed
 * out“ after the title of one that is.
 */
export async function expectHistory({
  undo,
  redo,
}: {
  undo: string | null;
  redo: string | null;
}): Promise<void> {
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

/**
 * Replaces the text of `field` with `text`, typed as a user does. `setValue` of WebdriverIO
 * does not replace the text of a filled field.
 */
export async function typeOver(field: ChainablePromiseElement, text: string): Promise<void> {
  await field.click();
  await browser().keys([Key.Ctrl, "a"]);
  await browser().keys(text);
  expect(await field.getValue()).toBe(text);
}

/**
 * Moves the pointer without a click `offset` px from the middle of `plan`, with the key
 * `hold` (Shift or Alt) held if given: then it stays held for the moves after it. The
 * coordinates in the status bar follow the pointer a moment later, so this waits until they
 * show the same twice.
 */
export async function movePointer(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
  { hold }: { hold?: string } = {},
): Promise<void> {
  const coordinates = browser().$(".statusbar-coordinates");
  const before = await coordinates.getText();
  // A move one pixel aside first, so the status bar changes even at the same place.
  const pointer = browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x + 1, y: offset.y })
    .pause(50)
    .move({ origin: plan, x: offset.x, y: offset.y });
  if (hold !== undefined) {
    // Without releasing it, the key stays held for the moves after it.
    await browser().action("key").down(hold).perform(true);
  }
  await pointer.perform(hold !== undefined);
  // Back at the same place as before, they show the same again, after a moment.
  let last = before;
  let reads = 0;
  await browser().waitUntil(
    async () => {
      const text = await coordinates.getText();
      reads += 1;
      const settled = text === last && (text !== before || reads > 2);
      last = text;
      return settled;
    },
    { interval: 100, timeoutMsg: "the status bar does not show where the pointer is" },
  );
}

/** What a floor plan shows: the point in its middle, in metres, and its scale. */
export interface PlanFrame {
  readonly x: number;
  readonly y: number;
  readonly pixelsPerMetre: number;
}

/** Finds out what `plan` shows, from the coordinates in the status bar at two of its places. */
export async function readFrame(plan: WebdriverIO.Element): Promise<PlanFrame> {
  const coordinates = async (offset: { x: number; y: number }) => {
    await movePointer(plan, offset);
    const text = await browser().$(".statusbar-coordinates").getText();
    const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
    if (match === null) {
      throw new Error(`the status bar shows no coordinates but „${text}“`);
    }
    return { x: Number(match[1]), y: Number(match[2]) };
  };
  const reach = 200;
  const left = await coordinates({ x: -reach, y: 0 });
  const right = await coordinates({ x: reach, y: 0 });
  return {
    x: (left.x + right.x) / 2,
    y: (left.y + right.y) / 2,
    pixelsPerMetre: (2 * reach) / (right.x - left.x),
  };
}

/**
 * Clicks `offset` px from the middle of `plan` through the actions of the pointer, so a key
 * held since {@link movePointer} goes with the click (Shift on a click sets the point on the
 * snapped direction).
 */
export async function clickPointer(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
): Promise<void> {
  await browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x, y: offset.y })
    .down()
    .up()
    .perform(true);
}

/** Lets go of the key `key`, held since {@link movePointer} with `hold`. */
export async function release(key: string): Promise<void> {
  await browser().action("key").up(key).perform();
}

/** Waits until the project has `count` walls, by the counter in `id-counters.json`. */
export async function expectWallCount(count: number): Promise<void> {
  await expect
    .poll(
      () => {
        try {
          return readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall;
        } catch {
          return undefined;
        }
      },
      { timeout: WAIT_TIMEOUT_MS },
    )
    .toBe(count);
}

/**
 * The state of the open project as the backend of the app gives it to the UI, which shows
 * its scenes in the floor plan and the tab 3D: the operation `project_state` behind
 * `BackendClient.projectState`, called in the window of the app. `State` names the parts
 * the demo reads.
 */
export async function projectState<State>(): Promise<State> {
  return browser().execute(() => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> };
    }).__TAURI_INTERNALS__;
    return internals.invoke("project_state");
  }) as Promise<State>;
}

/**
 * The geometry of each of `meshes` of the project state, in their order, as the tab 3D draws it:
 * the state only names it by its Mesh Key (#623), the command `meshes` behind
 * `BackendClient.meshes` has it. A state has to be the one shown, not one before a change.
 */
export async function geometriesOf(meshes: readonly { meshKey: string }[]): Promise<MeshGeometry[]> {
  const keys = meshes.map(({ meshKey }) => meshKey);
  const bytes = (await browser().execute(async (asked: string[]) => {
    const internals = (window as unknown as {
      __TAURI_INTERNALS__: {
        invoke: (command: string, input: object) => Promise<ArrayBuffer | number[]>;
      };
    }).__TAURI_INTERNALS__;
    const answer = await internals.invoke("meshes", { keys: asked });
    // WebDriver only carries JSON.
    return Array.isArray(answer) ? answer : Array.from(new Uint8Array(answer));
  }, keys)) as number[];
  const found = meshesFromBytes(Uint8Array.from(bytes).buffer);
  expect(found.missing, "the meshes the app does not know").toEqual([]);
  return keys.map((key) => found.meshes.get(key)!);
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
export function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(bound().projectFolder(), relativePath), "utf8")) as T;
}

/** Where a wall end is connected to. */
export interface WallEndRef {
  wallRef: string;
  end: "start" | "end" | "body";
}

/** The parts of the `object.json` of a wall the demos read. */
export interface WallRecord {
  layerRef?: string;
  aiAccess?: string;
  references: { connections?: { start?: WallEndRef[]; end?: WallEndRef[] } };
  placement: { axis: [number, number, number][]; arcAngle?: number };
  parameters: Record<string, unknown>;
}

/** The file of the wall `entityId`, as JSON. */
export function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

/** The axis of the wall `entityId` from its file, start and end, as points in plan. */
export function axisOf(entityId: string): [number, number][] {
  return axisInPlan(wallRecord(entityId));
}

/** The axis of `wall` as points in plan, without the height. */
export function axisInPlan(wall: Pick<WallRecord, "placement">): [number, number][] {
  return wall.placement.axis.map(([x, y]) => [x, y]);
}

/** Every file of the project folder outside `.git/`, by its path, with its contents. */
export function folderContents(): Record<string, string> {
  const projectFolder = bound().projectFolder();
  const contents: Record<string, string> = {};
  const walk = (relative: string) => {
    for (const entry of readdirSync(path.join(projectFolder, relative), { withFileTypes: true })) {
      const entryPath = path.join(relative, entry.name);
      if (entry.isDirectory()) {
        if (entryPath !== ".git") {
          walk(entryPath);
        }
      } else {
        contents[entryPath] = readFileSync(path.join(projectFolder, entryPath), "utf8");
      }
    }
  };
  walk("");
  return contents;
}

/**
 * Runs Git in the project folder, without the user's configuration, and returns what it
 * prints; fails with Git's message if Git fails, e.g. `git log` without any commit.
 */
export function git(...args: string[]): string {
  return gitIn(bound().projectFolder(), ...args);
}

/** The panel „Git“ at the left (#376): the branch button, the Working Changes, the history. */
export function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/** Waits until the branch button names `name` as the current branch. */
export async function expectCurrentBranch(
  name: string,
  timeout: number = WAIT_TIMEOUT_MS,
): Promise<void> {
  await expect
    .poll(() => gitPanel().$("button.git-branch-button").getAttribute("aria-label"), { timeout })
    .toBe(`Aktueller Branch: ${name}`);
}

/**
 * A Model Commit from the panel „Git“ (#374). Afterwards nothing is left to commit, Git has it
 * under `title` and the field is empty again.
 */
export async function modelCommit(
  title: string,
  {
    description = "",
    timeout = WAIT_TIMEOUT_MS,
  }: { readonly description?: string; readonly timeout?: number } = {},
): Promise<void> {
  const field = gitPanel().$('input[aria-label="Titel"]');
  await field.setValue(title);
  expect(await field.getValue()).toBe(title);
  if (description !== "") {
    await gitPanel().$('textarea[aria-label="Beschreibung"]').setValue(description);
  }
  // A click on the button while it is disabled would do nothing, without an error.
  const commit = gitPanel().$("button.git-commit-button");
  await commit.waitForEnabled({ timeout });
  await commit.click();
  await gitPanel()
    .$(`p[role="status"]=Model Commit „${title}“ erstellt.`)
    .waitForDisplayed({ timeout });
  expect(await field.getValue()).toBe("");
  expect(git("status", "--porcelain")).toBe("");
  expect(git("log", "-1", "--format=%s").trim()).toBe(title);
}

/** Runs Git in `folder` like {@link git}, e.g. in a bare repository that stands for GitHub. */
export function gitIn(folder: string, ...args: string[]): string {
  const result = spawnSync("git", ["-C", folder, ...args], {
    encoding: "utf8",
    env: {
      ...process.env,
      GIT_CONFIG_GLOBAL: path.join(bound().temporary(), "gitconfig"),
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

// The chat „KI“ and the files of its orders (M10, #232), shared by the demos that talk to the
// fake AI provider.

/** The field of the chat for the order. */
export function messageField(): ChainablePromiseElement {
  return browser().$('textarea[aria-label="Nachricht an die KI"]');
}

/** Types `text` into the chat and sends it, and waits until the order has ended. */
export async function sendOrder(text: string): Promise<void> {
  await messageField().setValue(text);
  await browser().$(".ai-chat").$("button=Senden").click();
  await expect
    .poll(() => browser().$('.ai-chat [role="status"]').getText(), { timeout: WAIT_TIMEOUT_MS })
    .toBe("");
  await expect
    .poll(() => browser().$('ol[aria-label="Verlauf"]').getText(), { timeout: WAIT_TIMEOUT_MS })
    .toContain(text);
}

/** The list „Vorschläge der KI“ of the open AI Change Set. */
export function proposalList(): ChainablePromiseElement {
  return browser().$('[aria-label="Vorschläge der KI"]');
}

/** The item of entry `number` in „Vorschläge der KI“, with its buttons. */
export function proposal(number: number): ChainablePromiseElement {
  return proposalList().$(`li:has(> button[aria-label^="Eintrag ${number}:"])`);
}

/**
 * The Schloss of the wall `entityId` in the panel „Bauteile“: a new wall is named „Wand“, so
 * the Schloss names it with its ID („Für KI gesperrt: Wand (wall-001)“).
 */
export function lockButton(entityId: string): ChainablePromiseElement {
  return browser().$(`.component-list-lock[aria-label="Für KI gesperrt: Wand (${entityId})"]`);
}

/** The IDs of the walls in the project folder, sorted. */
export function wallIds(): string[] {
  const objects = path.join(bound().projectFolder(), "objects");
  if (!existsSync(objects)) {
    return [];
  }
  return readdirSync(objects)
    .filter((name) => name.startsWith("wall-") && existsSync(path.join(objects, name, "object.json")))
    .sort();
}

/** The counter of the walls in `id-counters.json`; `undefined` before the first wall. */
export function wallCounter(): number | undefined {
  const counters = JSON.parse(readFileSync(path.join(bound().projectFolder(), "id-counters.json"), "utf8")) as {
    counters: Record<string, number>;
  };
  return counters.counters.wall;
}

/** The text of the file of the wall `entityId`, byte for byte. */
export function wallFile(entityId: string): string {
  return readFileSync(path.join(bound().projectFolder(), "objects", entityId, "object.json"), "utf8");
}

/** One line of a Provenance Log of the AI, as far as the demo reads it. */
export interface ProvenanceEntry {
  provider: string;
  mode: string;
  request: string;
  result: {
    entries: {
      decision: string;
      title: string;
      entityId?: string;
      patch?: { path: string; operations: unknown[] };
    }[];
  };
}

/** The files under `provenance/ai/` in the project folder, sorted. */
export function provenanceFiles(): string[] {
  const folder = path.join(bound().projectFolder(), "provenance", "ai");
  if (!existsSync(folder)) {
    return [];
  }
  return readdirSync(folder)
    .filter((name) => name.endsWith(".jsonl"))
    .sort();
}

/** The entries of all Provenance Logs of the AI, one line per file. */
export function provenanceEntries(): ProvenanceEntry[] {
  return provenanceFiles().flatMap((name) =>
    readFileSync(path.join(bound().projectFolder(), "provenance", "ai", name), "utf8")
      .split("\n")
      .filter((line) => line.trim() !== "")
      .map((line) => JSON.parse(line) as ProvenanceEntry),
  );
}

/**
 * A call of „Änderung vorschlagen“ for a new straight wall on the Erdgeschoss, 2.8 m high and
 * 0.24 m thick unless said otherwise.
 */
export function proposeWall(
  id: string,
  axis: { start: readonly number[]; end: readonly number[] },
  { height = 2.8, thickness = 0.24 }: { height?: number; thickness?: number } = {},
) {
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
          { key: "height", value: height },
          { key: "thickness", value: thickness },
        ],
      },
    },
  };
}

/**
 * Clicks the `points` of `plan`, px from its middle, one after the other, each exactly at its
 * place. On a busy machine the app needs more than 500 ms for a click; the pointer then rests
 * on that point, the track keeps it, and its lines would catch the next click beside its place
 * (#451). So before each click Escape clears the kept points, as a user does.
 */
export async function clickPoints(
  plan: WebdriverIO.Element | ChainablePromiseElement,
  ...points: readonly { readonly x: number; readonly y: number }[]
): Promise<void> {
  const origin = await plan;
  for (const { x, y } of points) {
    const place = { x: Math.round(x), y: Math.round(y) };
    // Away from the last point first: the track would keep it again.
    await movePointer(origin, place);
    await clearKeptPoints();
    await browser().action("pointer").move({ origin, ...place }).down().up().perform();
  }
}

/** Clears the kept points of the track, if there are any: without one, Escape takes back a step. */
async function clearKeptPoints(): Promise<void> {
  if ((await browser().$$(".viewport-kept-point").length) > 0) {
    await browser().keys(Key.Escape);
    await expectKeptPoints(0);
  }
}
