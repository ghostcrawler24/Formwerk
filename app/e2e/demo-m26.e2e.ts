/**
 * End-to-end test of the „Fertig, wenn“ demo of M26 in the running desktop app (ADR 0001,
 * Seam D, #509): the app stays usable with a project of 1000 components. The generator (#492)
 * writes the project, the test gives it a first commit →
 *
 * 1. „Projekt öffnen“ with a double click, and once more while it loads: the bar counts „n / 1000
 *    Bauteile“ up to the end (#502), the project is opened once.
 * 2. meanwhile the window reacts (#501): it is maximised and restored before the bar is through.
 *    The start screen has no menu; that one is opened in step 5.
 * 3. the wheel over one of the houses: the camera follows at once, and nothing of the storey is
 *    built or written anew for it (#660).
 * 4. a partition wall moved by 1 m, Strg+Z sent before the answer to it: they take effect in this
 *    order, also Wiederholen, Rückgängig, Wiederholen in one go; the history and the files on disk
 *    follow.
 * 5. „Neuer Branch…“ and the switch back to `main` show the bar with their text (#503). The menu
 *    „Projekt“ opens during the switch, with what would change the project greyed out, like „Commit“
 *    in the panel „Git“; afterwards everything can be used again.
 *
 * What passes too fast to be read from outside, e.g. the bar, a recorder in the window notes from
 * before the click on ({@link startRecorder}). The time of a command comes from the measures the
 * app leaves itself (`formwerk-profile:receive-state`, #491). There is none for the frames of the
 * floor plan, so the recorder watches what its renderer hands to WebGL and copies into the view. What
 * was built for them the view counts itself (`DrawCount`), in an app with `FORMWERK_PROFILE=1`.
 *
 * The demo waits for states, never for a time, so it holds on a busy computer too. It leaves
 * pictures in `target/demo-m26/`.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, the project lives in a temporary folder.
 */

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import type { DrawCounts } from "../src/viewport/DrawCount";
import { cargoTarget, startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseLeftTab, menuButton, panelSwitch, titleBar, toolButton } from "./shellButtons";
import { step } from "./step";
import {
  axisOf,
  bindDemo,
  browser,
  expectCurrentBranch,
  expectHint,
  expectHistory,
  git,
  gitPanel,
  modelCommit,
  movePointer,
  type PlanFrame,
  readFrame,
  selectAt,
  wallFile,
} from "./support";

/** How many components the project has, and the name the generator gives it. */
const COMPONENTS = 1000;
const PROJECT_NAME = `Generiert ${COMPONENTS}`;

/** How long an action with the whole project may take on a busy computer, e.g. the opening. */
const LONG_TIMEOUT_MS = 300_000;

/** The author of the Model Commits, set in the project's repository as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m26/", import.meta.url));

const MAIN = "main";
const VARIANT = "umbau";

/**
 * The partition wall across the first house of the generator, 0.15 m thick: `body` lies on it
 * beside the axis, off its doors and the hotspots at its ends and middle.
 */
const PARTITION = { id: "wall-005", body: [6.05, 4.7] } as const;
const DRAWN_AXIS = [
  [6, 0],
  [6, 8],
];
const MOVED_AXIS = [
  [7, 0],
  [7, 8],
];

/** The zoom at which the partition wall can be clicked beside its axis. */
const CLOSE_PIXELS_PER_METRE = 80;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m26-"));
  projectFolder = path.join(temporary, "Siedlung");
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
  generateProject();
  // The counter of the floor plan is there with it.
  process.env.FORMWERK_PROFILE = "1";
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
  });
}, LONG_TIMEOUT_MS);

afterAll(async () => {
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

/** The entries of „Projekt“ that stay greyed out while the tab shown is no Saved View (#581). */
const WITHOUT_SAVED_VIEW = ["Saved View speichern", "Saved View zurücksetzen"] as const;

test("the demo of M26: a project of 1000 components opens with a bar while the window stays usable, zooming builds nothing of the plan, Verschieben and Rückgängig keep their order, and a branch switch shows its bar", async () => {
  await step(`1. „Projekt öffnen“ clicked three times: the bar counts to ${COMPONENTS} Bauteile, 2. meanwhile the window is maximised and restored; the project is opened once`, async () => {
    const open = await browser().$("button=Projekt öffnen").getElement();
    await open.waitForEnabled();
    await startRecorder();
    await browser()
      .action("pointer")
      .move({ origin: open })
      .down()
      .up()
      .down()
      .up()
      .perform();
    await waitForShown(({ bar }) => bar !== null && bar.value !== null && bar.value > 0, "the bar with a count");
    await browser().action("pointer").move({ origin: open }).down().up().perform();
    expect(await open.isEnabled()).toBe(false);

    await windowButton("Maximieren").click();
    await windowButton("Wiederherstellen").waitForDisplayed();
    await savePicture("1-oeffnen");
    await windowButton("Wiederherstellen").click();
    await windowButton("Maximieren").waitForDisplayed();

    const [opening] = await answersOf("openProject", 1);
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await backendIdle();
    expect(await answersOf("openProject", 1)).toHaveLength(1);

    const shown = await recorded();
    expectBar(shown, "Projekt wird geöffnet");
    const maximized = shown.find((entry) => entry.maximized)!;
    const restored = shown.find((entry) => entry.at > maximized.at && !entry.maximized)!;
    for (const { bar } of [maximized, restored]) {
      expect(bar?.value, "the bar while the window changes").toBeLessThan(COMPONENTS);
    }
    console.log(`  opened in ${seconds(opening)}`);
  });

  await step("3. the wheel over a house: the camera follows at once, up to the last event, and nothing of the storey is built anew", async () => {
    // The right panel makes room for the plan.
    await panelSwitch(browser(), "Rechtes Panel").click();
    await browser().$("aside.shell-right").waitForDisplayed({ reverse: true });
    const plan = await mainPlan();
    await savePicture("3a-uebersicht");
    const { wheel, frames } = await zoomIn(plan);
    const { storey } = (await drawCounts(plan)).sources;
    expect(storey, "what zooming builds and writes of the storey").toMatchObject({
      built: 0,
      written: 0,
      painted: 0,
    });
    expect(storey.calls).toBeGreaterThan(0);
    // The camera goes closer with every frame, not only with the last.
    const followed = frames.filter(({ camera }) => camera !== null);
    expect(followed.length, "the frames with the camera moved").toBeGreaterThanOrEqual(3);
    expect(followed[0].at, "the first of them").toBeLessThan(wheel.at(-1)!);
    const scales = followed.map(({ camera }) => camera!);
    expect(scales).toEqual([...scales].sort((a, b) => a - b));
    await savePicture("3b-herangezoomt");
    console.log(`  ${wheel.length} events, the camera in ${followed.length} frames, nothing built`);
  });

  await step(`4. ${PARTITION.id} moved by 1 m and Strg+Z before the answer: it stands at its old place, Wiederholen is next, the files are those of the commit`, async () => {
    const plan = await mainPlan();
    const file = wallFile(PARTITION.id);
    await expectHistory({ undo: null, redo: null });
    await startMove(plan);
    await startRecorder();
    // Enter ends the move, in the same breath Strg+Z.
    await browser()
      .action("key")
      .down(Key.Enter)
      .up(Key.Enter)
      .down(Key.Ctrl)
      .down("z")
      .up("z")
      .up(Key.Ctrl)
      .perform();
    const [undone] = await answersOf("undo", 1);
    const [moved] = await answersOf("moveObjects", 1);
    expect(undone.start, "Rückgängig sent while the move is on its way").toBeLessThan(moved.end);
    expect(undone.end).toBeGreaterThanOrEqual(moved.end);
    await expectHistory({ undo: null, redo: "Verschieben" });
    expect(axisOf(PARTITION.id)).toEqual(DRAWN_AXIS);
    expect(wallFile(PARTITION.id)).toBe(file);
    expect(git("status", "--porcelain")).toBe("");
    console.log(`  moved in ${seconds(moved)}, taken back after ${seconds(undone)}`);
  });

  await step("Wiederholen, Rückgängig, Wiederholen in one go: the wall stands 1 m further, in the plan and on disk", async () => {
    await startRecorder();
    await browser()
      .action("key")
      .down(Key.Ctrl)
      .down(Key.Shift)
      .down("z")
      .up("z")
      .up(Key.Shift)
      .down("z")
      .up("z")
      .down(Key.Shift)
      .down("z")
      .up("z")
      .up(Key.Shift)
      .up(Key.Ctrl)
      .perform();
    const redone = await answersOf("redo", 2);
    const [undone] = await answersOf("undo", 1);
    expect(undone.start, "all sent before the first answer").toBeLessThan(redone[0].end);
    expect(redone[1].start, "all sent before the first answer").toBeLessThan(redone[0].end);
    expect(redone[0].end).toBeLessThanOrEqual(undone.end);
    expect(undone.end).toBeLessThanOrEqual(redone[1].end);
    await expectHistory({ undo: "Verschieben", redo: null });
    expect(axisOf(PARTITION.id)).toEqual(MOVED_AXIS);
    // Moved away, it lets go of the two walls it butted against.
    expect(git("status", "--porcelain").trimEnd().split("\n")).toEqual(
      ["wall-001", "wall-003", PARTITION.id].map((id) => ` M objects/${id}/object.json`),
    );
    await savePicture("4-verschoben");
  });

  await step(`5. „Neuer Branch…“ ${VARIANT} with its bar; a Model Commit there`, async () => {
    await chooseLeftTab(browser(), "Git");
    await gitPanel().$('button[aria-label="Neuer Branch…"]').click();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    // The field „Name“; „Kürzel“ under it takes the Branch Code the core suggests (#455).
    await dialog.$$("input")[0].setValue(VARIANT);
    const create = dialog.$("button=Anlegen");
    await create.waitForEnabled({ timeout: LONG_TIMEOUT_MS });
    await startRecorder();
    await create.click();
    await dialog.waitForExist({ reverse: true, timeout: LONG_TIMEOUT_MS });
    await expectCurrentBranch(VARIANT, LONG_TIMEOUT_MS);
    expectBar(await recorded(), "Branch wird angelegt");
    expect(axisOf(PARTITION.id)).toEqual(MOVED_AXIS);
    await modelCommit("Trennwand versetzt", { timeout: LONG_TIMEOUT_MS });
  });

  await step(`back to ${MAIN} with the menu „Projekt“ opened during the switch: the bar counts, what changes the project is greyed out, and afterwards all can be used again`, async () => {
    await gitPanel().$("button.git-branch-button").click();
    const option = await gitPanel()
      .$('ul[role="listbox"][aria-label="Branches"]')
      .$(`li.git-branch-option*=${MAIN}`)
      .getElement();
    await option.waitForDisplayed();
    const menu = await menuButton(browser(), "Projekt").getElement();
    await startRecorder();
    // Both clicks in one command, so the second one comes at once.
    await browser()
      .action("pointer")
      .move({ origin: option })
      .down()
      .up()
      .move({ origin: menu })
      .down()
      .up()
      .perform();
    await browser().waitUntil(async () => (await recorded()).some(({ bar }) => bar !== null), {
      timeout: LONG_TIMEOUT_MS,
      interval: 100,
      timeoutMsg: "the bar of the switch does not come",
    });
    await savePicture("5-wechsel-auf-main");
    const [switched] = await answersOf("switchBranch", 1);
    await expectCurrentBranch(MAIN, LONG_TIMEOUT_MS);
    await waitForShown(
      ({ bar, menu }) => bar === null && menu?.locked.join() === WITHOUT_SAVED_VIEW.join(),
      "the menu free again",
    );
    const shown = await recorded();
    expectBar(shown, "Branch wird gewechselt");
    const opened = shown.find((entry) => entry.menu !== null)!;
    expect(opened.menu?.label).toBe("Projekt");
    expect(opened.at, "the menu opens during the switch").toBeLessThan(switched.end);
    // The bar comes a moment before the entries are greyed out.
    const together = shown.flatMap(({ bar, menu }) => (bar !== null && menu !== null ? [menu.locked] : []));
    expect(together.at(-1), "greyed out while the bar counts").toContain("Geschosse");
    expect(shown.filter(({ bar }) => bar !== null).at(-1)?.commitLocked, "„Commit“ greyed out").toBe(
      "Gerade wird der Branch gewechselt. Änderungen sind danach wieder möglich.",
    );
    expect(shown.at(-1)?.commitLocked).toBeNull();
    const projectMenu = browser().$('[role="menu"][aria-label="Projekt"]');
    await projectMenu.$("button=Geschosse").waitForEnabled();
    const opacityOf = async (entry: string) =>
      (await projectMenu.$(`button=${entry}`).getCSSProperty("opacity")).value;
    expect(await opacityOf("Geschosse")).toBe(1);
    expect(await opacityOf(WITHOUT_SAVED_VIEW[0]), "a greyed out entry looks so").toBeLessThan(1);
    await menuButton(browser(), "Projekt").click();
    await browser().$('[role="menu"]').waitForExist({ reverse: true });
    expect(axisOf(PARTITION.id)).toEqual(DRAWN_AXIS);
    expect(git("status", "--porcelain")).toBe("");
    console.log(`  switched in ${seconds(switched)}`);
  });

  await step(`on ${MAIN} the partition wall stands at its old place and can be moved again`, async () => {
    expect(await toolButton(browser(), "Wand").getAttribute("aria-disabled")).toBeNull();
    // The first Escape drops what the pointer kept for the track lines, the second the selection.
    await browser().keys(Key.Escape);
    await browser().keys(Key.Escape);
    await startMove(await mainPlan());
    await startRecorder();
    await browser().keys(Key.Enter);
    await answersOf("moveObjects", 1);
    await expectHistory({ undo: "Verschieben", redo: null });
    expect(axisOf(PARTITION.id)).toEqual(MOVED_AXIS);
  });

  passed = true;
}, 900_000);

/** What the recorder saw of the window from `at` on (`performance.now()`), until the next one. */
interface Shown {
  readonly at: number;
  /** The bar of a long action; without a number `value` and `total` are `null`. */
  readonly bar: {
    readonly label: string;
    readonly text: string;
    readonly value: number | null;
    readonly total: number | null;
    /** Where it lies in the window, in px. */
    readonly box: { readonly x: number; readonly y: number; readonly width: number; readonly height: number };
    /** Whether it can be seen there: nothing lies over its middle or its ends. */
    readonly visible: boolean;
  } | null;
  /** The open menu of the title bar, with its entries greyed out. */
  readonly menu: { readonly label: string; readonly locked: readonly string[] } | null;
  /** Why „Commit“ in the panel „Git“ is greyed out; `null` if it is not, or not shown. */
  readonly commitLocked: string | null;
  readonly maximized: boolean;
}

/** One picture of the floor plan, copied from the canvas of the shared renderer (#665). */
interface Frame {
  readonly at: number;
  /** The scale of the camera, up to a factor; `null` if it is that of the frame before. */
  readonly camera: number | null;
}

/** The recorder in the window. */
interface Recorder {
  /** When it started. */
  readonly from: number;
  readonly shown: Shown[];
  /** When an event of the wheel came. */
  readonly wheel: number[];
  readonly frames: Frame[];
}

/**
 * Starts the recorder in the window, or starts it anew: from now on it notes every change of the
 * bar, of the open menu and of the window button, every event of the wheel and every picture of
 * the floor plan. It only watches; the app does not know of it.
 */
async function startRecorder(): Promise<void> {
  await browser().execute(() => {
    interface Watched {
      recorder?: Recorder;
    }
    const watched = window as Watched;
    const running = watched.recorder !== undefined;
    const from = performance.now();
    watched.recorder = { from, shown: [], wheel: [], frames: [] };
    if (running) {
      return;
    }
    // Whether nothing lies over `element`. A click passes through the floating bar, and so would
    // `elementFromPoint`; for the look that is off.
    const isVisible = (element: HTMLElement) => {
      const { left, right, top, bottom } = element.getBoundingClientRect();
      element.style.pointerEvents = "auto";
      const visible =
        element.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
        [left + 4, (left + right) / 2, right - 4].every((x) =>
          element.contains(document.elementFromPoint(x, (top + bottom) / 2)),
        );
      element.style.removeProperty("pointer-events");
      return visible;
    };
    const note = (_: unknown, observer: MutationObserver) => {
      const { shown } = watched.recorder!;
      const bar = document.querySelector('[role="progressbar"]');
      const whole = bar?.closest<HTMLElement>(".action-progress") ?? null;
      const box = whole?.getBoundingClientRect();
      const number = (name: string) => {
        const value = bar?.getAttribute(name) ?? null;
        return value === null ? null : Number(value);
      };
      const menu = document.querySelector('.topbar-menus [role="menu"]');
      const now = {
        bar:
          bar === null || whole === null || box === undefined
            ? null
            : {
                label: bar.getAttribute("aria-label") ?? "",
                text: bar.parentElement?.querySelector(".action-progress-count")?.textContent ?? "",
                value: number("aria-valuenow"),
                total: number("aria-valuemax"),
                box: {
                  x: Math.round(box.x),
                  y: Math.round(box.y),
                  width: Math.round(box.width),
                  height: Math.round(box.height),
                },
                visible: isVisible(whole),
              },
        menu:
          menu === null
            ? null
            : {
                label: menu.getAttribute("aria-label") ?? "",
                locked: Array.from(menu.querySelectorAll("button:disabled"), (entry) => entry.textContent ?? ""),
              },
        commitLocked:
          document.querySelector<HTMLElement>('.git-commit-button[aria-disabled="true"]')?.title ?? null,
        maximized: document.querySelector('.titlebar button[aria-label="Wiederherstellen"]') !== null,
      };
      // The look at the bar is no change of the window.
      observer.takeRecords();
      const { at: _at, ...before } = shown.at(-1) ?? { at: 0 };
      if (JSON.stringify(before) !== JSON.stringify(now)) {
        shown.push({ ...now, at: performance.now() });
      }
    };
    new MutationObserver(note).observe(document.documentElement, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    });
    window.addEventListener("wheel", () => watched.recorder!.wheel.push(performance.now()), {
      capture: true,
      passive: true,
    });

    // One renderer draws all floor plans on a canvas outside the document, each then copied at once
    // into the canvas of its view (#665). The 3D view draws on a canvas in the document.
    const isShared = (canvas: unknown) => canvas instanceof HTMLCanvasElement && !canvas.isConnected;
    let camera = 0;
    let cameraBefore = 0;
    const { uniformMatrix4fv } = WebGL2RenderingContext.prototype;
    WebGL2RenderingContext.prototype.uniformMatrix4fv = function (
      this: WebGL2RenderingContext,
      ...input: unknown[]
    ) {
      const matrix = input[2] as ArrayLike<number>;
      // The projection of the camera is the only matrix here that scales.
      if (matrix[0] !== 1 && isShared(this.canvas)) {
        camera = matrix[0];
      }
      return (uniformMatrix4fv as (...input: unknown[]) => void).apply(this, input);
    } as typeof uniformMatrix4fv;
    const { drawImage } = CanvasRenderingContext2D.prototype;
    CanvasRenderingContext2D.prototype.drawImage = function (
      this: CanvasRenderingContext2D,
      ...input: unknown[]
    ) {
      if (isShared(input[0]) && this.canvas.closest('[role="img"][aria-label^="Grundriss"]') !== null) {
        const moved = camera !== cameraBefore;
        cameraBefore = camera;
        watched.recorder!.frames.push({ at: performance.now(), camera: moved ? camera : null });
      }
      return (drawImage as (...input: unknown[]) => void).apply(this, input);
    } as typeof drawImage;
  });
}

/** What the recorder noted since its last start. */
async function recording(): Promise<Recorder> {
  return browser().execute(() => (window as unknown as { recorder: Recorder }).recorder);
}

/** What the window showed since the last start of the recorder. */
async function recorded(): Promise<readonly Shown[]> {
  return (await recording()).shown;
}

/** Waits until the window shows what `matches`, as the recorder saw it last. */
async function waitForShown(matches: (shown: Shown) => boolean, what: string): Promise<void> {
  await browser().waitUntil(
    async () => {
      const last = (await recorded()).at(-1);
      return last !== undefined && matches(last);
    },
    { timeout: LONG_TIMEOUT_MS, interval: 100, timeoutMsg: `the window does not show ${what}` },
  );
}

/**
 * Checks the bar `label` in `shown`: it can be seen, counts in „n / 1000 Bauteile“, never falls,
 * reaches the end and goes.
 */
function expectBar(shown: readonly Shown[], label: string): void {
  const bars = shown.flatMap(({ bar }) => (bar === null ? [] : [bar]));
  expect(new Set(bars.map((bar) => bar.label))).toEqual(new Set([label]));
  const hidden = bars.filter(({ visible }) => !visible);
  expect(hidden, `„${label}“ out of sight`).toEqual([]);
  const counted = bars.filter(({ value }) => value !== null);
  expect(counted.length, `the counts of „${label}“`).toBeGreaterThan(0);
  for (const { text, value, total } of counted) {
    expect(total).toBe(COMPONENTS);
    expect(text).toBe(`${value} / ${COMPONENTS} Bauteile`);
  }
  const values = counted.map(({ value }) => value!);
  expect(values).toEqual([...values].sort((a, b) => a - b));
  expect(values.at(-1)).toBe(COMPONENTS);
  expect(shown.at(-1)?.bar).toBeNull();
  const { x, y, width, height } = bars[0].box;
  console.log(`  „${label}“ seen ${bars.length} times, first at (${x}, ${y}), ${width} × ${height} px`);
}

/** From the call of a command of the backend until its answer, by `performance.now()`. */
interface Answer {
  readonly start: number;
  readonly end: number;
}

/**
 * Waits until the backend answered `command` `count` times since the last start of the recorder,
 * and returns when, in the order of the answers.
 */
async function answersOf(command: string, count: number): Promise<Answer[]> {
  const answers = () =>
    browser().execute(
      (name, measure) => {
        const { from } = (window as unknown as { recorder: Recorder }).recorder;
        return (performance.getEntriesByName(measure, "measure") as PerformanceMeasure[])
          .filter(
            ({ startTime, detail }) =>
              startTime >= from && (detail as { command?: string } | null)?.command === name,
          )
          .map(({ startTime, duration }) => ({ start: startTime, end: startTime + duration }))
          .sort((a, b) => a.end - b.end);
      },
      command,
      "formwerk-profile:receive-state",
    );
  await browser().waitUntil(async () => (await answers()).length >= count, {
    timeout: LONG_TIMEOUT_MS,
    timeoutMsg: `the backend does not answer ${command} ${count} times`,
  });
  return answers();
}

/** The time of `answer` for a line of the log, e.g. „4.2 s“. */
function seconds({ start, end }: Answer): string {
  return `${((end - start) / 1000).toFixed(1)} s`;
}

/**
 * Waits until the backend has worked off everything sent to it so far: it answers in the order of
 * the calls (#501), so also this one without effect.
 */
async function backendIdle(): Promise<void> {
  await browser().execute(async () => {
    await (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> } }
    ).__TAURI_INTERNALS__.invoke("recent_projects");
  });
}

/**
 * Turns the wheel over {@link PARTITION} until it can be clicked, and returns what the recorder saw
 * until the floor plan was drawn after the last event. Its counter starts anew before the first.
 */
async function zoomIn(plan: WebdriverIO.Element): Promise<Recorder> {
  const frame = await readFrame(plan);
  const events = Math.ceil(Math.log(CLOSE_PIXELS_PER_METRE / frame.pixelsPerMetre) / WHEEL_ZOOM);
  await startRecorder();
  await browser().execute((element) => {
    window.__FORMWERK_DRAW_COUNT__!(element as unknown as Element)!.reset();
  }, plan);
  await turnWheel(plan, pixels(frame, PARTITION.body), -WHEEL_DELTA, events);
  await waitForPlan(events);
  // Until the status bar has followed the pointer to two places, a plan built later would be there.
  await readFrame(plan);
  return recording();
}

/** What `plan` draws, and what it built since its counter started anew, see `DrawCount`. */
async function drawCounts(plan: WebdriverIO.Element): Promise<DrawCounts> {
  return browser().execute(
    (element) => window.__FORMWERK_DRAW_COUNT__!(element as unknown as Element)!.read(),
    plan,
  );
}

/** One notch of the wheel, and by how much it zooms, as a power of e (`Gestures.ts`). */
const WHEEL_DELTA = 120;
const WHEEL_ZOOM = 0.18;

/** Turns the wheel `events` times by `delta` over the point `offset` px from the middle of `plan`. */
async function turnWheel(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
  delta: number,
  events: number,
): Promise<void> {
  const wheel = browser().action("wheel");
  for (let event = 0; event < events; event += 1) {
    wheel.scroll({ origin: plan, ...offset, deltaX: 0, deltaY: delta, duration: 0 });
  }
  await wheel.perform();
}

/** Waits until the floor plan is drawn closer after the last of `events` events of the wheel. */
async function waitForPlan(events: number): Promise<void> {
  await browser().waitUntil(
    async () => {
      const { wheel, frames } = await recording();
      return wheel.length === events && frames.some(({ at, camera }) => camera !== null && at > wheel.at(-1)!);
    },
    { timeout: LONG_TIMEOUT_MS, timeoutMsg: "the floor plan is not drawn after the last event of the wheel" },
  );
}

/** Where `point` (metres) lies in a floor plan that shows `frame`, in px from its middle. */
function pixels(frame: PlanFrame, [x, y]: readonly [number, number]): { x: number; y: number } {
  return {
    x: Math.round((x - frame.x) * frame.pixelsPerMetre),
    y: Math.round((frame.y - y) * frame.pixelsPerMetre),
  };
}

/** Selects {@link PARTITION} and moves it up to the last Enter: 1 m to the right, typed. */
async function startMove(plan: WebdriverIO.Element): Promise<void> {
  const frame = await readFrame(plan);
  const [x, y] = PARTITION.body;
  await selectAt(plan, pixels(frame, PARTITION.body), PARTITION.id);
  await plan.click(pixels(frame, PARTITION.body));
  await expectHint("Zielpunkt klicken, Escape bricht ab.");
  await movePointer(plan, pixels(frame, [x + 0.8, y]));
  // The first digit opens the fields „Länge“ and „Winkel“ at the pointer.
  await browser().keys("1");
  await browser().keys(Key.Tab);
  await browser().keys("0");
}

/** Writes the project with the built generator and makes its first commit. */
function generateProject(): void {
  const generator = path.join(
    cargoTarget(),
    "debug",
    "examples",
    process.platform === "win32" ? "generate_project.exe" : "generate_project",
  );
  if (!existsSync(generator)) {
    throw new Error(
      `The generator of the project is missing at ${generator}. Build it first: ` +
        "`cargo build -p project-kernel --example generate_project` (see app/README.md, „End-to-End-Test“).",
    );
  }
  const result = spawnSync(generator, [String(COMPONENTS), projectFolder], { encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`${generator} failed (${result.status}): ${result.error?.message ?? result.stderr}`);
  }
  // As the app sets up a repository; without a commit every component would be a Working Change.
  writeFileSync(path.join(projectFolder, ".gitignore"), ".cache/\n");
  git("init", "--quiet", `--initial-branch=${MAIN}`);
  git("config", "user.name", AUTHOR.name);
  git("config", "user.email", AUTHOR.email);
  git("add", "--all");
  git("commit", "--quiet", "--message", "Siedlung");
}

/** The button `name` of the window in the title bar. */
function windowButton(name: "Maximieren" | "Wiederherstellen"): ChainablePromiseElement {
  return titleBar(browser()).$(`button[aria-label="${name}"]`);
}

/**
 * The floor plan of the Erdgeschoss, named by the title of its tab, which may name the branch
 * („· main“).
 */
async function mainPlan(): Promise<WebdriverIO.Element> {
  const plan = browser().$('[role="img"][aria-label^="Grundriss Erdgeschoss"]');
  await plan.waitForDisplayed();
  return plan.getElement();
}

/** Leaves a picture of the whole window as `name` in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}
