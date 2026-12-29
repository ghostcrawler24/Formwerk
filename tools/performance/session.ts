/**
 * One run of the app for the measuring script (#493), as a process of its own, so that
 * `measure.ts` can end it with everything it started and catch what the app writes to stderr.
 * Opens the project copy through the start screen, shows the tab 3D and draws a wall, driven
 * like the end-to-end tests (`app/e2e/desktopApp.ts`), and sends what the webview measured to
 * its parent as soon as a phase is shown and again at its end.
 */

import { readdirSync } from "node:fs";
import path from "node:path";

import { startDesktopApp, type DesktopApp } from "../../app/e2e/desktopApp.ts";
import { toolButton } from "../../app/e2e/shellButtons.ts";
import { PROFILE_MEASURES, type ProfileMeasure } from "../../app/src/profile.ts";
import { FENCE_COMMAND, type MeasuredPhase } from "./table.ts";

/** What the script needs to run the app once. */
export interface SessionInput {
  readonly projectFolder: string;
  readonly userDataFolder: string;
  readonly webviewDataFolder: string;
  /** Without drawing a wall. */
  readonly openOnly: boolean;
}

export type PhaseName = "open" | "model" | "change";

/** What a session tells its parent; it goes on after `started` once the parent answers. */
export type SessionMessage =
  | { readonly kind: "started" }
  | { readonly kind: "begins"; readonly phase: PhaseName }
  | { readonly kind: "measured"; readonly phase: PhaseName; readonly result: MeasuredPhase }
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
        send({ kind: "measured", phase, result });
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
    if (entries.some(({ name, startTime }) => name === scene && startTime >= from)) {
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
