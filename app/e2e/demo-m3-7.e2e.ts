/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.7 in the running desktop app (ADR 0001,
 * Seam D, #277), in its window of 1280 × 800 px: new project → the toolbar, the snap
 * palette, the methods of the infobox, the palette „Segment“ of a Polywand and the Pet
 * Palette of a selected wall show symbols without text, each with its name, and its shortcut
 * if it has one, in the tooltip → the editor „Aufbauten“ with the Assembly „Außenwand
 * verputzt“ of four layers has no horizontal scroll bar, with the first and with the last
 * layer chosen, and a choice with preview folded out in its group „Schicht 4“ lies completely
 * in the window → no other editor of the menu „Attribute“ has one either → an open dialog has
 * a corner radius of 5 px → above the tab 3D the system cursor is hidden and the pointer
 * layer draws the crosshair through the pointer in black, after „Mauszeiger“ in the
 * Arbeitsumgebung the arrow in black.
 *
 * What it reads it reads from the window: the buttons with their accessible name, text and
 * title, the widths the browser computes (`scrollWidth` against `clientWidth` of everything
 * in the dialog that scrolls, the dialog against the window), the computed corner radius,
 * and the elements of the pointer layer of the 3D view. Each step fails the test if it does
 * not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseFromMenu, methodButton, methodGroup, segmentButton, titleBar } from "./shellButtons";
import { step } from "./step";
import { WAIT_TIMEOUT_MS, bindDemo, browser, chooseTool, expectHint, expectWallCount, selectAt, floorPlan, segmentPalette } from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-7";

/** The size of the window the demo of M3.7 measures in (`tauri.conf.json`). */
const WINDOW = { width: 1280, height: 800 };

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as in
 * the other demos); the offsets are px from that middle. One wall from left to right, a point
 * on its body 4 px beside its axis, and the first point of a Polywand.
 */
const WALL = { start: { x: -100, y: 60 }, end: { x: 100, y: 60 } };
const ON_BODY = { x: 0, y: 64 };
const POLYWALL_START = { x: 150, y: -100 };
/** Where the pointer goes above the 3D view: px from its middle. */
const IN_THREE_D = { x: 60, y: -40 };

/** The Assembly of the standard set with four layers. */
const ASSEMBLY = "Außenwand verputzt";
/** The editors of the menu „Attribute“ besides „Aufbauten“, by their entries. */
const OTHER_EDITORS = [
  "Layer",
  "Stifte",
  "Schraffur-Muster",
  "Baustoffe",
  "Oberflächen",
  "Linientypen",
  "Layer-Kombinationen",
];

/** The title of the 3D view. */
const THREE_D_TITLE = "3D";
const THREE_D_TAB = "3D · main";

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-7-"));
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

test("the demo of M3.7: the palettes, the methods and the toolbars show symbols with name and shortcut in the tooltip, no attribute editor needs a horizontal scroll bar at 1280 × 800 px, dialogs have corner radii of 5 px, and the pointer above the 3D view is the one of the floor plan", async () => {
  await step("„Neues Projekt“ in the window of 1280 × 800 px: the toolbar „Werkzeuge“ and the „Fang-Palette“ show symbols only, named, with name and shortcut in their tooltips", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    expect(await windowSize()).toEqual(WINDOW);

    const tools = await expectSymbols('[role="toolbar"][aria-label="Werkzeuge"]');
    expect(tools.find((tool) => tool.name === "Wand")?.title).toBe("Wand (W)");
    await expectSymbols('[role="toolbar"][aria-label="Fang-Palette"]');
  });

  await step("„Wand“: the methods in the infobox are symbols without text, named and with their name as tooltip; „Polywand“ shows the palette „Segment“ of symbols with name and shortcut in the tooltip", async () => {
    await chooseTool("Wand");
    await methodGroup(browser()).waitForDisplayed();
    const methods = await expectSymbols('[role="group"][aria-label="Infobox"] [role="group"][aria-label="Methode"]');
    expect(methods.map((method) => method.name)).toEqual([
      "Einzeln",
      "Polywand",
      "Rechteck",
      "Gedrehtes Rechteck",
      "Bogen: Mitte und Radius",
      "Bogen: drei Punkte",
      "Bogen: tangential",
    ]);
    // Methods have no shortcut: the tooltip is the name.
    for (const method of methods) {
      expect(method.title, method.name).toBe(method.name);
      expect(method.keys, method.name).toBeNull();
    }

    await methodButton(browser(), "Polywand").click();
    expect(await methodButton(browser(), "Polywand").getAttribute("aria-pressed")).toBe("true");
    await floorPlan().click(POLYWALL_START);
    await segmentPalette().waitForDisplayed();
    const segments = await expectSymbols('[role="toolbar"][aria-label="Segment"]');
    expectNamedTooltips(segments);
    expect(segments.map((segment) => segment.title)).toEqual([
      "Gerade (G)",
      "Bogen: tangential (T)",
      "Bogen: drei Punkte (D)",
      "Bogen: Mitte und Radius (R)",
    ]);
    expect(await segmentButton(browser(), "Bogen: tangential").getAttribute("aria-keyshortcuts")).toBe("T");
    // Escape ends the chain without a wall.
    await browser().keys("Escape");
    await expect.poll(() => segmentPalette().isExisting(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
  });

  await step("a wall with „Einzeln“, selected with „Auswahl“: a click on its body starts „Verschieben“ with the Pet Palette of symbols without text, „Drehen (Strg+E)“ in the tooltip", async () => {
    await methodButton(browser(), "Einzeln").click();
    const plan = await floorPlan();
    await plan.click(WALL.start);
    await plan.click(WALL.end);
    await expectWallCount(1);

    await chooseTool("Auswahl");
    await selectAt(plan, ON_BODY, "wall-001");
    // The fields of a wall are wider than the window: they scroll sideways, and the bar cuts
    // off none of them.
    const infoboxHeights = () =>
      browser().execute(() => {
        const infobox = document.querySelector<HTMLElement>('[role="group"][aria-label="Infobox"]')!;
        const fields = Array.from(infobox.children, (field) => field.getBoundingClientRect().height);
        return {
          scrolls: infobox.scrollWidth > infobox.clientWidth,
          cutOff: Math.max(0, Math.max(...fields) - infobox.clientHeight),
        };
      });
    await expect
      .poll(infoboxHeights, { timeout: WAIT_TIMEOUT_MS })
      .toEqual({ scrolls: true, cutOff: 0 });
    await plan.click(ON_BODY);
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await petPalette().waitForDisplayed();
    const entries = await expectSymbols('[role="toolbar"][aria-label="Pet Palette"]');
    expectNamedTooltips(entries);
    expect(entries.length, "the actions on the body of a wall").toBeGreaterThan(2);
    expect(entries.find((entry) => entry.name === "Verschieben")?.pressed, "the action on").toBe("true");
    const rotate = entries.find((entry) => entry.name === "Drehen");
    expect(rotate?.title).toBe("Drehen (Strg+E)");
    expect(rotate?.keys).toBe("Control+E");
    // Each action has a drawing of its own.
    expect(new Set(entries.map((entry) => entry.symbol)).size).toBe(entries.length);
    await browser().keys("Escape");
    await expect.poll(() => petPalette().isExisting(), { timeout: WAIT_TIMEOUT_MS }).toBe(false);
  });

  await step(`„Attribute › Aufbauten“: „${ASSEMBLY}“ with four layers has no horizontal scroll bar, with the first and with the fourth layer chosen`, async () => {
    const dialog = await openEditor("Aufbauten");
    await dialog.$(`[role="option"]*=${ASSEMBLY}`).click();
    const layers = dialog.$('table[aria-label="Schichten"]');
    await layers.waitForDisplayed();
    for (const row of [1, 2, 3, 4]) {
      await dialog.$(`button[aria-label="Schicht ${row} wählen"]`).waitForDisplayed();
    }
    expect(await dialog.$('button[aria-label="Schicht 5 wählen"]').isExisting(), "four layers").toBe(false);
    expect(await dialog.$('[role="group"][aria-label="Schicht 1"]').isDisplayed()).toBe(true);
    expect(await horizontalOverflow(), "with the first layer chosen").toEqual([]);

    await dialog.$('button[aria-label="Schicht 4 wählen"]').click();
    await dialog.$('[role="group"][aria-label="Schicht 4"]').waitForDisplayed();
    expect(await horizontalOverflow(), "with the fourth layer chosen").toEqual([]);
    await closeEditor();
  });

  await step("a choice with preview folded out in the group „Schicht 4“ lies completely in the window", async () => {
    const dialog = await openEditor("Aufbauten");
    await dialog.$(`[role="option"]*=${ASSEMBLY}`).click();
    await dialog.$('button[aria-label="Schicht 4 wählen"]').click();
    const group = dialog.$('[role="group"][aria-label="Schicht 4"]');
    await group.waitForDisplayed();
    const openers = await group.$$('button[aria-haspopup="listbox"]');
    expect(openers.length, "choices with preview in the group").toBeGreaterThan(0);
    const size = await windowSize();
    for (const opener of openers) {
      const name = await opener.getAttribute("aria-label");
      await opener.click();
      const list = group.$('[role="listbox"]');
      await list.waitForDisplayed();
      const inside = await browser().execute(
        (selector) => {
          const element = document.querySelector(selector)!;
          const rect = element.getBoundingClientRect();
          const bottom = document.elementFromPoint(rect.left + rect.width / 2, rect.bottom - 2);
          return {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
            // Not cut off by the dialog: what is at its lower edge is the list itself.
            reachable: bottom !== null && element.contains(bottom),
          };
        },
        `dialog[open] [role="group"][aria-label="Schicht 4"] [role="listbox"]`,
      );
      expect(inside.left, `${name}: left edge`).toBeGreaterThanOrEqual(0);
      expect(inside.top, `${name}: top edge`).toBeGreaterThanOrEqual(0);
      expect(inside.right, `${name}: right edge`).toBeLessThanOrEqual(size.width);
      expect(inside.bottom, `${name}: lower edge`).toBeLessThanOrEqual(size.height);
      expect(inside.reachable, `${name}: not cut off`).toBe(true);
      await browser().keys("Escape");
      await list.waitForExist({ reverse: true });
    }
    await closeEditor();
  });

  await step("every other editor of the menu „Attribute“ has no horizontal scroll bar either", async () => {
    for (const editor of OTHER_EDITORS) {
      await openEditor(editor);
      expect(await horizontalOverflow(), `the editor „${editor}“`).toEqual([]);
      await closeEditor();
    }
  });

  await step("an open dialog, the editor „Aufbauten“ and the „Arbeitsumgebung“, has a computed corner radius of 5 px", async () => {
    await openEditor("Aufbauten");
    expect(await cornerRadii(), "the editor „Aufbauten“").toEqual(["5px", "5px", "5px", "5px"]);
    await closeEditor();

    await chooseFromMenu(browser(), "Einstellungen", "Arbeitsumgebung");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    expect(await cornerRadii(), "the dialog „Arbeitsumgebung“").toEqual(["5px", "5px", "5px", "5px"]);
    await browser().keys("Escape");
    await dialog.waitForExist({ reverse: true });
  });

  await step("the tab 3D: above it the system cursor is hidden, the pointer layer draws the two lines of the crosshair through the pointer in black", async () => {
    await browser().$(`button.shell-tab=${THREE_D_TAB}`).click();
    const view = await threeD();
    await view.waitForDisplayed();
    await pointTo(view, IN_THREE_D);
    await expect.poll(pointerOfThreeD, { timeout: WAIT_TIMEOUT_MS }).toMatchObject({ cursor: "none", arrow: null });
    const { lines, size } = await pointerOfThreeD();
    expect(lines.map((line) => line.colour)).toEqual(["rgb(0, 0, 0)", "rgb(0, 0, 0)"]);
    // Through the pointer: the horizontal line at its height, the vertical one at its x.
    const at = { x: size.width / 2 + IN_THREE_D.x, y: size.height / 2 + IN_THREE_D.y };
    expect(Math.abs(lines[0]!.top - at.y), `the horizontal line at ${lines[0]!.top} px, the pointer at ${at.y} px`).toBeLessThanOrEqual(2);
    expect(Math.abs(lines[1]!.left - at.x), `the vertical line at ${lines[1]!.left} px, the pointer at ${at.x} px`).toBeLessThanOrEqual(2);
  });

  await step("„Einstellungen › Arbeitsumgebung“: the pointer „Mauszeiger“; above the 3D view the pointer layer draws the arrow in black, the system cursor stays hidden", async () => {
    await chooseFromMenu(browser(), "Einstellungen", "Arbeitsumgebung");
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    await dialog.$('select[aria-label="Zeiger"]').selectByVisibleText("Mauszeiger");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    const view = await threeD();
    await pointTo(view, IN_THREE_D);
    await expect.poll(pointerOfThreeD, { timeout: WAIT_TIMEOUT_MS }).toMatchObject({ cursor: "none", lines: [], arrow: "#000000" });
  });

  passed = true;
});

/** The 3D view of the tab 3D. */
function threeD(): ChainablePromiseElement {
  return browser().$(`[role="img"][aria-label="${THREE_D_TITLE}"]`);
}

/** The Pet Palette of a selected wall. */
function petPalette(): ChainablePromiseElement {
  return browser().$('[role="toolbar"][aria-label="Pet Palette"]');
}

/** The size of the window as the page sees it, in px. */
async function windowSize(): Promise<{ width: number; height: number }> {
  return browser().execute(() => ({ width: window.innerWidth, height: window.innerHeight }));
}

/** A button as the user sees it: its accessible name, text, tooltip, shortcut and symbol. */
interface SymbolButtonSeen {
  readonly name: string;
  readonly text: string;
  readonly title: string;
  readonly keys: string | null;
  readonly pressed: string | null;
  /** The drawing of its symbol, empty without one. */
  readonly symbol: string;
}

/**
 * Checks that every button in the element `container` (a CSS selector) is a symbol without
 * text: an accessible name, an SVG, no text, a tooltip, and a shortcut in `aria-keyshortcuts`
 * also in the tooltip, in brackets at its end. Returns the buttons.
 */
async function expectSymbols(container: string): Promise<SymbolButtonSeen[]> {
  const buttons: SymbolButtonSeen[] = await browser().execute((selector) => {
    const found = document.querySelector(selector);
    return Array.from(found?.querySelectorAll("button") ?? []).map((button) => ({
      name: button.getAttribute("aria-label") ?? "",
      text: (button.textContent ?? "").trim(),
      title: button.getAttribute("title") ?? "",
      keys: button.getAttribute("aria-keyshortcuts"),
      pressed: button.getAttribute("aria-pressed"),
      symbol: button.querySelector("svg")?.innerHTML ?? "",
    }));
  }, container);
  expect(buttons.length, `buttons in ${container}`).toBeGreaterThan(0);
  for (const button of buttons) {
    expect(button.name, `a button in ${container} has a name`).not.toBe("");
    expect(button.text, `the text of „${button.name}“`).toBe("");
    expect(button.symbol, `the symbol of „${button.name}“`).not.toBe("");
    expect(button.title, `the tooltip of „${button.name}“`).not.toBe("");
    if (button.keys !== null) {
      // „Name (Kürzel)“, or „Name: Grund“ while it is not possible.
      expect(button.title, `the tooltip of „${button.name}“ with its shortcut ${button.keys}`).toMatch(/ \(.+\)$|: .+$/);
    }
  }
  return buttons;
}

/**
 * Checks that the tooltip of each of `buttons` begins with its name, as the palettes and
 * the methods make it: „Name (Kürzel)“, the name alone, or „Name: Grund“. (A command of the
 * toolbars may have a longer text of its own instead.)
 */
function expectNamedTooltips(buttons: readonly SymbolButtonSeen[]): void {
  for (const button of buttons) {
    expect(button.title.startsWith(button.name), `the tooltip „${button.title}“ of „${button.name}“`).toBe(true);
  }
}

/**
 * Opens the editor `entry` of the menu „Attribute“ and waits for the parameter list of its
 * first entry; an editor without entries (the Layer-Kombinationen of a new project) gets a
 * new one by „Neu“, so that its parameter list is there to be measured.
 */
async function openEditor(entry: string): Promise<ChainablePromiseElement> {
  await chooseFromMenu(browser(), "Attribute", entry);
  const dialog = browser().$("dialog[open]");
  await dialog.waitForDisplayed();
  expect(await dialog.$("h3").getText()).toBe(entry);
  await dialog.$('[role="listbox"][aria-label="Einträge"]').waitForDisplayed();
  const create = dialog.$("button=Neu");
  await expect.poll(() => create.isEnabled(), { timeout: WAIT_TIMEOUT_MS }).toBe(true);
  if ((await dialog.$$('[role="option"]').length) === 0) {
    await create.click();
  }
  await dialog.$('[role="option"][aria-selected="true"]').waitForDisplayed();
  await dialog.$(".attribute-settings .parameter-list").waitForDisplayed();
  return dialog;
}

/** Closes the open editor with Escape, nothing changed. */
async function closeEditor(): Promise<void> {
  await browser().keys("Escape");
  await browser().$("dialog[open]").waitForExist({ reverse: true });
}

/**
 * What of the open dialog is wider than it shows, as the browser computes it: the dialog
 * beyond the window, and the dialog itself or anything in it that scrolls sideways
 * (`overflow-x` `auto` or `scroll`) with its content wider than its visible width. Empty when
 * nothing needs a horizontal scroll bar.
 */
async function horizontalOverflow(): Promise<string[]> {
  return browser().execute(() => {
    const dialog = document.querySelector("dialog[open]");
    if (dialog === null) {
      return ["no dialog is open"];
    }
    const wide: string[] = [];
    const box = dialog.getBoundingClientRect();
    if (box.left < 0 || box.right > document.documentElement.clientWidth) {
      wide.push(`the dialog from ${box.left} to ${box.right} px in ${document.documentElement.clientWidth} px`);
    }
    for (const element of [dialog, ...Array.from(dialog.querySelectorAll("*"))]) {
      const overflow = getComputedStyle(element).overflowX;
      const scrolls = element === dialog || overflow === "auto" || overflow === "scroll";
      if (scrolls && element.scrollWidth > element.clientWidth) {
        const name = `${element.tagName.toLowerCase()}.${Array.from(element.classList).join(".")}`;
        wide.push(`${name}: ${element.scrollWidth} px of content in ${element.clientWidth} px`);
      }
    }
    return wide;
  });
}

/** The four computed corner radii of the open dialog. */
async function cornerRadii(): Promise<string[]> {
  return browser().execute(() => {
    const dialog = document.querySelector("dialog[open]");
    if (dialog === null) {
      return [];
    }
    const style = getComputedStyle(dialog);
    return [
      style.borderTopLeftRadius,
      style.borderTopRightRadius,
      style.borderBottomRightRadius,
      style.borderBottomLeftRadius,
    ];
  });
}

/**
 * Moves the pointer without a click `offset` px from the middle of `view`, one pixel aside
 * first so that the view sees a move even at the same place.
 */
async function pointTo(view: WebdriverIO.Element, offset: { x: number; y: number }): Promise<void> {
  await browser()
    .action("pointer")
    .move({ origin: view, x: offset.x + 1, y: offset.y })
    .pause(50)
    .move({ origin: view, x: offset.x, y: offset.y })
    .perform();
}

/**
 * The pointer of the 3D view as the browser shows it: the cursor of its canvas, the lines of
 * the crosshair of its pointer layer (colour, place in px of the view: first the horizontal
 * one, then the vertical one), the fill of its arrow (`null` without one), and its size.
 */
async function pointerOfThreeD(): Promise<{
  cursor: string;
  lines: { colour: string; left: number; top: number }[];
  arrow: string | null;
  size: { width: number; height: number };
}> {
  return browser().execute((label) => {
    const view = document.querySelector(`[role="img"][aria-label="${label}"]`);
    const canvas = view?.querySelector("canvas");
    const box = view?.getBoundingClientRect();
    return {
      cursor: canvas == null ? "" : getComputedStyle(canvas).cursor,
      lines: Array.from(view?.querySelectorAll<HTMLElement>(".viewport-pointer-line") ?? []).map((line) => ({
        colour: getComputedStyle(line).backgroundColor,
        left: parseFloat(line.style.left),
        top: parseFloat(line.style.top),
      })),
      arrow: view?.querySelector(".viewport-pointer-arrow path")?.getAttribute("fill") ?? null,
      size: { width: box?.width ?? 0, height: box?.height ?? 0 },
    };
  }, THREE_D_TITLE);
}
