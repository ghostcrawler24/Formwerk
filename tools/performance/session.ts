/**
 * One run of the app for the measuring script (#493), as a process of its own, so that
 * `measure.ts` can end it with everything it started and catch what the app writes to stderr.
 * Opens the project copy through the start screen, shows the tab 3D, draws a wall, takes it
 * back and moves the wall of `wall.ts` {@link MOVES} times, each with Rückgängig after it, driven
 * like the end-to-end tests (`app/e2e/desktopApp.ts`), and sends what the webview measured to
 * its parent as soon as a phase is shown and again at its end.
 */

import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

import { startDesktopApp, type DesktopApp } from "../../app/e2e/desktopApp.ts";
import { toolButton } from "../../app/e2e/shellButtons.ts";
import { PROFILE_MEASURES, type ProfileMeasure } from "../../app/src/profile.ts";
import { FENCE_COMMAND, MOVES, type MeasuredPhase } from "./table.ts";
import { projectRecords, wallToMove, type WallToMove } from "./wall.ts";

/** What the script needs to run the app once. */
export interface SessionInput {
  readonly projectFolder: string;
  readonly userDataFolder: string;
  readonly webviewDataFolder: string;
  /** Without drawing and moving a wall. */
  readonly openOnly: boolean;
}

export type PhaseName = "open" | "model" | "change" | "move";


/** What a session tells its parent; it goes on after `started` once the parent answers. */
export type SessionMessage =
  | { readonly kind: "started" }
  | { readonly kind: "begins"; readonly phase: PhaseName }
  | {
      readonly kind: "measured";
      readonly phase: PhaseName;
      readonly result: MeasuredPhase;
      /** Which move of the phase `move`, from 0. */
      readonly move?: number;
    }
  /** Something the script did besides, which the table names. */
  | { readonly kind: "note"; readonly text: string }
  | { readonly kind: "failed"; readonly reason: string };

/** How often the script asks the webview whether a phase has come to its end. */
const POLL_MS = 500;

/** The errors of WebDriver after which no further answer comes. */
const APP_ENDED =
  /invalid session|no such window|disconnected|not connected|crash|not reachable|ECONNREFUSED|ECONNRESET|socket hang up/i;

/**
 * The dialogs the app may show by itself after opening a project, by their titles, with the
 * button that closes them without a change to the project.
 */
const KNOWN_DIALOGS: Readonly<Record<string, string>> = {
  // The question of the ID migration (#465), for a branch from before the ID system with
  // Working Changes; the branch then stays in the old format.
  "Du hast Änderungen, die nicht committet sind": "Abbrechen",
};

/** The state of the watching in the webview, on `window`. */
interface Watched {
  __formwerkMeasuring?: { from: number; shownAt: number | null; quietAt: number | null };
}

async function main(input: SessionInput): Promise<void> {
  let app: DesktopApp | undefined;
  try {
    app = await startDesktopApp({
      pickedFolder: input.projectFolder,
      userDataFolder: input.userDataFolder,
      webviewDataFolder: input.webviewDataFolder,
    });
    const browser = app.browser;
    const open = browser.$("button=Projekt öffnen");
    await open.waitForEnabled();
    const go = new Promise((resolve) => process.once("message", resolve));
    send({ kind: "started" });
    await go;

    const inPlan = { receives: true, scene: PROFILE_MEASURES.setScenePlan };
    await measurePhase(browser, "open", inPlan, () => open.click());
    await closeDialog(browser);
    const inModel = { receives: false, scene: PROFILE_MEASURES.setSceneModel };
    await measurePhase(browser, "model", inModel, () =>
      browser.$("button.shell-tab*=3D").click(),
    );
    if (input.openOnly) {
      return;
    }
    await browser.$("button.shell-tab*=Erdgeschoss").click();
    const plan = browser.$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
    await plan.waitForDisplayed();
    await toolButton(browser, "Wand").click();
    const before = wallCount(input.projectFolder);
    await measurePhase(browser, "change", inPlan, async () => {
      await plan.click({ x: -30, y: -20 });
      await plan.click({ x: 30, y: 20 });
    });
    if (wallCount(input.projectFolder) !== before + 1) {
      throw new Error("die Wand wurde nicht angelegt");
    }
    await measureMoves(browser, await plan.getElement(), input.projectFolder);
  } catch (error) {
    // The whole error goes to the raw log, the table has only the reason.
    console.error(error);
    send({ kind: "failed", reason: reasonOf(error) });
  } finally {
    await app?.close().catch(() => undefined);
    process.disconnect();
  }
}

/**
 * Runs `act` and waits until the webview has drawn the scene that follows and the core has
 * answered every command; there is no limit here, the parent has one.
 */
async function measurePhase(
  browser: WebdriverIO.Browser,
  phase: PhaseName,
  expected: { receives: boolean; scene: ProfileMeasure },
  act: () => Promise<void>,
  move?: number,
): Promise<void> {
  send({ kind: "begins", phase });
  const shownBefore = await toastText(browser);
  const receive = expected.receives ? PROFILE_MEASURES.receiveState : null;
  await browser.execute(watch, receive, expected.scene, FENCE_COMMAND);
  await act();
  let shown = false;
  for (;;) {
    await new Promise((resolve) => setTimeout(resolve, POLL_MS));
    try {
      const result = await browser.execute(watchedPhase);
      if (result.quietAt !== null || (result.shownAt !== null && !shown)) {
        // Already once it is shown: the limit may come while the core still works.
        shown = true;
        send({ kind: "measured", phase, result, move });
      }
      if (result.quietAt !== null) {
        return;
      }
      const toast = await toastText(browser);
      if (result.shownAt === null && toast !== null && toast !== shownBefore) {
        throw new AppMessage(toast);
      }
    } catch (error) {
      // While the webview is busy, a request can run into the timeout of the driver.
      if (error instanceof AppMessage || APP_ENDED.test(String(error))) {
        throw error;
      }
    }
  }
}

/** The keys of WebDriver; `webdriverio` is not found from this folder. */
const KEY = { control: "\uE009", enter: "\uE007", tab: "\uE004", escape: "\uE00C" };

/** The scale at which a wall can be clicked beside its axis. */
const CLOSE_PIXELS_PER_METRE = 80;
/** By how much one notch of the wheel zooms, as a power of e (`Gestures.ts`). */
const WHEEL_ZOOM = 0.18;
const WHEEL_DELTA = 120;

/**
 * Takes the drawn wall back, so that the project is that of the source again, zooms to the wall
 * of `wall.ts` and moves it {@link MOVES} times, each measured from Enter in the fields until
 * the frame; Rückgängig in between gives the wall its connections again.
 */
async function measureMoves(
  browser: WebdriverIO.Browser,
  plan: WebdriverIO.Element,
  projectFolder: string,
): Promise<void> {
  send({ kind: "begins", phase: "move" });
  // The first Escape ends the chain of the wall tool.
  await browser.keys(KEY.escape);
  await undo(browser);
  const wall = wallToMove(projectRecords(projectFolder));
  if (wall === null) {
    throw new Error("keine Wand zum Verschieben (gerade, im Erdgeschoss, unter einer Decke)");
  }
  send({ kind: "note", text: `verschoben wurde ${wall.id}` });
  await toolButton(browser, "Auswahl").click();
  await zoomTo(browser, plan, wall.points[0]!);
  const file = path.join(projectFolder, "objects", wall.id, "object.json");
  const before = readFileSync(file, "utf8");
  for (let move = 0; move < MOVES; move += 1) {
    await startMove(browser, plan, wall);
    const moving = { receives: true, scene: PROFILE_MEASURES.commandToFrame };
    await measurePhase(browser, "move", moving, () => browser.keys(KEY.enter), move);
    if (readFileSync(file, "utf8") === before) {
      throw new Error("die Wand wurde nicht verschoben");
    }
    await undo(browser);
    if (readFileSync(file, "utf8") !== before) {
      throw new Error("Rückgängig hat die Wand nicht zurückgestellt");
    }
  }
}

/** Strg+Z, until the frame with the state before and the answers of all that follows. */
async function undo(browser: WebdriverIO.Browser): Promise<void> {
  await browser.execute(watch, PROFILE_MEASURES.receiveState, PROFILE_MEASURES.commandToFrame, FENCE_COMMAND);
  await browser.keys([KEY.control, "z"]);
  await browser.waitUntil(
    async () => (await browser.execute(watchedPhase)).quietAt !== null,
    { timeout: 600_000, interval: POLL_MS, timeoutMsg: "Rückgängig kommt nicht an sein Ende" },
  );
}

/** Selects `wall` and moves it up to the last Enter: its distance and angle typed. */
async function startMove(
  browser: WebdriverIO.Browser,
  plan: WebdriverIO.Element,
  wall: WallToMove,
): Promise<void> {
  // The first Escape drops what the pointer kept for the track lines, the second the selection.
  await browser.keys(KEY.escape);
  await browser.keys(KEY.escape);
  const hint = browser.$(".statusbar-hint");
  const frame = await readFrame(browser, plan);
  let at: { x: number; y: number } | undefined;
  for (const [x, y] of wall.points) {
    const offset = pixels(frame, [x, y]);
    await plan.click(offset);
    const selected = await browser
      .waitUntil(async () => (await hint.getText()) === wall.id, { timeout: 3_000 })
      .then(() => true, () => false);
    if (selected) {
      at = offset;
      break;
    }
    await browser.keys(KEY.escape);
  }
  if (at === undefined) {
    throw new Error(`${wall.id} lässt sich im Grundriss nicht anklicken`);
  }
  // The infobox comes a moment later and moves the plan down with it.
  await browser.$('[role="group"][aria-label="Infobox"]').waitForDisplayed();
  await plan.click(at);
  await browser.waitUntil(async () => (await hint.getText()).startsWith("Zielpunkt klicken"), {
    timeoutMsg: "das Verschieben beginnt nicht",
  });
  await movePointer(browser, plan, { x: at.x + 40, y: at.y });
  // The first digit opens the fields „Länge“ and „Winkel“ at the pointer.
  await browser.keys(wall.distance);
  await browser.keys(KEY.tab);
  await browser.keys(wall.angle);
}

/** Turns the wheel over `point` until the plan shows it close, and waits until it is built. */
async function zoomTo(
  browser: WebdriverIO.Browser,
  plan: WebdriverIO.Element,
  point: readonly [number, number],
): Promise<void> {
  const frame = await readFrame(browser, plan);
  const events = Math.ceil(Math.log(CLOSE_PIXELS_PER_METRE / frame.pixelsPerMetre) / WHEEL_ZOOM);
  if (events <= 0) {
    return;
  }
  const offset = pixels(frame, point);
  const wheel = browser.action("wheel");
  for (let event = 0; event < events; event += 1) {
    wheel.scroll({ origin: plan, ...offset, deltaX: 0, deltaY: -WHEEL_DELTA, duration: 0 });
  }
  await wheel.perform();
  // The plan is built anew shortly after the last event.
  await new Promise((resolve) => setTimeout(resolve, 2_000));
}

/** What the plan shows: the point in its middle, in metres, and its scale. */
interface PlanFrame {
  readonly x: number;
  readonly y: number;
  readonly pixelsPerMetre: number;
}

/** Where `point` (metres) lies in a plan that shows `frame`, in px from its middle. */
function pixels(frame: PlanFrame, [x, y]: readonly [number, number]): { x: number; y: number } {
  return {
    x: Math.round((x - frame.x) * frame.pixelsPerMetre),
    y: Math.round((frame.y - y) * frame.pixelsPerMetre),
  };
}

/** From the coordinates in the status bar at two places of `plan` (as `e2e/support.ts`). */
async function readFrame(
  browser: WebdriverIO.Browser,
  plan: WebdriverIO.Element,
): Promise<PlanFrame> {
  const coordinates = async (offset: { x: number; y: number }) => {
    const text = await movePointer(browser, plan, offset);
    const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
    if (match === null) {
      throw new Error(`die Statusleiste zeigt keine Koordinaten, sondern „${text}“`);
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

/** Moves the pointer to `offset` in `plan` and returns the coordinates once they rest. */
async function movePointer(
  browser: WebdriverIO.Browser,
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
): Promise<string> {
  const coordinates = browser.$(".statusbar-coordinates");
  const before = await coordinates.getText();
  // One pixel aside first, so that the status bar changes even at the same place.
  await browser
    .action("pointer")
    .move({ origin: plan, x: offset.x + 1, y: offset.y })
    .pause(50)
    .move({ origin: plan, x: offset.x, y: offset.y })
    .perform();
  let last = before;
  let reads = 0;
  await browser.waitUntil(
    async () => {
      const text = await coordinates.getText();
      reads += 1;
      const settled = text === last && (text !== before || reads > 2);
      last = text;
      return settled;
    },
    { interval: 100, timeoutMsg: "die Statusleiste zeigt nicht, wo der Zeiger ist" },
  );
  return last;
}

/** Closes the dialog the app shows, if it is a known one; fails with its title otherwise. */
async function closeDialog(browser: WebdriverIO.Browser): Promise<void> {
  const title = await browser.execute(
    () => document.querySelector("dialog[open] .dialog-title")?.textContent ?? null,
  );
  if (title === null) {
    return;
  }
  const button = KNOWN_DIALOGS[title];
  if (button === undefined) {
    throw new Error(`Unbekannter Dialog „${title}“`);
  }
  const dialog = browser.$("dialog[open]");
  await dialog.$(`button=${button}`).click();
  await dialog.waitForExist({ reverse: true });
  send({ kind: "note", text: `Dialog „${title}“ nach dem Öffnen mit „${button}“ geschlossen` });
}

/** The app says with a toast that it did not do what the script asked for. */
class AppMessage extends Error {}

function toastText(browser: WebdriverIO.Browser): Promise<string | null> {
  return browser.execute(() => document.querySelector(".toast")?.textContent ?? null);
}

/**
 * In the webview: notes when the first frame after the measure `scene` (and, unless it is
 * `null`, after the measure `receive` of the state of the project) is drawn, and then when the
 * core has answered `fence`. The core works its commands off one after the other, so by then it
 * has answered those of the UI too; a second time after a pause, for those that follow on an
 * answer.
 */
function watch(receive: string | null, scene: string, fence: string): void {
  const measuring = { from: performance.now(), shownAt: null, quietAt: null } as NonNullable<
    Watched["__formwerkMeasuring"]
  >;
  (window as Watched).__formwerkMeasuring = measuring;
  const invoke = () =>
    (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> } }
    ).__TAURI_INTERNALS__.invoke(fence);
  const pause = () => new Promise((resolve) => setTimeout(resolve, 300));
  const settle = async () => {
    measuring.shownAt = performance.now();
    await invoke();
    await pause();
    await invoke();
    measuring.quietAt = performance.now();
  };
  const frame = () => {
    const entries = performance
      .getEntriesByType("measure")
      .filter(({ startTime }) => startTime >= measuring.from);
    const received = entries.find(({ name }) => name === receive);
    const from = receive === null ? 0 : received ? received.startTime + received.duration : Infinity;
    // By its end: the way from a command to its frame starts before the answer.
    if (entries.some(({ name, startTime, duration }) => name === scene && startTime + duration >= from)) {
      // A task after this frame: by then all its callbacks have run.
      setTimeout(() => void settle(), 0);
    } else {
      requestAnimationFrame(frame);
    }
  };
  requestAnimationFrame(frame);
}

/** In the webview: what {@link watch} has seen so far. */
function watchedPhase(): MeasuredPhase {
  const { from, shownAt, quietAt } = (window as Watched).__formwerkMeasuring!;
  const measures = (performance.getEntriesByType("measure") as PerformanceMeasure[])
    .filter(({ startTime }) => startTime >= from)
    .map(({ name, startTime, duration, detail }) => ({
      name,
      command: (detail as { command?: string } | null)?.command,
      start: startTime,
      ms: duration,
    }));
  return { measures, shownAt, quietAt };
}

function wallCount(projectFolder: string): number {
  return readdirSync(path.join(projectFolder, "objects")).filter((name) => name.startsWith("wall-"))
    .length;
}

function reasonOf(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error);
  if (error instanceof AppMessage) {
    return `Meldung der App: ${message}`;
  }
  return APP_ENDED.test(message) ? "App beendet oder abgestürzt" : message;
}

function send(message: SessionMessage): void {
  process.send?.(message);
}

await main(JSON.parse(process.argv[2] ?? "") as SessionInput);
