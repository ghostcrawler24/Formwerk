/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.1 in the running desktop app (ADR 0001,
 * Seam D), with Shift and Alt as M3.2 changed them after Archicad: new project → a first
 * wall at 45° → while the second wall is drawn, the pointer and the status bar show its
 * length and angle, the direction follows the pointer freely and snaps onto 90° with a guide
 * line only with Shift → typed „3,2 + 0,3“ in the Eingabefeld am Zeiger, Enter: the wall is
 * 3.5 m long → the third wall snaps with Shift onto 45°, parallel to the first → „Messen“
 * between an end of the first and an end of the second wall, where Alt lifts the snap to
 * points, shows distance, angle and Δx/Δy in the tracker and in the status bar, then the
 * sum, without a dimension line (#163) and without an Undo Step; Escape ends it.
 *
 * Outside the app it reads the `object.json` of the walls (the typed length, the direction
 * snapped parallel) and checks that measuring left the project folder as it was: the same
 * files with the same contents, and the same `git status`. Each step fails the test if it
 * does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demos of M1 to M3, everything lives in a temporary folder.
 */

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { step } from "./step";
import { toolButton, type ToolName } from "./shellButtons";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-1";

/** The wall drawn first, at 45°: the third is drawn parallel to it. */
const FIRST_WALL = "wall-001";
/** The wall drawn second, up at 90°, with its length typed. */
const SECOND_WALL = "wall-002";
/** The wall drawn third, parallel to the first. */
const THIRD_WALL = "wall-003";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the demos of M1 to M3), y up in the plan, down on the screen. The first wall goes from
 * (-3 m, -1 m) to (-1 m, 1 m), at 45°, snapping onto nothing.
 */
const FIRST_START = { x: -150, y: 50 };
const FIRST_END = { x: -50, y: -50 };

/**
 * The second wall starts at (0, -1 m). The pointer 3 m above and 0.1 m right of it lies
 * 1.9° beside 90°: without Shift the direction stays at 88.1°, with Shift it snaps onto 90°.
 * The length is typed.
 */
const SECOND_START = { x: 0, y: 50 };
const SECOND_POINTER = { x: 5, y: -100 };
const TYPED_LENGTH = "3,2 + 0,3";
const SECOND_LENGTH = 3.5;

/**
 * The third wall starts at (2 m, -1 m). The pointer 2 m away from it at 47° lies 2° beside
 * the direction of the first wall: without Shift it stays at 47°, with Shift it snaps onto
 * 45°, parallel to the first wall. 45° of the angle list and „parallel zu wall-001“ tie, and
 * the angle list wins, so the guide line says „45°“.
 */
const THIRD_START = { x: 100, y: 50 };
const THIRD_END = { x: 168, y: -23 };

/**
 * The measurement goes from the end of the first wall to the end of the second, each
 * clicked 2 px beside it, which the points snap to (Fang, 10 px); with Alt nothing snaps there.
 */
const MEASURE_START = { x: -48, y: -52 };
const MEASURE_END = { x: 2, y: -123 };

/** The status bar and labels write lengths with 2 decimals, angles with 1 (Projekt-Einstellungen). */
const LENGTH_DECIMALS = 2;
const ANGLE_DECIMALS = 1;

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-1-"));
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

test("the demo of M3.1: length and angle at the pointer and in the status bar, a typed „3,2 + 0,3“ as length, the angle free without Shift and snapped with Shift onto 90° and 45°, Alt without the snap to points, and „Messen“ between two wall ends without an Undo Step and without a change in the project folder", async () => {
  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await expect.poll(tabTitles, { timeout: WAIT_TIMEOUT_MS }).toContain("Grundriss Erdgeschoss");
    await floorPlan().waitForDisplayed();
  });

  await step("the wall tool draws the first wall at 45°", async () => {
    await chooseTool("Wand");
    const plan = await floorPlan();
    await plan.click(FIRST_START);
    await plan.click(FIRST_END);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    await expectWallCount(1);
    expect(directionDegrees(wallRecord(FIRST_WALL))).toBeCloseTo(45, 0);
  });

  await step("while the second wall is drawn, the pointer and the status bar show its length and angle; without Shift the direction follows the pointer freely, without a guide line", async () => {
    const plan = await floorPlan();
    await plan.click(SECOND_START);
    await expectHint(/Endpunkt klicken/);
    await movePointer(plan, SECOND_POINTER);
    await expectGuide(null);
    const live = await expectLive();
    expect(Number(live.angle)).toBeGreaterThan(85);
    expect(Number(live.angle)).toBeLessThan(89.5);
    expect(live.length).toBeCloseTo(3, 1);
  });

  await step("with Shift held, the direction snaps onto 90° with a guide line", async () => {
    const plan = await floorPlan();
    await movePointer(plan, SECOND_POINTER, { hold: Key.Shift });
    await expectGuide("90°");
    const live = await expectLive();
    expect(live.angle).toBe(`${(90).toFixed(ANGLE_DECIMALS)}`);
    expect(live.length).toBeCloseTo(3, 1);
    // Let go before typing; the direction snapped stays until the pointer moves.
    await release(Key.Shift);
  });

  await step("typed „3,2 + 0,3“ opens the Eingabefeld am Zeiger, the Live-Anzeige shows 3.50 m, and Enter creates the wall 3.5 m long at 90°", async () => {
    // The first digit opens the field and is its first character.
    await browser().keys(TYPED_LENGTH.slice(0, 1));
    const field = browser().$('.pointer-input input[aria-label="Länge"]');
    await field.waitForDisplayed();
    await browser().keys(TYPED_LENGTH.slice(1));
    expect(await field.getValue()).toBe(TYPED_LENGTH);
    await expect
      .poll(() => browser().$(".statusbar-live").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(`${SECOND_LENGTH.toFixed(LENGTH_DECIMALS)} m · ${(90).toFixed(ANGLE_DECIMALS)}°`);
    await browser().keys(Key.Enter);
    await expectWallCount(2);
    await field.waitForExist({ reverse: true });

    const [[startX, startY, startZ], end] = wallRecord(SECOND_WALL).placement.axis;
    expectPointCloseTo(end, [startX, startY + SECOND_LENGTH, startZ]);
  });

  await step("the third wall follows the pointer at 47° without Shift, and with Shift snaps onto 45°, parallel to the first", async () => {
    const plan = await floorPlan();
    await plan.click(THIRD_START);
    await movePointer(plan, THIRD_END);
    await expectGuide(null);
    const free = await expectLive();
    expect(Number(free.angle)).toBeCloseTo(47, 0);

    await movePointer(plan, THIRD_END, { hold: Key.Shift });
    // 45° of the angle list ties with „parallel zu wall-001“: the angle list wins.
    await expectGuide("45°");
    const snapped = await expectLive();
    expect(snapped.angle).toBe(`${(45).toFixed(ANGLE_DECIMALS)}`);

    // The click with Shift held sets the end on 45°.
    await clickPointer(plan, THIRD_END);
    await release(Key.Shift);
    await expectWallCount(3);
    const parallel = crossOfDirections(wallRecord(FIRST_WALL), wallRecord(THIRD_WALL));
    expect(Math.abs(parallel), "the sine between the first and the third wall").toBeLessThan(1e-6);
    await expectHistory({ undo: "Wand anlegen", redo: null });
  });

  await step("„Messen“ between the end of the first and the end of the second wall shows distance, angle and Δx/Δy of the segment in the tracker and in the status bar, then its length as the sum, without a dimension line and without an Undo Step", async () => {
    const folderBefore = folderContents();
    const gitBefore = git("status", "--porcelain", "--untracked-files=all");

    await chooseTool("Messen");
    await expectHint("Messen: Anfangspunkt klicken.");
    const plan = await floorPlan();
    // With Alt held, nothing snaps at the end of the first wall.
    await movePointer(plan, MEASURE_START, { hold: Key.Alt });
    await expectSnapLabel(null);
    await release(Key.Alt);
    await movePointer(plan, MEASURE_START);
    await expectSnapLabel("Endpunkt");
    await plan.click(MEASURE_START);
    await expectHint(/^Messen: nächsten Punkt klicken/);
    await movePointer(plan, MEASURE_END);
    await expectSnapLabel("Endpunkt");

    // From the files: the points snapped exactly onto both wall ends.
    const start = wallRecord(FIRST_WALL).placement.axis[1]!;
    const end = wallRecord(SECOND_WALL).placement.axis[1]!;
    const expected = measurementText(start, end);
    await expect
      .poll(() => browser().$(".statusbar-measurement").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(expected);
    // The tracker shows the same values at the pointer, and no dimension line stands.
    const [length, angle, dx, dy] = expected.split(" · ");
    expect(await trackerValue("Länge")).toBe(length!.replace(" m", ""));
    expect(await trackerValue("Winkel")).toBe(angle!.replace("°", ""));
    expect(await trackerValue("Δx")).toBe(dx!.replace("Δx ", ""));
    expect(await trackerValue("Δy")).toBe(dy!.replace("Δy ", ""));
    expect(await browser().$(".viewport-dimension-label").isExisting()).toBe(false);

    // The second click begins the next segment; the first is the sum.
    await plan.click(MEASURE_END);
    const distance = fixed(Math.hypot(end[0] - start[0], end[1] - start[1]), LENGTH_DECIMALS);
    await expect
      .poll(() => browser().$(".statusbar-measurement").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain(`Summe ${distance} m`);
    expect(await browser().$('.pointer-input input[aria-label="Summe"]').getValue()).toBe(distance);
    expect(await browser().$(".viewport-dimension-label").isExisting()).toBe(false);

    // Measuring is no change of the project.
    await expectHistory({ undo: "Wand anlegen", redo: null });
    // Resting on a wall end, the pointer may have kept it in the track, which the first
    // Escape clears before it ends the measurement.
    await browser().keys(Key.Escape);
    await browser().pause(500);
    if (await browser().$(".statusbar-measurement").isExisting()) {
      await browser().keys(Key.Escape);
    }
    await browser().$(".statusbar-measurement").waitForExist({ reverse: true });
    await browser().$(".pointer-input").waitForExist({ reverse: true });
    await expectHint("Messen: Anfangspunkt klicken.");
    await expectHistory({ undo: "Wand anlegen", redo: null });

    // Outside the app: the project folder as before measuring.
    expect(folderContents()).toEqual(folderBefore);
    expect(git("status", "--porcelain", "--untracked-files=all")).toBe(gitBefore);
    expect(
      readRecord<{ counters: Record<string, number> }>("id-counters.json").counters.wall,
    ).toBe(3);
  });

  passed = true;
});

/** The placeholder of the field `name` of the tracker, which shows its live value. */
async function trackerValue(name: string): Promise<string | null> {
  return browser().$(`.pointer-input input[aria-label="${name}"]`).getAttribute("placeholder");
}

/** The window of the app. */
function browser(): WebdriverIO.Browser {
  if (app === undefined) {
    throw new Error("the app is not running");
  }
  return app.browser;
}

/** The titles of the tabs in the middle, from left to right. */
async function tabTitles(): Promise<string[]> {
  return browser().$$("[role=tab]").map((tab) => tab.getText());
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
 * show the same twice (as `pointerPoint` in the demo of M2).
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
 * held since {@link movePointer} goes with the click (Shift on a click sets the point on the
 * snapped direction).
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
 * show the same Live-Anzeige, e.g. „3.50 m · 90.0°“, and returns its length in metres and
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
 * Waits until the guide line of the angle snap shows the hint text `text`, or, for `null`,
 * until there is none.
 */
async function expectGuide(text: string | null): Promise<void> {
  await expectSnapLabel(text);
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
    const button = browser().$(`button=${label}`);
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

/** The sine of the angle between the axes of `a` and `b`: 0 for parallel axes. */
function crossOfDirections(a: WallRecord, b: WallRecord): number {
  const unit = (wall: WallRecord) => {
    const [[x, y], [endX, endY]] = wall.placement.axis;
    const length = Math.hypot(endX - x, endY - y);
    return [(endX - x) / length, (endY - y) / length];
  };
  const [ax, ay] = unit(a);
  const [bx, by] = unit(b);
  return ax! * by! - ay! * bx!;
}

/** Each coordinate of `point` equals that of `expected` to 6 decimals. */
function expectPointCloseTo(point: Point3 | undefined, expected: Point3): void {
  expect(point).toBeDefined();
  point!.forEach((coordinate, index) =>
    expect(coordinate, `coordinate ${index} of ${JSON.stringify(point)}`).toBeCloseTo(expected[index]!, 6),
  );
}

/**
 * The text of a measurement from `start` to `end` as the app writes it in metres: distance,
 * angle counter-clockwise from +x, Δx and Δy, e.g. „1.80 m · 56.3° · Δx 1.00 · Δy 1.50“.
 */
function measurementText(start: Point3, end: Point3): string {
  const dx = end[0] - start[0];
  const dy = end[1] - start[1];
  const angle = ((Math.atan2(dy, dx) * 180) / Math.PI + 360) % 360;
  return [
    `${fixed(Math.hypot(dx, dy), LENGTH_DECIMALS)} m`,
    `${fixed(angle, ANGLE_DECIMALS)}°`,
    `Δx ${fixed(dx, LENGTH_DECIMALS)}`,
    `Δy ${fixed(dy, LENGTH_DECIMALS)}`,
  ].join(" · ");
}

/** `value` with `decimals` decimals, rounded half away from zero as written, as the app does. */
function fixed(value: number, decimals: number): string {
  const rounded = Math.sign(value) * Number(`${Math.round(Number(`${Math.abs(value)}e${decimals}`))}e-${decimals}`);
  return (rounded + 0).toFixed(decimals);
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
