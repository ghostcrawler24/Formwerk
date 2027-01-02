/**
 * The floor plans of `Test-8` as pictures, their draw calls and the times of their changes in the
 * running desktop app (#658): what a change of how the floor plan is drawn is compared with. No
 * demo and no test of a feature: it runs only with {@link OUT_VARIABLE}, so never by a plain
 * `npm run e2e`. The calls are described in app/README.md, „Grundriss messen und vergleichen“.
 *
 * Three parts, each alone with `-t`:
 *
 * - „Zeiten“: zooming, changing the storey, the Pen Set, the Umbau-Filter and the comparison,
 *   each {@link REPEAT} times, → `zeiten.md`. First, as the counter of the next part makes the
 *   plan slower from its first call on.
 * - „Zähler“: the draw calls of each storey, checked against those of the renderer, and the
 *   geometry each change builds → `zaehler.md`.
 * - „Bilder“: every storey, whole, close and very close, in Standard, Graustufen, Umbau and
 *   compared with the last commit, at 1:50, 1:100 and 1:200, with pens and with thin lines →
 *   `bilder/*.png`.
 *
 * It works on a copy of the project in a temporary folder and only reads the source, whose files
 * it compares by their hash before and after. The pictures show the canvas alone, in the window as
 * the app opens it, without the pointer and the buttons over it, and each is taken until two in a
 * row are the same.
 */

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, describe, expect, test } from "vitest";

import { closeDialog } from "../../tools/performance/dialogs";
import {
  builtTable,
  countsTable,
  timesTable,
  type PlanCounts,
  type PlanTimes,
} from "../../tools/performance/plan-table";
import {
  copyProject,
  folderHash,
  REPOSITORY,
  requireOutside,
  TEST_8_VARIABLE,
} from "../../tools/performance/project";
import { FENCE_COMMAND, median } from "../../tools/performance/table";
import { PROFILE_MEASURES } from "../src/profile";
import type { DrawCounts } from "../src/viewport/DrawCount";
import { appBinary, startDesktopApp, type DesktopApp } from "./desktopApp";
import { step } from "./step";
import { bindDemo, browser } from "./support";

/** The variable with the folder the results go to, outside the repository. */
const OUT_VARIABLE = "FORMWERK_PLAN_OUT";
const OUT = process.env[OUT_VARIABLE] ?? "";

/** How often each change is measured. */
const REPEAT = 5;

/** Opening the project and drawing a plan may take long on a busy computer. */
const LONG_TIMEOUT_MS = 600_000;
/** A whole part: the pictures are 216. */
const PART_TIMEOUT_MS = 3_600_000;

const PEN_SETS = ["Standard", "Graustufen", "Umbau"] as const;
const PAPER_SCALES = [50, 100, 200] as const;
/** The paper scale a plan opens with. */
const USUAL_SCALE = 100;

/** The events of the wheel that bring the plan close for a picture, about 4 times. */
const CLOSER = { events: 8, delta: -120 };
/**
 * Those that bring it so close after {@link CLOSER} that the pens are wider than a pixel, about 8
 * times, and over which place, in px from the middle: in `Test-8` a corner of walls.
 */
const VERY_CLOSE = { events: 12, delta: -120, at: { x: -225, y: -75 } };
/** Those of a measured zoom, one per frame: 1 s, about 6 times. */
const ZOOM_EVENTS = 60;
const ZOOM_DELTA = 20;
/** How long after the last event the frames still count: until M29 the plan was built 150 ms after it. */
const AFTER_ZOOM_MS = 1_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let source = "";
let sourceHash = "";
let passed = 0;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

describe.skipIf(OUT === "")("the floor plans of Test-8", () => {
  beforeAll(async () => {
    requireOutside(OUT, `Bilder und Messwerte gehören nicht ins Repo: ${OUT_VARIABLE} auf einen Ordner außerhalb setzen.`);
    source = process.env[TEST_8_VARIABLE] ?? "";
    if (source === "" || !existsSync(path.join(source, "project.json"))) {
      throw new Error(`${TEST_8_VARIABLE} nennt keinen Projektordner.`);
    }
    mkdirSync(OUT, { recursive: true });
    temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-plan-"));
    projectFolder = path.join(temporary, "Test-8");
    sourceHash = folderHash(source);
    copyProject(source, projectFolder, temporary);
    // The measures of the commands and the counter of the floor plan are there with it.
    process.env.FORMWERK_PROFILE = "1";
    app = await startDesktopApp({
      pickedFolder: projectFolder,
      userDataFolder: path.join(temporary, "user-data"),
      webviewDataFolder: path.join(temporary, "webview"),
    });
    const open = browser().$("button=Projekt öffnen");
    await open.waitForEnabled();
    await open.click();
    await browser().$(PLAN).waitForDisplayed({ timeout: LONG_TIMEOUT_MS });
    await quiet();
    const dialog = await closeDialog(browser());
    await quiet();
    writeFileSync(path.join(OUT, "bedingungen.md"), await circumstances(dialog));
  }, LONG_TIMEOUT_MS * 2);

  afterAll(async () => {
    await app?.close();
    if (sourceHash !== "") {
      expect(folderHash(source), "the files of the source").toBe(sourceHash);
    }
    if (passed > 0) {
      rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    } else if (temporary !== "") {
      console.log(`The temporary folder stays for a look: ${temporary}`);
    }
  }, LONG_TIMEOUT_MS);

  test("Zeiten: zooming and changing the storey, the Pen Set, the Umbau-Filter and the comparison", async () => {
    const times: PlanTimes[] = [];
    const storeys = await storeyNames();
    await showStorey(storeys[0]!);
    await usual();

    await step("zooming, a frame per event", async () => {
      const frames: number[] = [];
      const longest: number[] = [];
      const redraw: number[] = [];
      for (let run = 0; run < REPEAT * 2; run += 1) {
        // In and out by turns, so that each starts where the one before the last did.
        const { zooming, after } = await zoomFrames(run % 2 === 0 ? -ZOOM_DELTA : ZOOM_DELTA);
        frames.push(...zooming);
        longest.push(Math.max(...zooming));
        redraw.push(Math.max(...after));
      }
      times.push(
        { label: "Zoom: Abstand zweier Bilder", values: frames },
        { label: "Zoom: längster Abstand je Lauf", values: longest },
        { label: "Zoom: längster Abstand danach (Neubau)", values: redraw },
      );
      const between = median([...frames].sort((a, b) => a - b));
      console.log(`  ${Math.round(1000 / between)} pictures per second`);
    });

    await step("changing the storey", async () => {
      const to = new Map(storeys.map((name): [string, number[]] => [name, []]));
      for (let run = 0; run < REPEAT; run += 1) {
        for (const name of [...storeys.slice(1), storeys[0]!]) {
          to.get(name)!.push(await timed("click", "scene", () => storeyButton(name).click()));
          await quiet();
        }
      }
      for (const [name, values] of to) {
        times.push({ label: `Geschosswechsel zu „${name}“`, values });
      }
    });

    for (const change of CHANGES) {
      await step(change.label, async () => {
        const there: number[] = [];
        const back: number[] = [];
        for (let run = 0; run < REPEAT; run += 1) {
          there.push(await timed(change.event, change.shown, change.there));
          await quiet();
          back.push(await timed(change.event, change.shownBack ?? change.shown, change.back));
          await quiet();
        }
        times.push(
          { label: change.label, values: there },
          { label: `${change.label}, zurück`, values: back },
        );
      });
    }

    writeFileSync(path.join(OUT, "zeiten.json"), JSON.stringify(times, null, 1));
    writeFileSync(path.join(OUT, "zeiten.md"), `${timesTable(times)}\n`);
    console.log(`\n${timesTable(times)}`);
    passed += 1;
  }, PART_TIMEOUT_MS);

  test("Zähler: the draw calls of each storey and the geometry each change builds", async () => {
    const storeys: PlanCounts[] = [];
    const built: PlanCounts[] = [];
    const names = await storeyNames();
    for (const label of [...names.slice(1), names[0]!]) {
      await step(`the draw calls of „${label}“`, async () => {
        await showStorey(label);
        await usual();
        await showAll();
        await settledPicture();
        const counts = await drawCounts();
        storeys.push({ label, counts });
        // A viewport counts everything as built until it is first told to start anew.
        built.push({ label: `Geschosswechsel zu „${label}“`, counts });
      });
    }

    const counted = async (label: string, act: () => Promise<void>) => {
      await step(`what „${label}“ builds`, async () => {
        await browser().execute(resetCounts, PLAN);
        await act();
        await quiet();
        await settledPicture();
        built.push({ label, counts: await drawCounts() });
      });
    };
    await counted("Zoom", () => turnWheel(CLOSER.events, CLOSER.delta));
    await showAll();
    await settledPicture();
    for (const { label, there, back } of CHANGES) {
      await counted(label, there);
      await counted(`${label}, zurück`, back);
    }
    await counted("Dünne Linien", () => setThin(true));
    await counted("Zoom mit dünnen Linien", () => turnWheel(CLOSER.events, CLOSER.delta));
    await setThin(false);
    await showAll();
    await settledPicture();
    await counted("Maßstab 1:50", () => setPaperScale(50));
    await setPaperScale(USUAL_SCALE);

    const text = `${countsTable(storeys)}\n\n${builtTable(built)}\n`;
    writeFileSync(path.join(OUT, "zaehler.json"), JSON.stringify({ storeys, built }, null, 1));
    writeFileSync(path.join(OUT, "zaehler.md"), text);
    console.log(`\n${text}`);
    for (const { label, counts } of storeys) {
      expect(counts.rendererCalls, `the draw calls of the renderer for „${label}“`).toBe(counts.callsInView);
    }
    passed += 1;
  }, PART_TIMEOUT_MS);

  test("Bilder: every storey in every Pen Set, compared, at every paper scale, with pens and thin lines", async () => {
    const pictures = path.join(OUT, "bilder");
    mkdirSync(pictures, { recursive: true });
    if (readdirSync(pictures).length > 0) {
      throw new Error(`${pictures} ist nicht leer: für jede Bildreihe einen eigenen Ordner nehmen.`);
    }
    const pixelRatio = await screenPixelRatio();
    console.log(`  ${pixelRatio} pixels of the screen per CSS pixel`);
    for (const [index, storey] of (await storeyNames()).entries()) {
      for (const section of ["ganz", "nah", "sehr nah"] as const) {
        await step(`„${storey}“, ${section}`, async () => {
          await showStorey(storey);
          await usual();
          await showAll();
          if (section !== "ganz") {
            await turnWheel(CLOSER.events, CLOSER.delta);
          }
          if (section === "sehr nah") {
            await turnWheel(VERY_CLOSE.events, VERY_CLOSE.delta, VERY_CLOSE.at);
          }
          for (const mode of [...PEN_SETS, "Vergleich"] as const) {
            await setPenSet(mode === "Vergleich" ? "Standard" : mode);
            await setCompare(mode === "Vergleich");
            for (const scale of PAPER_SCALES) {
              await setPaperScale(scale);
              for (const thin of [false, true]) {
                await setThin(thin);
                await quiet();
                const name = [
                  `${index + 1}-${fileName(storey)}`,
                  fileName(section),
                  fileName(mode),
                  `1-${scale}`,
                  thin ? "duenn" : "stift",
                ].join("_");
                const picture = await settledPicture();
                const now = await screenPixelRatio();
                if (now !== pixelRatio) {
                  throw new Error(
                    `Die Skalierung des Bildschirms wechselte von ${pixelRatio} zu ${now}: ` +
                      "Die Bilder sind nicht vergleichbar, den Lauf wiederholen.",
                  );
                }
                writeFileSync(path.join(pictures, `${name}.png`), Buffer.from(picture, "base64"));
              }
            }
          }
        });
      }
    }
    await usual();
    console.log(`  ${readdirSync(pictures).length} pictures in ${pictures}`);
    passed += 1;
  }, PART_TIMEOUT_MS);
});

/** Pixels of the screen per CSS pixel, which changes with the display and its scaling. */
function screenPixelRatio(): Promise<number> {
  return browser().execute(() => window.devicePixelRatio);
}

/** The viewport of the floor plan shown; only the tab shown has one. */
const PLAN = '.floor-plan-view [role="img"][aria-label^="Grundriss"]';

/** Until when a change is measured, see {@link watchChange}. */
type Shown = "scene" | "command" | "compared" | "notCompared";

/** A change of the floor plan shown and back again, in the usual state before and after. */
const CHANGES: readonly {
  readonly label: string;
  /** The event of the page it starts with. */
  readonly event: "click" | "change";
  readonly shown: Shown;
  readonly shownBack?: Shown;
  readonly there: () => Promise<void>;
  readonly back: () => Promise<void>;
}[] = [
  {
    label: "Stiftset zu „Graustufen“",
    event: "change",
    shown: "command",
    there: () => choose("Stiftset", "Graustufen"),
    back: () => choose("Stiftset", "Standard"),
  },
  {
    label: "Stiftset zu „Umbau“",
    event: "change",
    shown: "command",
    there: () => choose("Stiftset", "Umbau"),
    back: () => choose("Stiftset", "Standard"),
  },
  {
    label: "Umbau-Filter zu „Abbruch und Bestand“",
    event: "change",
    shown: "command",
    there: () => choose("Umbau-Filter", "Abbruch und Bestand"),
    back: () => choose("Umbau-Filter", "Alle"),
  },
  {
    label: "Vergleich mit dem letzten Commit",
    event: "click",
    shown: "compared",
    shownBack: "notCompared",
    there: () => compareSwitch().click(),
    back: () => compareSwitch().click(),
  },
];

function storeyButton(name: string) {
  return browser().$(".storey-switcher").$(`button=${name}`);
}

/** The storeys of the project, the lowest first. */
async function storeyNames(): Promise<string[]> {
  const highestFirst = await browser()
    .$$(".storey-switcher button")
    .map((button) => button.getText());
  return highestFirst.reverse();
}

/** Shows the floor plan of the storey `name`, if it is not the one shown. */
async function showStorey(name: string): Promise<void> {
  if ((await storeyButton(name).getAttribute("aria-current")) !== "true") {
    await storeyButton(name).click();
  }
  await browser().$(`${PLAN}[aria-label^="Grundriss ${name}"]`).waitForDisplayed();
  await quiet();
}

/** The choice `label` at the plan or in the status bar. */
const choiceSelector = (label: string) => `select[aria-label="${label}"]`;

/** Chooses `text` in the choice `label`; what it changes comes later. */
async function choose(label: string, text: string): Promise<void> {
  await browser().$(choiceSelector(label)).selectByVisibleText(text);
}

/** Chooses `text` in the choice `label`, if it is not chosen, and waits until it is. */
async function setChoice(label: string, text: string): Promise<void> {
  const chosen = () =>
    browser().execute(
      (selector) =>
        document.querySelector<HTMLSelectElement>(selector)?.selectedOptions[0]?.textContent ?? "",
      choiceSelector(label),
    );
  if ((await chosen()) !== text) {
    await choose(label, text);
    // The choice shows the state of the project, so it follows the answer of the core.
    await expect.poll(chosen, { timeout: LONG_TIMEOUT_MS }).toBe(text);
    await quiet();
  }
}

const setPenSet = (name: string) => setChoice("Stiftset", name);
const setPaperScale = (scale: number) => setChoice("Maßstab", `1:${scale}`);

function compareSwitch() {
  return browser().$('.floor-plan [role="group"][aria-label="Vergleich"] button[aria-label="Vergleich"]');
}

/** Switches the comparison with the last commit on or off and waits until the core answered. */
async function setCompare(on: boolean): Promise<void> {
  if (((await compareSwitch().getAttribute("aria-pressed")) === "true") !== on) {
    await compareSwitch().click();
  }
  await browser().waitUntil(() => browser().execute(isCompared, on), {
    timeout: LONG_TIMEOUT_MS,
    timeoutMsg: `the comparison is not ${on ? "shown" : "gone"}`,
  });
}

async function setThin(thin: boolean): Promise<void> {
  const button = browser().$('button[aria-label="Dünne Linien"]');
  if (((await button.getAttribute("aria-pressed")) === "true") !== thin) {
    await button.click();
  }
}

/** The plan shown as it opens: in Standard, everything, not compared, at 1:100, with pens. */
async function usual(): Promise<void> {
  await setCompare(false);
  await setPenSet("Standard");
  await setChoice("Umbau-Filter", "Alle");
  await setPaperScale(USUAL_SCALE);
  await setThin(false);
}

async function showAll(): Promise<void> {
  await browser().$(".floor-plan-navigation").$("button=Alles zeigen").click();
}

/** Turns the wheel `at` px from the middle of the plan, a place that stays, without the pointer. */
async function turnWheel(events: number, delta: number, at = { x: 0, y: 0 }): Promise<void> {
  await browser().execute(
    (plan, count, deltaY, x, y) => {
      const element = document.querySelector(plan)!;
      const { left, top, width, height } = element.getBoundingClientRect();
      for (let event = 0; event < count; event += 1) {
        element.dispatchEvent(
          new WheelEvent("wheel", {
            deltaY,
            clientX: left + width / 2 + x,
            clientY: top + height / 2 + y,
            bubbles: true,
            cancelable: true,
          }),
        );
      }
    },
    PLAN,
    events,
    delta,
    at.x,
    at.y,
  );
}

/** Waits until the core has answered everything the page asked it, twice with a pause. */
async function quiet(): Promise<void> {
  const fence = () =>
    browser().execute(
      (command) =>
        (
          window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string) => Promise<unknown> } }
        ).__TAURI_INTERNALS__
          .invoke(command)
          .then(() => true),
      FENCE_COMMAND,
    );
  await fence();
  await browser().pause(300);
  await fence();
}

/** What the page keeps of a measurement going on. */
interface Measuring {
  __planChange?: { from: number | null; until: number | null };
  __planZoom?: { zooming: number[]; after: number[]; done: boolean };
}

/**
 * How long the change `act` takes, from its `event` in the page until the animation frame after
 * the one that rendered the plan with it, in milliseconds.
 */
async function timed(event: "click" | "change", shown: Shown, act: () => Promise<void>): Promise<number> {
  await browser().execute(watchChange, event, shown, PROFILE_MEASURES.setScenePlan, PROFILE_MEASURES.commandToFrame);
  await act();
  const measured = () => browser().execute(() => (window as Measuring).__planChange!);
  await browser().waitUntil(async () => (await measured()).until !== null, {
    timeout: LONG_TIMEOUT_MS,
    timeoutMsg: "the plan is not drawn after the change",
  });
  const { from, until } = await measured();
  return until! - from!;
}

/** In the page: notes when `event` comes and when the plan is drawn after it. */
function watchChange(event: string, shown: string, sceneMeasure: string, commandMeasure: string): void {
  const change: { from: number | null; until: number | null } = { from: null, until: null };
  (window as unknown as Measuring).__planChange = change;
  window.addEventListener(
    event,
    ({ timeStamp }) => {
      change.from = timeStamp;
    },
    { capture: true, once: true },
  );
  const caption = () => document.querySelector(".floor-plan .compare-switch-caption")?.textContent ?? null;
  const frame = () => {
    const from = change.from;
    if (from !== null) {
      const after = (name: string) =>
        performance.getEntriesByName(name, "measure").find(({ startTime }) => startTime >= from);
      if (shown === "command") {
        // From sending the command until its frame: that end is the one meant here.
        const command = after(commandMeasure);
        if (command !== undefined) {
          change.until = command.startTime + command.duration;
          return;
        }
      } else if (
        shown === "scene"
          ? after(sceneMeasure) !== undefined
          : shown === "compared"
            ? caption()?.includes(" gegen ") === true
            : caption() === null
      ) {
        // This frame renders it, the next one is after it.
        requestAnimationFrame(() => {
          change.until = performance.now();
        });
        return;
      }
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}

/** In the page: whether the plan is compared and the answer is there, or neither. */
function isCompared(on: boolean): boolean {
  const caption = document.querySelector(".floor-plan .compare-switch-caption")?.textContent ?? null;
  return on ? caption?.includes(" gegen ") === true : caption === null;
}

/**
 * Turns the wheel by `delta` in each of {@link ZOOM_EVENTS} frames and returns the times between
 * two frames, in milliseconds: while zooming and in {@link AFTER_ZOOM_MS} after it.
 */
async function zoomFrames(delta: number): Promise<{ zooming: number[]; after: number[] }> {
  await browser().execute(
    (plan, events, deltaY, afterMs) => {
      const zoom = { zooming: [] as number[], after: [] as number[], done: false };
      (window as unknown as Measuring).__planZoom = zoom;
      const element = document.querySelector(plan)!;
      const { left, top, width, height } = element.getBoundingClientRect();
      let sent = 0;
      let last: number | null = null;
      let ended = 0;
      const frame = (now: number) => {
        if (last !== null) {
          (sent < events || ended === 0 ? zoom.zooming : zoom.after).push(now - last);
        }
        last = now;
        if (sent < events) {
          sent += 1;
          element.dispatchEvent(
            new WheelEvent("wheel", {
              deltaY,
              clientX: left + width / 2,
              clientY: top + height / 2,
              bubbles: true,
              cancelable: true,
            }),
          );
        } else if (ended === 0) {
          ended = now;
        } else if (now - ended >= afterMs) {
          zoom.done = true;
          return;
        }
        requestAnimationFrame(frame);
      };
      requestAnimationFrame(frame);
    },
    PLAN,
    ZOOM_EVENTS,
    delta,
    AFTER_ZOOM_MS,
  );
  const zoom = () => browser().execute(() => (window as Measuring).__planZoom!);
  await browser().waitUntil(async () => (await zoom()).done, {
    timeout: LONG_TIMEOUT_MS,
    timeoutMsg: "the zoom does not end",
  });
  return zoom();
}

/** In the page: counts as built only what comes from now on. */
function resetCounts(plan: string): void {
  window.__FORMWERK_DRAW_COUNT__!(document.querySelector(plan)!)!.reset();
}

/** What the plan shown draws and has built, see `DrawCount`. */
async function drawCounts(): Promise<DrawCounts> {
  return browser().execute(
    (plan) => window.__FORMWERK_DRAW_COUNT__!(document.querySelector(plan)!)!.read(),
    PLAN,
  );
}

/** Hides what lies over the canvas while a picture is taken. */
const CANVAS_ALONE =
  ".floor-plan-view > :not(.viewport), .viewport > :not(canvas), .toast { visibility: hidden !important; }";

/** The canvas of the plan as a PNG in base64, once it is drawn: the same picture twice in a row. */
async function settledPicture(): Promise<string> {
  await browser().execute((css) => {
    const style = document.createElement("style");
    style.id = "canvas-alone";
    style.textContent = css;
    document.head.append(style);
  }, CANVAS_ALONE);
  try {
    const canvas = await browser().$(`${PLAN} canvas`).getElement();
    const picture = () => browser().takeElementScreenshot(canvas.elementId);
    // Until M29 the plan was built 150 ms after the last zoom, so never between two of the same.
    let last = await picture();
    await browser().waitUntil(
      async () => {
        await browser().pause(300);
        const next = await picture();
        const settled = next === last;
        last = next;
        return settled;
      },
      { timeout: LONG_TIMEOUT_MS, interval: 1, timeoutMsg: "the floor plan does not settle" },
    );
    return last;
  } finally {
    await browser().execute(() => document.querySelector("#canvas-alone")?.remove());
  }
}

/** `text` for the name of a file, e.g. „1. Obergeschoss“ as `1-obergeschoss`. */
function fileName(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z0-9äöüß]+/g, "-")
    .replace(/^-|-$/g, "");
}

/** What the results depend on, to stand beside them. */
async function circumstances(dialog: string | null): Promise<string> {
  const git = (...args: string[]) =>
    spawnSync("git", ["-C", REPOSITORY, ...args], { encoding: "utf8" }).stdout.trim();
  const { width, height, ratio } = await browser().execute((plan) => {
    const { clientWidth, clientHeight } = document.querySelector(plan)!;
    return { width: clientWidth, height: clientHeight, ratio: window.devicePixelRatio };
  }, PLAN);
  return [
    `- **Aufgenommen:** ${new Date().toLocaleString("de-CH")}`,
    `- **Rechner:** ${cpus()[0]?.model.trim()}, ${cpus().length} Threads`,
    `- **Commit:** ${git("rev-parse", "--short=8", "HEAD")}${git("status", "--porcelain") === "" ? "" : " mit nicht eingecheckten Änderungen"}; Programm: ${path.basename(path.dirname(appBinary()))}`,
    `- **Grundriss:** ${width} × ${height} px, ${ratio} Gerätepixel je px`,
    `- **Quelle:** Test-8, ${sourceHash}`,
    ...(dialog === null ? [] : [`- **Hinweis:** ${dialog}`]),
    "",
  ].join("\n");
}
