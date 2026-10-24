/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.2 in the running desktop app (ADR 0001,
 * Seam D): new project → a first wall, 3 m long → while the second wall is drawn without
 * Shift, its direction follows the pointer freely and it snaps only to points (the end of the
 * first wall); with Shift it snaps onto 30° with a guide line → with Alt held, the third wall
 * snaps nowhere, not even at the end of the first → „Sonderfang“ „Teilung 3“ sets the start of
 * the fourth wall on a third of the first → „Benutzerursprung setzen“ at a wall corner: the
 * tracker shows X = 0, Y = 0 there.
 *
 * Outside the app it reads the `object.json` of the walls (the free and the snapped
 * directions, the end not snapped with Alt, the start on a third) and checks that the input
 * aids (Sonderfang, Benutzerursprung, tracker) left the project folder as it was: the same
 * files with the same contents, and the same `git status`. Each step fails the test if it
 * does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demos of M1 to M3.1, everything lives in a temporary folder.
 */

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { step } from "./step";
import { commandButton, snapButton, toolButton, type ToolName } from "./shellButtons";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-2";

/** The wall drawn first, 3 m long: the walls after it snap to its end and to its thirds. */
const FIRST_WALL = "wall-001";
/** The wall drawn second, snapped with Shift onto 30°. */
const SECOND_WALL = "wall-002";
/** The wall drawn third, its end set with Alt beside the start of the first. */
const THIRD_WALL = "wall-003";
/** The wall drawn fourth, its start on a third of the first („Teilung 3“). */
const FOURTH_WALL = "wall-004";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demos of M1 to M3.1), y up in the plan, down on the screen. The first wall goes from
 * (-3 m, -1 m) to (0, -1 m), snapping onto nothing.
 */
const FIRST_START = { x: -150, y: 50 };
const FIRST_END = { x: 0, y: 50 };

/**
 * The second wall starts at (1 m, 1 m), away from everything. The pointer 2 m from it at 32°
 * lies 2° beside 30° of the angle list: without Shift the direction stays at 32°, with Shift
 * it snaps onto 30°. Without Shift, the pointer 2 px beside the end of the first wall snaps
 * there (Fang, 10 px), without a guide line.
 */
const SECOND_START = { x: 50, y: -50 };
const SECOND_POINTER = { x: 135, y: -103 };
const BESIDE_FIRST_END = { x: 2, y: 52 };

/**
 * The third wall starts at (-3 m, 2 m), above the start of the first; its end is clicked
 * 2 px beside that start, with Alt held: it stays where it is clicked.
 */
const THIRD_START = { x: -150, y: -100 };
const BESIDE_FIRST_START = { x: -148, y: 48 };

/**
 * The fourth wall starts with „Teilung 3“ 2 px beside a third of the first wall,
 * (-2 m, -1 m), and ends 2 m below it, away from everything.
 */
const BESIDE_FIRST_THIRD = { x: -98, y: 52 };
const FOURTH_END = { x: -100, y: 150 };

/** „Benutzerursprung setzen“ at the start of the second wall, clicked 2 px beside it. */
const BESIDE_SECOND_START = { x: 52, y: -48 };

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-2-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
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

test("the demo of M3.2: a wall free without Shift, snapping only to points, with Shift onto 30°, with Alt snapping nowhere, „Teilung 3“ on a third of a wall, and the Benutzerursprung at a wall corner with X = 0, Y = 0 in the tracker, without a change in the project folder", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain("Grundriss Erdgeschoss");
    await floorPlan().waitForDisplayed();
  });

  await step("the wall tool draws the first wall, 3 m long", async () => {
    await chooseTool("Wand");
    const plan = await floorPlan();
    await plan.click(FIRST_START);
    await plan.click(FIRST_END);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await expectWallCount(1);
    expect(wallLength(wallRecord(FIRST_WALL))).toBeCloseTo(3, 1);
  });

  await step("without Shift the second wall follows the pointer freely at 32°, without a guide line, and snaps only to a point, the end of the first wall", async () => {
    const plan = await floorPlan();
    await plan.click(SECOND_START);
    await expectHint(/Endpunkt klicken/);
    await movePointer(plan, SECOND_POINTER);
    await expectSnapLabel(null);
    const free = await expectLive();
    expect(Number(free.angle)).toBeCloseTo(32, 0);

    await movePointer(plan, BESIDE_FIRST_END);
    await expectSnapLabel("Endpunkt");
  });

  await step("with Shift held, the direction snaps onto 30° with a guide line, and the click with Shift sets the end on 30°", async () => {
    const plan = await floorPlan();
    await movePointer(plan, SECOND_POINTER, { hold: Key.Shift });
    await expectSnapLabel("30°");
    const snapped = await expectLive();
    expect(snapped.angle).toBe("30.0");
    expect(snapped.length).toBeCloseTo(2, 1);

    await clickPointer(plan, SECOND_POINTER);
    await release(Key.Shift);
    await expectWallCount(2);
    expect(directionDegrees(wallRecord(SECOND_WALL))).toBeCloseTo(30, 5);
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("with Alt held, the third wall snaps nowhere: its end stays beside the start of the first wall, where it snaps without Alt", async () => {
    const plan = await floorPlan();
    await plan.click(THIRD_START);
    await expectHint(/Endpunkt klicken/);
    await movePointer(plan, BESIDE_FIRST_START);
    await expectSnapLabel("Endpunkt");

    await movePointer(plan, BESIDE_FIRST_START, { hold: Key.Alt });
    await expectSnapLabel(null);
    await clickPointer(plan, BESIDE_FIRST_START);
    await release(Key.Alt);
    await expectWallCount(3);

    const end = wallRecord(THIRD_WALL).placement.axis[1]!;
    const firstStart = wallRecord(FIRST_WALL).placement.axis[0]!;
    // 2 px beside it on both axes: about 0.057 m away, not snapped onto it.
    expect(distance(end, firstStart)).toBeGreaterThan(0.03);
    expect(distance(end, firstStart)).toBeLessThan(0.1);
  });

  await step("„Sonderfang“ „Teilung 3“ is chosen in its dialog, without a change in the project folder", async () => {
    const folderBefore = folderContents();
    const gitBefore = git("status", "--porcelain", "--untracked-files=all");

    await snapButton(browser(), "Sonderfang").click();
    const parts = browser().$('input[aria-label="Anzahl der Teile"]');
    await parts.waitForDisplayed();
    await parts.setValue("3");
    await browser().$("button=OK").click();
    await parts.waitForExist({ reverse: true });
    await expect
      .poll(() => snapButton(browser(), "Sonderfang").getAttribute("aria-pressed"), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe("true");
    expect(await snapButton(browser(), "Sonderfang").getAttribute("title")).toBe(
      "Sonderfang: Teilung 3",
    );

    expect(folderContents()).toEqual(folderBefore);
    expect(git("status", "--porcelain", "--untracked-files=all")).toBe(gitBefore);
  });

  await step("„Teilung 3“ sets the start of the fourth wall on a third of the first", async () => {
    const plan = await floorPlan();
    await movePointer(plan, BESIDE_FIRST_THIRD);
    await expectSnapLabel("Teilung 1/3");
    await plan.click(BESIDE_FIRST_THIRD);
    await expectHint(/Endpunkt klicken/);
    await plan.click(FOURTH_END);
    await expectWallCount(4);

    const [start, end] = wallRecord(FIRST_WALL).placement.axis;
    const third: Point3 = [
      start![0] + (end![0] - start![0]) / 3,
      start![1] + (end![1] - start![1]) / 3,
      start![2] + (end![2] - start![2]) / 3,
    ];
    expectPointCloseTo(wallRecord(FOURTH_WALL).placement.axis[0], third);
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("„Benutzerursprung setzen“ at the start of the second wall: the tracker shows X = 0, Y = 0 there, without a change in the project folder", async () => {
    const folderBefore = folderContents();
    const gitBefore = git("status", "--porcelain", "--untracked-files=all");

    await snapButton(browser(), "Benutzerursprung setzen").click();
    await expectHint("Benutzerursprung klicken, Escape bricht ab.");
    const plan = await floorPlan();
    await movePointer(plan, BESIDE_SECOND_START);
    await expectSnapLabel("Endpunkt");
    await plan.click(BESIDE_SECOND_START);
    await expect
      .poll(() => snapButton(browser(), "Benutzerursprung zurücksetzen").isEnabled(), {
        timeout: WAIT_TIMEOUT_MS,
      })
      .toBe(true);
    expect(await snapButton(browser(), "Benutzerursprung setzen").getAttribute("aria-pressed")).not.toBe(
      "true",
    );
    await expectHint(/Anfangspunkt klicken/);

    // Back at the wall corner, a typed „0“ opens the tracker with it in „X“; „Y“ shows the
    // value at the pointer, snapped onto the corner.
    await movePointer(plan, BESIDE_SECOND_START);
    await expectSnapLabel("Endpunkt");
    await browser().keys("0");
    const x = browser().$('.pointer-input input[aria-label="X"]');
    const y = browser().$('.pointer-input input[aria-label="Y"]');
    await x.waitForDisplayed();
    expect(await x.getValue()).toBe("0");
    expect(await y.getValue()).toBe("");
    await expect
      .poll(() => y.getAttribute("placeholder"), { timeout: WAIT_TIMEOUT_MS })
      .toBe("0.00");
    // Without the typed „0“, „X“ shows the value at the pointer as well.
    await browser().keys(Key.Backspace);
    expect(await x.getValue()).toBe("");
    await expect
      .poll(() => x.getAttribute("placeholder"), { timeout: WAIT_TIMEOUT_MS })
      .toBe("0.00");

    await browser().keys(Key.Escape);
    await x.waitForExist({ reverse: true });
    await expectHistory({ undo: "Wand anlegen", redo: null });

    // Outside the app: the project folder as before the Benutzerursprung and the tracker.
    expect(folderContents()).toEqual(folderBefore);
    expect(git("status", "--porcelain", "--untracked-files=all")).toBe(gitBefore);
    expect(
      readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall,
    ).toBe(4);
  });

  passed = true;
});

/** The window of the app. */
function browser(): WebdriverIO.Browser {
  if (app === undefined) {
    throw new Error("the app is not running");
  }
  return app.browser;
}

/** The titles of the tabs in the middle, from left to right. */
async function tabTitles(): Promise<string[]> {
  return browser().$$("button.shell-tab").map((tab) => tab.getText());
}

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
function floorPlan(): ChainablePromiseElement {
  return browser().$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
}

async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/**
 * Moves the pointer without a click `offset` px from the middle of `plan`, with the key
 * `hold` (Shift or Alt) held if given: then it stays held until {@link release}. The
 * coordinates in the status bar follow the pointer a moment later, so this waits until they
 * show the same twice (as in the demo of M3.1).
 */
async function movePointer(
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

/**
 * Clicks `offset` px from the middle of `plan` through the actions of the pointer, so a key
 * held since {@link movePointer} goes with the click.
 */
async function clickPointer(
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
async function release(key: string): Promise<void> {
  await browser().action("key").up(key).perform();
}

/**
 * Waits until the label at the pointer and the field „Länge und Winkel“ of the status bar
 * show the same Live-Anzeige, e.g. „2.00 m · 30.0°“, and returns its length in metres and
 * its angle as written.
 */
async function expectLive(): Promise<{ length: number; angle: string }> {
  let shown = "";
  await expect
    .poll(
      async () => {
        const label = await browser().$(".viewport-pointer-label").getText();
        const status = await browser().$(".statusbar-live").getText();
        shown = status;
        return label === status ? status : `${label} (label) ≠ ${status} (status bar)`;
      },
      { timeout: WAIT_TIMEOUT_MS },
    )
    .toMatch(/^-?\d+\.\d{2} m · \d+\.\d°$/);
  const match = /^(-?\d+\.\d{2}) m · (\d+\.\d)°$/.exec(shown)!;
  return { length: Number(match[1]), angle: match[2]! };
}

/**
 * Waits until the hint texts beside the pointer (snap marker or guide line) are just
 * `text`, or none for `null`.
 */
async function expectSnapLabel(text: string | null): Promise<void> {
  await expect
    .poll(async () => browser().$$(".viewport-snap-label").map((label) => label.getText()), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual(text === null ? [] : [text]);
}

async function expectHint(text: string | RegExp): Promise<void> {
  const poll = expect.poll(() => browser().$(".statusbar-hint").getText(), {
    timeout: WAIT_TIMEOUT_MS,
  });
  await (typeof text === "string" ? poll.toBe(text) : poll.toMatch(text));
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

/** Waits until the project has `count` walls, by the counter in `id-counters.json`. */
async function expectWallCount(count: number): Promise<void> {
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

type Point3 = [number, number, number];

interface WallRecord {
  placement: { axis: Point3[] };
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

/** The direction of the axis of `wall`, counter-clockwise from +x, in degrees. */
function directionDegrees(wall: WallRecord): number {
  const [[x, y], [endX, endY]] = wall.placement.axis;
  return (Math.atan2(endY - y, endX - x) * 180) / Math.PI;
}

/** The length of the axis of `wall` in metres. */
function wallLength(wall: WallRecord): number {
  const [start, end] = wall.placement.axis;
  return distance(start!, end!);
}

/** The distance between `a` and `b` in the plan, in metres. */
function distance(a: Point3, b: Point3): number {
  return Math.hypot(b[0] - a[0], b[1] - a[1]);
}

/** Each coordinate of `point` equals that of `expected` to 6 decimals. */
function expectPointCloseTo(point: Point3 | undefined, expected: Point3): void {
  expect(point).toBeDefined();
  point!.forEach((coordinate, index) =>
    expect(coordinate, `coordinate ${index} of ${JSON.stringify(point)}`).toBeCloseTo(expected[index]!, 6),
  );
}

/** Every file of the project folder outside `.git/`, by its path, with its contents. */
function folderContents(): Record<string, string> {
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

/** Runs Git in the project folder, without the user's configuration, and returns what it prints. */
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

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
