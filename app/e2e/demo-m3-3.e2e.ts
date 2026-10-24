/**
 * End-to-end test of the „Fertig, wenn“ demo of M3.3 in the running desktop app (ADR 0001,
 * Seam D): new project → a wall of the Assembly „Außenwand verputzt“ from the
 * Werkzeug-Voreinstellungen → Strg+E turns it by 90° (centre and start direction clicked,
 * the angle typed in the tracker) → Strg+U, „Multiplizieren“ with Verschieben, Abstand and
 * „Anzahl“ 3, the vector typed as 3 m: three copies at 3, 6 and 9 m → a wall of the
 * Assembly „Innenwand“ (chosen in the infobox of „Wand“) → it and the last copy selected,
 * right click › „Schnittpunkt“: both meet at the intersection of their axes and are
 * connected there → in the panel „Suchen & Auswählen“ the criteria „Typ ist Wand“ and
 * „Aufbau ist Außenwand verputzt“ saved as the Kriterien-Set „Aufbau Außenwand“, the set
 * chosen again and „Auswählen“: exactly the four walls of that Assembly.
 *
 * Every action is one Undo Step with its name („Wand anlegen“, „Drehen“, „Multiplizieren“,
 * „Wand anlegen“, „Schnittpunkt“, „Attribute ändern“); the list of „Rückgängig“ shows them
 * in this order. Outside the app it reads the `object.json` of the walls (the turned axis,
 * the copies 3, 6 and 9 m away, the two walls lengthened to their intersection and connected
 * there, the Assemblies), `cad/criteria.json` with the set, and what the operation „nach
 * Kriterien auswählen“ of the backend gives for its criteria. Each step fails the test if it
 * does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import { chooseRightTab, commandButton, panelSwitch, toolButton, type ToolName } from "./shellButtons";
import { step } from "./step";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M3-3";

/** The wall drawn first, turned and multiplied. */
const TURNED_WALL = "wall-001";
/** Its three copies of „Multiplizieren“, 3, 6 and 9 m away. */
const COPIES = ["wall-002", "wall-003", "wall-004"] as const;
/** The last copy, which „Schnittpunkt“ joins with the cross wall. */
const LAST_COPY = "wall-004";
/** The wall drawn last, across the copies, of another Assembly. */
const CROSS_WALL = "wall-005";

/**
 * A floor plan opened empty shows the project origin in its middle at 50 px per metre (as
 * in the other demos), y up in the plan, down on the screen. The first wall goes from
 * (-4.5 m, -2 m) to (-0.5 m, -2 m); turned by 90° about its start it stands from there up
 * to (-4.5 m, 2 m).
 */
const FIRST_START = { x: -225, y: 100 };
const FIRST_END = { x: -25, y: 100 };
/** The middle of the first wall before the turn, on its axis. */
const FIRST_MIDDLE = { x: -125, y: 100 };
/** (-4.5 m, 0), straight above the start: the pointer for the target direction. */
const ABOVE_FIRST_START = { x: -225, y: 0 };
/** (-2 m, -2 m), right of the start and away from every wall once it is turned. */
const RIGHT_OF_FIRST_START = { x: -100, y: 100 };

/** The angle of „Drehen“ and the number and spacing of „Multiplizieren“, as typed. */
const ANGLE = "90";
const COUNT = "3";
const SPACING = 3;

/**
 * The cross wall, from (0, 4 m) to (3 m, 4 m): above the copies, apart from all of them. The
 * last copy stands at x = 4.5 m from y = -2 m to 2 m, so „Schnittpunkt“ lengthens its end and
 * that of the cross wall to (4.5 m, 4 m).
 */
const CROSS_START = { x: 0, y: -200 };
const CROSS_END = { x: 150, y: -200 };
/** The middles of the axes of the last copy and of the cross wall, which select them. */
const LAST_COPY_MIDDLE = { x: 225, y: 0 };
const CROSS_MIDDLE = { x: 75, y: -200 };
/** (-3 m, 5 m), away from every wall: a click there with „Auswahl“ selects nothing. */
const BESIDE_WALLS = { x: -150, y: -250 };

/** Two Assemblies of the standard set of a new project. */
const OUTER_ASSEMBLY = "Außenwand verputzt";
const INNER_ASSEMBLY = "Innenwand";

/** The Kriterien-Set of the demo. */
const SET_NAME = "Aufbau Außenwand";

/** How long a check waits for the app to show the result of a change. */
const WAIT_TIMEOUT_MS = 15_000;

/** A point in plan, x and y in metres. */
type Point = readonly [number, number];

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m3-3-"));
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

test("the demo of M3.3: a wall turned by 90° with Strg+E, copied three times 3 m apart with Strg+U, two walls joined with „Schnittpunkt“, the walls of the Assembly „Außenwand verputzt“ selected through a Kriterien-Set, each action one Undo Step", async () => {
  // The axis of the first wall as drawn, and after the turn.
  let drawn: Point[] = [];
  let turned: Point[] = [];

  await step("„Neues Projekt“ creates the project with the floor plan of its Erdgeschoss", async () => {
    await browser().$("button=Neues Projekt").click();
    await browser().$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    await expectHistory({ undo: null, redo: null });
  });

  await step("a double click on „Wand“ opens the Werkzeug-Voreinstellungen; the Assembly „Außenwand verputzt“, OK, and the wall tool draws a wall of it", async () => {
    await toolButton(browser(), "Wand").doubleClick();
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    expect(await dialog.$("h3").getText()).toBe("Werkzeug-Voreinstellungen");
    await dialog.$('select[aria-label="Dicke oder Aufbau"]').selectByAttribute("value", "assembly");
    await dialog.$('select[aria-label="Aufbau"]').selectByVisibleText(OUTER_ASSEMBLY);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    // Saving presets is no change of the project.
    await expectHistory({ undo: null, redo: null });
    expect(await toolButton(browser(), "Wand").getAttribute("aria-pressed")).toBe("true");
    await expectHint(new RegExp(`^Wand: Aufbau ${OUTER_ASSEMBLY} · `));

    const plan = await floorPlan();
    await plan.click(FIRST_START);
    await plan.click(FIRST_END);
    await expectWallCount(1);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    drawn = axisOf(TURNED_WALL);
    // The middle of the plan lies within a pixel (0.02 m) of the project origin.
    expectPointNear(drawn[0], [-4.5, -2], 0.03);
    expectPointNear(drawn[1], [-0.5, -2], 0.03);
    expect(wallRecord(TURNED_WALL).parameters.assemblyRef).toBe(cadId(OUTER_ASSEMBLY));
  });

  await step("Strg+E turns the selected wall: its start clicked as the centre, its end as the start direction, 90 typed in the tracker and Enter, the Undo Step „Drehen“", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    await selectAt(plan, FIRST_MIDDLE, TURNED_WALL);

    await browser().keys([Key.Ctrl, "e"]);
    await expectHint("Drehzentrum klicken, Escape bricht ab.");
    await plan.click(FIRST_START);
    await expectHint("Startrichtung klicken, Escape bricht ab.");
    await plan.click(FIRST_END);
    await expectHint("Zielrichtung klicken, Escape bricht ab.");
    await movePointer(plan, ABOVE_FIRST_START);
    // The first digit opens the tracker with the field „Winkel“, counted from the start
    // direction; the rest goes into the field.
    await browser().keys(ANGLE.slice(0, 1));
    const angle = trackerField("Winkel");
    await angle.waitForDisplayed();
    await browser().keys(ANGLE.slice(1));
    expect(await angle.getValue()).toBe(ANGLE);
    await expectHint("Enter dreht, Escape schließt das Feld.");
    await browser().keys(Key.Enter);

    await expectHistory({ undo: "Drehen", redo: null });
    await angle.waitForExist({ reverse: true });
    // The start stays, the end turns a quarter counter-clockwise about it.
    const [start, end] = drawn;
    turned = axisOf(TURNED_WALL);
    expectPointCloseTo(turned[0], start);
    expectPointCloseTo(turned[1], [start[0] - (end[1] - start[1]), start[1] + (end[0] - start[0])]);
    // The selection stays.
    await expectHint(TURNED_WALL);
  });

  await step("Strg+U opens „Multiplizieren“: Verschieben, Abstand, „Anzahl“ 3, OK; the reference point at the start of the wall, 3 m typed in the tracker at 0°, Enter: three copies 3, 6 and 9 m away, the one Undo Step „Multiplizieren“", async () => {
    const plan = await floorPlan();
    await browser().keys([Key.Ctrl, "u"]);
    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed({
      timeoutMsg: "Strg+U opens no dialog „Multiplizieren“",
    });
    expect(await dialog.$("h3").getText()).toBe("Multiplizieren");
    expect(await radio(dialog, "Verschieben").isSelected()).toBe(true);
    expect(await radio(dialog, "Abstand").isSelected()).toBe(true);
    await typeOver(dialog.$('input[aria-label="Anzahl"]'), COUNT);
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });

    await expectHint("Bezugspunkt klicken, Escape bricht ab.");
    await plan.click(FIRST_START);
    await expectHint("Zielpunkt klicken, Escape bricht ab.");
    await movePointer(plan, RIGHT_OF_FIRST_START);
    await browser().keys(String(SPACING));
    const length = trackerField("Länge");
    await length.waitForDisplayed();
    expect(await length.getValue()).toBe(String(SPACING));
    // Tab goes on to „Winkel“: 0° exactly, whatever pixel the pointer is on.
    await browser().keys(Key.Tab);
    await browser().keys("0");
    expect(await trackerField("Winkel").getValue()).toBe("0");
    await expectHint("Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld.");
    await browser().keys(Key.Enter);

    await expectHistory({ undo: "Multiplizieren", redo: null });
    await expectWallCount(1 + COPIES.length);
    COPIES.forEach((copy, index) => {
      const offset = SPACING * (index + 1);
      const axis = axisOf(copy);
      expectPointCloseTo(axis[0], [turned[0][0] + offset, turned[0][1]]);
      expectPointCloseTo(axis[1], [turned[1][0] + offset, turned[1][1]]);
      // A copy has the parameters of the wall, its Assembly too.
      expect(wallRecord(copy).parameters.assemblyRef).toBe(cadId(OUTER_ASSEMBLY));
    });
    // The wall itself stays where it is.
    expect(axisOf(TURNED_WALL)).toEqual(turned);
    // The copies are selected.
    await expectHint(`${COPIES.length} Bauteile ausgewählt`);
  });

  await step("„Wand“ with the Assembly „Innenwand“ chosen in its infobox draws the cross wall above the copies, without an Undo Step for the choice", async () => {
    const plan = await floorPlan();
    await chooseTool("Wand");
    const assembly = browser().$('[role="group"][aria-label="Infobox"] select[aria-label="Aufbau"]');
    await expect
      .poll(() => assembly.getValue(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(cadId(OUTER_ASSEMBLY));
    await assembly.selectByVisibleText(INNER_ASSEMBLY);
    await expectHint(new RegExp(`^Wand: Aufbau ${INNER_ASSEMBLY} · `));
    await expectHistory({ undo: "Multiplizieren", redo: null });

    await plan.click(CROSS_START);
    await plan.click(CROSS_END);
    await expectWallCount(2 + COPIES.length);
    await expectHistory({ undo: "Wand anlegen", redo: null });
    const cross = axisOf(CROSS_WALL);
    expect(cross[0]![1]).toBeCloseTo(cross[1]![1], 9);
    expect(wallRecord(CROSS_WALL).parameters.assemblyRef).toBe(cadId(INNER_ASSEMBLY));
  });

  await step("the last copy and the cross wall selected, right click › „Schnittpunkt“: both run to the intersection of their axes and are connected there, the Undo Step „Schnittpunkt“", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    await plan.click(BESIDE_WALLS);
    await expectHint("Bereit.");
    await selectAt(plan, LAST_COPY_MIDDLE, LAST_COPY);
    await shiftClick(plan, CROSS_MIDDLE);
    await expectHint("2 Bauteile ausgewählt");

    const copyBefore = axisOf(LAST_COPY);
    const crossBefore = axisOf(CROSS_WALL);
    await plan.click({ button: "right", ...CROSS_MIDDLE });
    const menu = browser().$(".context-menu");
    await menu.waitForDisplayed();
    const intersection = menu.$("button=Schnittpunkt");
    expect(await intersection.isEnabled()).toBe(true);
    await intersection.click();
    await menu.waitForExist({ reverse: true });
    await expectHistory({ undo: "Schnittpunkt", redo: null });

    // The vertical copy and the horizontal cross wall meet at (x of the copy, y of the
    // cross wall); the ends nearer to it move there, the others stay.
    const meeting: Point = [copyBefore[0]![0], crossBefore[0]![1]];
    const copy = axisOf(LAST_COPY);
    const cross = axisOf(CROSS_WALL);
    expectPointCloseTo(copy[0], copyBefore[0]!);
    expectPointCloseTo(copy[1], meeting);
    expectPointCloseTo(cross[0], crossBefore[0]!);
    expectPointCloseTo(cross[1], meeting);
    expect(connections(LAST_COPY)).toEqual({ end: [{ wallRef: CROSS_WALL, end: "end" }] });
    expect(connections(CROSS_WALL)).toEqual({ end: [{ wallRef: LAST_COPY, end: "end" }] });
    // The selection stays.
    await expectHint("2 Bauteile ausgewählt");
  });

  await step("„Suchen & Auswählen“: „Typ ist Wand“ and „Aufbau ist Außenwand verputzt“ saved as the Kriterien-Set „Aufbau Außenwand“, the Undo Step „Attribute ändern“, in cad/criteria.json", async () => {
    // The command is a switch of the panel now (#205): it is there from the start, so a click
    // would hide it.
    // It stands in the tab „Panels“ of the right side (#235).
    await chooseRightTab(browser(), "Panels");
    if (!(await findSelect().isDisplayed())) {
      await panelSwitch(browser(), "Suchen & Auswählen").click();
    }
    const panel = findSelect();
    await panel.waitForDisplayed();
    expect(await setChoice().$("option:checked").getText()).toBe("Neues Set");
    expect(await shownRows()).toEqual([["Typ", "ist", "Wand"]]);

    await panel.$("button=Kriterium hinzufügen").click();
    const rows = await criterionRows();
    expect(rows).toHaveLength(2);
    await rows[1]!.$('select[aria-label="Feld"]').selectByVisibleText("Aufbau");
    await rows[1]!.$('select[aria-label="Wert"]').selectByVisibleText(OUTER_ASSEMBLY);
    expect(await shownRows()).toEqual([
      ["Typ", "ist", "Wand"],
      ["Aufbau", "ist", OUTER_ASSEMBLY],
    ]);
    const name = panel.$('input[aria-label="Name des Sets"]');
    await name.click();
    await browser().keys(SET_NAME);
    expect(await name.getValue()).toBe(SET_NAME);
    await panel.$("button=Set speichern").click();

    await expectHistory({ undo: "Attribute ändern", redo: null });
    await expect
      .poll(() => setChoice().$("option:checked").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe(SET_NAME);
    expect(criteriaSets()).toEqual([
      {
        id: "criteria-001",
        name: SET_NAME,
        criteria: [
          { field: "type", operator: "is", value: "wall" },
          { field: "assembly", operator: "is", value: cadId(OUTER_ASSEMBLY) },
        ],
      },
    ]);
  });

  await step("the Kriterien-Set chosen again gives back its rows, and „Auswählen“ selects exactly the four walls of „Außenwand verputzt“, without an Undo Step", async () => {
    const panel = findSelect();
    // Other rows first: „Neues Set“ keeps them, and the row of the Assembly goes.
    await setChoice().selectByVisibleText("Neues Set");
    await (await criterionRows())[1]!.$('button[aria-label="Kriterium entfernen"]').click();
    expect(await shownRows()).toEqual([["Typ", "ist", "Wand"]]);

    await setChoice().selectByVisibleText(SET_NAME);
    expect(await panel.$('input[aria-label="Name des Sets"]').getValue()).toBe(SET_NAME);
    expect(await shownRows()).toEqual([
      ["Typ", "ist", "Wand"],
      ["Aufbau", "ist", OUTER_ASSEMBLY],
    ]);
    await panel.$("button=Auswählen").click();

    await expect
      .poll(() => panel.$('[role="status"]').getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("4 Treffer");
    await expectHint("4 Bauteile ausgewählt");
    await expectHistory({ undo: "Attribute ändern", redo: null });
    // What „nach Kriterien auswählen“ of the backend gives for the criteria of the set: the
    // turned wall and its copies, not the cross wall of „Innenwand“.
    const [set] = criteriaSets();
    expect([...(await selectByCriteria(set!.criteria, storeyId()))].sort()).toEqual([
      TURNED_WALL,
      ...COPIES,
    ]);
  });

  await step("the list of „Rückgängig“ names one step per action, the newest first", async () => {
    await browser().$('button[aria-label="Rückgängig-Verlauf"]').click();
    const list = browser().$('[role="menu"][aria-label="Rückgängig-Verlauf"]');
    await list.waitForDisplayed();
    expect(await list.$$('[role="menuitem"]').map((entry) => entry.getText())).toEqual([
      "Attribute ändern",
      "Schnittpunkt",
      "Wand anlegen",
      "Multiplizieren",
      "Drehen",
      "Wand anlegen",
    ]);
    await browser().keys(Key.Escape);
    await list.waitForExist({ reverse: true });
  });

  await step("the files: the turned wall and its three copies of „Außenwand verputzt“ 3, 6 and 9 m apart, the last copy and the cross wall of „Innenwand“ meeting and connected, five walls and one Kriterien-Set", () => {
    expectPointCloseTo(axisOf(TURNED_WALL)[0], drawn[0]);
    expect(axisOf(TURNED_WALL)).toEqual(turned);
    COPIES.forEach((copy, index) => {
      expect(axisOf(copy)[0]![0] - turned[0][0]).toBeCloseTo(SPACING * (index + 1), 9);
    });
    expect(axisOf(LAST_COPY)[1]).toEqual(axisOf(CROSS_WALL)[1]);
    for (const wall of [TURNED_WALL, ...COPIES]) {
      expect(wallRecord(wall).parameters.assemblyRef, wall).toBe(cadId(OUTER_ASSEMBLY));
    }
    expect(wallRecord(CROSS_WALL).parameters.assemblyRef).toBe(cadId(INNER_ASSEMBLY));
    const counters = readRecord<{ counters: Record<string, number> }>("id-counters.json").counters;
    expect(counters.wall).toBe(5);
    expect(counters.criteria).toBe(1);
    expect(criteriaSets().map((set) => set.name)).toEqual([SET_NAME]);
    return Promise.resolve();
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

/** The floor plan of the Erdgeschoss: the viewport, named by the title of its tab. */
function floorPlan(): ChainablePromiseElement {
  return browser().$('[role="img"][aria-label="Grundriss Erdgeschoss"]');
}

/** Chooses the tool `label` in the toolbar at the left edge of the middle. */
async function chooseTool(label: ToolName): Promise<void> {
  const tool = toolButton(browser(), label);
  await tool.click();
  expect(await tool.getAttribute("aria-pressed")).toBe("true");
}

/**
 * Clicks `offset` px from the middle of `plan` with „Auswahl“ until the hint text shows
 * `entityId`, the component selected: the new scene comes from the backend a moment after a
 * change.
 */
async function selectAt(
  plan: WebdriverIO.Element,
  offset: { x: number; y: number },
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
}

/** Clicks `offset` px from the middle of `plan` with Shift held. */
async function shiftClick(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<void> {
  await browser().action("key").down(Key.Shift).perform(true);
  await browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x, y: offset.y })
    .down()
    .up()
    .perform(true);
  await browser().action("key").up(Key.Shift).perform();
}

/**
 * Moves the pointer without a click `offset` px from the middle of `plan`, and waits until
 * the coordinates in the status bar follow it (as in the demo of M3.2).
 */
async function movePointer(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<void> {
  const shown = browser().$(".statusbar-coordinates");
  const before = await shown.getText();
  // A move one pixel aside first, so the status bar changes even at the same place.
  await browser()
    .action("pointer")
    .move({ origin: plan, x: offset.x + 1, y: offset.y })
    .pause(50)
    .move({ origin: plan, x: offset.x, y: offset.y })
    .perform();
  let last = before;
  let reads = 0;
  await browser().waitUntil(
    async () => {
      const text = await shown.getText();
      reads += 1;
      const settled = text === last && (text !== before || reads > 2);
      last = text;
      return settled;
    },
    { interval: 100, timeoutMsg: "the status bar does not show where the pointer is" },
  );
}

/** The field `name` of the tracker, the Eingabefeld am Zeiger. */
function trackerField(name: string): ChainablePromiseElement {
  return browser().$(`.pointer-input input[aria-label="${name}"]`);
}

/** The radio button `label` of `dialog`. */
function radio(dialog: ChainablePromiseElement, label: string): ChainablePromiseElement {
  return dialog.$(`label=${label}`).$('input[type="radio"]');
}

/** Waits until the hint text of the status bar is `text`, or matches it. */
async function expectHint(text: string | RegExp): Promise<void> {
  const hint = () => browser().$(".statusbar-hint").getText();
  if (typeof text === "string") {
    await expect.poll(hint, { timeout: WAIT_TIMEOUT_MS }).toBe(text);
  } else {
    await expect.poll(hint, { timeout: WAIT_TIMEOUT_MS }).toMatch(text);
  }
}

/** The panel „Suchen & Auswählen“ in the right panel. */
function findSelect(): ChainablePromiseElement {
  return browser().$(".find-select");
}

/** The choice „Kriterien-Set“ of the panel. */
function setChoice(): ChainablePromiseElement {
  return findSelect().$('select[aria-label="Kriterien-Set"]');
}

/** The rows of the panel, one per criterion. */
async function criterionRows(): Promise<WebdriverIO.Element[]> {
  return Array.from(await findSelect().$$('ol[aria-label="Kriterien"] > li'));
}

/** The rows of the panel as field, operator and value as they are shown. */
async function shownRows(): Promise<string[][]> {
  const rows = await criterionRows();
  return Promise.all(
    rows.map((row) =>
      Promise.all(
        ["Feld", "Vergleich", "Wert"].map((name) =>
          row.$(`select[aria-label="${name}"]`).$("option:checked").getText(),
        ),
      ),
    ),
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

/**
 * Replaces the text of `field` with `text`, typed as a user does. `setValue` of WebdriverIO
 * does not replace the text of a filled field.
 */
async function typeOver(field: ChainablePromiseElement, text: string): Promise<void> {
  await field.click();
  await browser().keys([Key.Ctrl, "a"]);
  await browser().keys(text);
  expect(await field.getValue()).toBe(text);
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

/** `actual` and `expected` are the same point up to rounding (1e-9 m). */
function expectPointCloseTo(actual: readonly number[] | undefined, expected: Point): void {
  expectPointNear(actual, expected, 1e-9);
}

/** `actual` lies within `tolerance` metres of `expected` on both axes. */
function expectPointNear(actual: readonly number[] | undefined, expected: Point, tolerance: number): void {
  expect(actual, "a point of an axis").toBeDefined();
  const [x, y] = actual!;
  expect(Math.abs(x! - expected[0]), `x of (${x}, ${y}) near ${expected[0]}`).toBeLessThanOrEqual(tolerance);
  expect(Math.abs(y! - expected[1]), `y of (${x}, ${y}) near ${expected[1]}`).toBeLessThanOrEqual(tolerance);
}

interface WallEndRef {
  wallRef: string;
  end: "start" | "end" | "body";
}

interface WallRecord {
  references: { connections?: { start?: WallEndRef[]; end?: WallEndRef[] } };
  placement: { axis: [number, number, number][] };
  parameters: Record<string, unknown>;
}

/** The file of the wall `entityId`, as JSON. */
function wallRecord(entityId: string): WallRecord {
  return readRecord<WallRecord>(path.join("objects", entityId, "object.json"));
}

/** The axis of the wall `entityId` from its file, start and end, as points in plan. */
function axisOf(entityId: string): Point[] {
  return wallRecord(entityId).placement.axis.map(([x, y]) => [x, y] as const);
}

/** `references.connections` of the wall `entityId`, from its file. */
function connections(entityId: string): WallRecord["references"]["connections"] {
  return wallRecord(entityId).references.connections;
}

/** The ID of the Assembly named `name` in `cad/assemblies.json`. */
function cadId(name: string): string {
  const entry = readRecord<{ entries: { id: string; name: string }[] }>(
    path.join("cad", "assemblies.json"),
  ).entries.find((candidate) => candidate.name === name);
  if (entry === undefined) {
    throw new Error(`cad/assemblies.json has no entry „${name}“`);
  }
  return entry.id;
}

interface Criterion {
  field: string;
  operator: string;
  value: unknown;
}

interface CriteriaSet {
  id: string;
  name: string;
  criteria: Criterion[];
}

/** The entries of `cad/criteria.json`. */
function criteriaSets(): CriteriaSet[] {
  return readRecord<{ entries: CriteriaSet[] }>(path.join("cad", "criteria.json")).entries;
}

/** The ID of the one Storey of the project, from `storeys.json`. */
function storeyId(): string {
  const [storey] = readRecord<{ storeys: { id: string }[] }>("storeys.json").storeys;
  if (storey === undefined) {
    throw new Error("storeys.json has no Storey");
  }
  return storey.id;
}

/**
 * What the operation „nach Kriterien auswählen“ of the backend gives for `criteria` on the
 * Storey `storey`, called in the window of the app as the UI calls it through
 * `BackendClient` (as the demo of M3 reads `project_state`).
 */
async function selectByCriteria(criteria: Criterion[], storey: string): Promise<string[]> {
  return browser().execute(
    (criteria, storey) => {
      const internals = (window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }).__TAURI_INTERNALS__;
      return internals.invoke("select_by_criteria", { criteria, storey });
    },
    criteria,
    storey,
  ) as Promise<string[]>;
}

/** The Project Record at `relativePath` in the project folder, as JSON. */
function readRecord<T>(relativePath: string): T {
  return JSON.parse(readFileSync(path.join(projectFolder, relativePath), "utf8")) as T;
}
