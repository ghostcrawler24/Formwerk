/**
 * End-to-end test of the „Fertig, wenn“ demo of M7 in the running desktop app (ADR 0001, Seam D,
 * #652): a fitting in the frame of a window in a wall, four levels deep, played through:
 *
 * 1. a wall with a window and a door, in the plan and in 3D. „Detail fördern“ makes the frame of
 *    the window the component `part-001`, which is selected then; the plan and the bodies stay as
 *    they were (#643, #647).
 * 2. a Freiform „Beschlag“ taken into the frame with „In Block aufnehmen“ (#642): the
 *    Bauteil-Liste shows the chain Wand, Fenster, Rahmen, Beschlag.
 * 3. the files: all flat in the folder of the wall, each with its `hostRef`, the detail in `part`;
 *    the window no longer has the values that moved.
 * 4. the frame has its own infobox and settings dialog (#648), where its left side gets wider. The
 *    wall moved takes everything along, copied it brings a chain of its own with new IDs, and
 *    mirrored (#654) it mirrors window, door and the promoted frame.
 * 5. „Detail zurücknehmen“ is greyed out and says why while the fitting sits in the frame; after
 *    „Aus Block lösen“ it works, and the values are in the window again.
 * 6. „Löschen“ of the wall deletes the whole chain, „Rückgängig“ brings back every file byte for
 *    byte.
 *
 * No tool of the app draws a Freiform yet, so the demo writes the file of the fitting while the
 * project is closed, as another program would. It has no body in the scene, so no view shows it: the
 * demo selects it in the Bauteil-Liste. What it reads outside the window it reads from the project
 * folder and from Git. The pictures of the steps go to `target/demo-m7/`. Each step fails the test
 * if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, the project lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key, type ChainablePromiseElement } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import {
  chooseFromMenu,
  chooseLeftTab,
  chooseRightTab,
  commandButton,
  methodButton,
  snapButton,
  titleBar,
} from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  axisOf,
  bindDemo,
  browser,
  chooseTool,
  clickPoints,
  expectHint,
  expectHistory,
  floorPlan,
  folderContents,
  geometriesOf,
  git,
  gitPanel,
  modelCommit,
  movePointer,
  projectState,
  readFrame,
  readRecord,
  typeOver,
  wallRecord,
  type PlanFrame,
} from "./support";

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m7/", import.meta.url));

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-M7";

/** The author of the commits, set in the repository of the project as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** A point in the plan, x and y in metres. */
interface PlanPoint {
  x: number;
  y: number;
}

const WALL = "wall-001";
const WINDOW = "window-001";
const DOOR = "door-001";
const FRAME = "part-001";
const FITTING = "freeform-001";
/** The chain from the wall down to the fitting, as the Bauteil-Liste shows it. */
const CHAIN = [
  { level: 1, title: `${WALL} (wall)`, name: "Wand" },
  { level: 2, title: `${WINDOW} (window)`, name: "Fenster" },
  { level: 3, title: `${FRAME} (part)`, name: "Rahmen" },
  { level: 4, title: `${FITTING} (freeform)`, name: "Beschlag" },
];

/** The wall runs 6 m from (-3, 1) to (3, 1), with its middle over the project origin. */
const START: PlanPoint = { x: -3, y: 1 };
const END: PlanPoint = { x: 3, y: 1 };
const LENGTH = 6;
/** Where the window and the door go, and the click on the side of each. */
const WINDOW_PLACE = { at: { x: -1.5, y: 1 }, side: { x: -1.5, y: 0.4 } };
const DOOR_PLACE = { at: { x: 1.5, y: 1 }, side: { x: 1.3, y: 0.4 } };
/** On the body of the wall drawn at `y`, beside its line, between the window and the door. */
const onBody = (y: number): PlanPoint => ({ x: -0.5, y: y + 0.08 });

/** The wall goes up to y = 2, its copy lies 3 m below it; the axis of the mirroring is x = 0. */
const MOVED_Y = 2;
const COPY_Y = -1;
const MIRROR_AXIS: readonly [PlanPoint, PlanPoint] = [{ x: 0, y: 3 }, { x: 0, y: 0.5 }];

/** What the left side of the frame gets, as typed and in its file. */
const WIDE_SIDE = "0.20";

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m7-"));
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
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

test("the demo of M7: a fitting in the promoted frame of a window in a wall goes along with everything the wall does, and the frame goes back into its window", async () => {
  // The file of the window before the promotion.
  let windowBefore: Component | undefined;

  await step("1. a wall with a window and a door, in the plan and in 3D", async () => {
    await browser().$("button=Neues Projekt").click();
    await expectOpen();
    await coverApiKeys();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
    await switchGridSnapOn();

    const plan = await floorPlan().getElement();
    await chooseTool("Wand");
    await methodButton(browser(), "Einzeln").click();
    let view = await viewShowing(plan, [START, END]);
    await clickPoints(plan, offsetOf(view, START), offsetOf(view, END));
    await expectHistory({ undo: "Wand anlegen", redo: null });
    expect(axisOf(WALL)).toEqual([[START.x, START.y], [END.x, END.y]]);

    await chooseTool("Fenster");
    view = await viewShowing(plan, [WINDOW_PLACE.at, WINDOW_PLACE.side]);
    await plan.click(offsetOf(view, WINDOW_PLACE.at));
    await expectHint(/auf die Außenseite der Wand klicken/);
    await plan.click(offsetOf(view, WINDOW_PLACE.side));
    await expectHistory({ undo: "Fenster anlegen", redo: null });

    await chooseTool("Tür");
    view = await viewShowing(plan, [DOOR_PLACE.at, DOOR_PLACE.side]);
    await plan.click(offsetOf(view, DOOR_PLACE.at));
    await expectHint(/in den Quadranten des Aufschlags klicken/);
    await plan.click(offsetOf(view, DOOR_PLACE.side));
    await expectHistory({ undo: "Tür anlegen", redo: null });

    await chooseTool("Auswahl");
    await showAll();
    await savePicture("1a-wand-mit-fenster-und-tuer-grundriss");
    await openThreeD();
    await savePicture("1b-wand-mit-fenster-und-tuer-3d");
    await openPlan();
    await chooseLeftTab(browser(), "Git");
    await modelCommit("Wand mit Fenster und Tür");
  });

  await step(`„Detail fördern“ of the window, „Rahmen“: ${FRAME} is selected, and plan and 3D show the window as before`, async () => {
    windowBefore = component(WALL, WINDOW);
    expect(windowBefore.parameters.frame).toBeDefined();
    const before = await drawing();
    await chooseRightTab(browser(), "KI");
    await chooseInList(WINDOW);
    await runCommand("Detail fördern");
    const dialog = browser().$("dialog[open]");
    const details = dialog.$('[role="group"][aria-label="Details"]');
    await details.waitForDisplayed();
    expect(await dialog.getText()).toContain(
      `Welches Detail von ${WINDOW} soll ein eigenes Bauteil werden?`,
    );
    await savePicture("1c-detail-foerdern-dialog");
    await details.$("button=Rahmen").click();

    await expectHint(FRAME);
    await expectHistory({ undo: "Detail fördern", redo: null });
    expect(await drawing()).toEqual(before);
    await savePicture("1d-rahmen-gefoerdert-grundriss");
    await openThreeD();
    await chooseInList(FRAME);
    await expectFrameInfobox();
    await savePicture("1e-rahmen-gefoerdert-3d");
    await openPlan();
  });

  await step(`2. the fitting ${FITTING}, written by another program while the project is closed, stands alone in the Bauteil-Liste`, async () => {
    await chooseFromMenu(browser(), "Projekt", "Projekt schließen");
    const recent = browser().$(`.recent-project-name=${PROJECT_NAME}`);
    await recent.waitForDisplayed();
    writeFitting();
    await recent.click();
    await expectOpen();
    await switchGridSnapOn();
    await chooseRightTab(browser(), "KI");
    await chooseInList(FITTING);
    expect((await listed()).find(({ title }) => title === `${FITTING} (freeform)`)?.level).toBe(1);
  });

  await step("„In Block aufnehmen“ and a click on „Rahmen“ in the list: the list shows Wand, Fenster, Rahmen, Beschlag", async () => {
    await runCommand("In Block aufnehmen");
    await expectHint(/^Host für 1 Bauteil anklicken: /);
    // All of the hint fits into the status bar, also that Escape cancels.
    expect(
      await browser().execute(() => {
        const hint = document.querySelector(".statusbar-hint")!;
        return hint.scrollWidth <= hint.clientWidth;
      }),
      "the hint is not cut off",
    ).toBe(true);
    await savePicture("2a-host-fuer-den-beschlag-waehlen");
    await listRow(FRAME).click();
    await expectHistory({ undo: "In Block aufnehmen", redo: null });
    await expectChain();
    await chooseInList(FITTING);
    await savePicture("2b-kette-wand-fenster-rahmen-beschlag");
  });

  await step("3. the files lie flat in the folder of the wall, each names its host, and the window no longer has the values of its frame", async () => {
    expect(Object.keys(objectFiles())).toEqual(
      [`${DOOR}.json`, `${FITTING}.json`, "object.json", `${FRAME}.json`, `${WINDOW}.json`].map(
        (name) => `objects/${WALL}/${name}`,
      ),
    );
    expect(hostsIn(WALL, [WINDOW, DOOR, FRAME, FITTING])).toEqual([WALL, WALL, WINDOW, FRAME]);

    const frame = component(WALL, FRAME);
    expect(frame).toMatchObject({ id: FRAME, type: "part", role: "subblock", name: "Rahmen" });
    expect(frame.parameters.part).toBe("frame");
    expect(frame.parameters.frame).toEqual(windowBefore?.parameters.frame);
    expect(component(WALL, FITTING)).toMatchObject({ type: "freeform", role: "subblock", name: "Beschlag" });

    // The rest of the window is as it was.
    const { frame: moved, ...kept } = windowBefore?.parameters ?? {};
    expect(moved).toBeDefined();
    expect(component(WALL, WINDOW).parameters).toEqual(kept);

    // The Working Changes name each with its host.
    await chooseLeftTab(browser(), "Git");
    await expectChange(`Detail ${FRAME} in ${WINDOW}`);
    await expectChange(`Freiform ${FITTING} in ${FRAME}`);
    await saveChangesPicture("3-working-changes-mit-host");
  });

  await step(`4. the infobox of the frame has its fields: „Ansichtsbreiten“ „Je Seite“, „Ansichtsbreite links“ ${WIDE_SIDE}; only its file changes`, async () => {
    const before = objectFiles();
    await chooseInList(FRAME);
    const host = await expectFrameInfobox();
    expect(await host.$("button=Host auswählen").isDisplayed()).toBe(true);
    const sides = infobox().$('select[aria-label="Ansichtsbreiten"]');
    await sides.waitForDisplayed();
    await sides.selectByAttribute("value", "perSide");
    const left = infobox().$('input[aria-label="Ansichtsbreite links"]');
    await left.waitForDisplayed();
    await typeOver(left, WIDE_SIDE);
    await browser().keys(Key.Enter);
    await expect
      .poll(() => frameWidths(WALL, FRAME)?.left, { timeout: WAIT_TIMEOUT_MS })
      .toBe(Number(WIDE_SIDE));
    await expectHistory({ undo: "Einstellungen ändern", redo: null });
    expect(changedFiles(before)).toEqual([`objects/${WALL}/${FRAME}.json`]);
    // The field shows what was typed, then the same from the project, never the old value again.
    await expect.poll(() => left.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(WIDE_SIDE);
    await savePicture("4a-infobox-des-rahmens");
    expect(await left.getValue()).toBe(WIDE_SIDE);
  });

  await step("Strg+T opens the settings dialog of the frame with the same values; „Host auswählen“ there selects the window", async () => {
    // The key must not go to the field of the infobox.
    await chooseInList(FRAME);
    await browser().keys([Key.Ctrl, "t"]);
    const dialog = browser().$("dialog[open]");
    const host = dialog.$(`[role="group"][aria-label="Host ${WINDOW}"]`);
    await host.waitForDisplayed();
    const left = dialog.$('input[aria-label="Ansichtsbreite links (m)"]');
    await left.waitForDisplayed();
    expect(Number(await left.getValue())).toBe(Number(WIDE_SIDE));
    await savePicture("4b-einstellungen-des-rahmens");
    await host.$("button=Host auswählen").click();
    await dialog.waitForExist({ reverse: true });
    await expectHint(WINDOW);
  });

  await step("the wall moved 1 m up takes everything along: only its own file changes", async () => {
    const before = objectFiles();
    await startMoving(START.y);
    await typeWay("1", "90");
    await expectHistory({ undo: "Verschieben", redo: null });
    expectAxisAt(WALL, MOVED_Y);
    expect(changedFiles(before)).toEqual([`objects/${WALL}/object.json`]);
    await showAll();
    await savePicture("4c-wand-verschoben");
  });

  await step("the wall copied with Strg 3 m below: a chain of its own with new IDs, nested the same way", async () => {
    const before = objectFiles();
    await startMoving(MOVED_Y);
    // Strg pressed once makes the next target a copy.
    await browser().keys([Key.Ctrl]);
    await typeWay("3", "270");
    await expectHistory({ undo: "Kopieren", redo: null });
    await expectHint(/Bauteile ausgewählt$/);

    expectAxisAt(copyOf(WALL), COPY_Y);
    const originals = [WINDOW, DOOR, FRAME, FITTING];
    expect(hostsIn(copyOf(WALL), originals.map(copyOf))).toEqual([WALL, WALL, WINDOW, FRAME].map(copyOf));
    for (const id of originals) {
      expect(component(copyOf(WALL), copyOf(id)).parameters, `the values of ${copyOf(id)}`).toEqual(
        component(WALL, id).parameters,
      );
    }
    // The originals stay as they are.
    expect(objectFiles()).toMatchObject(before);
    expect(Object.keys(objectFiles())).toHaveLength(2 * Object.keys(before).length);
    await chooseInList(copyOf(FITTING));
    await showAll();
    await savePicture("4d-wand-mit-inhalt-kopiert");
  });

  await step("Strg+M mirrors the wall about its middle: window and door change places, the wide side of the promoted frame is on the right, the copy stays", async () => {
    const window = component(WALL, WINDOW);
    const door = component(WALL, DOOR);
    const widths = frameWidths(WALL, FRAME);
    const copies = filesOf(copyOf(WALL));

    const plan = await floorPlan().getElement();
    await chooseInList(WALL);
    await expectWallInfobox();
    await browser().keys([Key.Ctrl, "m"]);
    await expectHint("Ersten Punkt der Spiegelachse klicken, Escape bricht ab.");
    const view = await viewShowing(plan, MIRROR_AXIS);
    await clickPoints(plan, offsetOf(view, MIRROR_AXIS[0]));
    await expectHint("Zweiten Punkt der Spiegelachse klicken, Escape bricht ab.");
    await clickPoints(plan, offsetOf(view, MIRROR_AXIS[1]));
    await expectHistory({ undo: "Spiegeln", redo: null });

    // About its middle, with its ends swapped, the wall itself lies where it was.
    expectAxisAt(WALL, MOVED_Y);
    for (const before of [window, door]) {
      expect(centreOf(component(WALL, before.id)), `the place of ${before.id}`).toBeCloseTo(
        LENGTH - centreOf(before),
        6,
      );
    }
    expect(component(WALL, DOOR).parameters.hingeSide).not.toBe(door.parameters.hingeSide);
    expect(frameWidths(WALL, FRAME)).toEqual({ ...widths, left: widths?.right, right: widths?.left });
    expect(frameWidths(WALL, FRAME)?.right).toBe(Number(WIDE_SIDE));
    expect(filesOf(copyOf(WALL))).toEqual(copies);
    await showAll();
    await savePicture("4e-wand-gespiegelt-ueber-ihrer-kopie");
    await openThreeD();
    await savePicture("4f-wand-gespiegelt-3d");
    await openPlan();
  });

  await step("5. „Detail zurücknehmen“ is greyed out while the fitting sits in the frame, and says how to go on", async () => {
    const reason = `In ${FRAME} sitzt noch ${FITTING}: erst mit „Aus Block lösen“ herausnehmen.`;
    await chooseInList(FRAME);
    const command = commandButton(browser(), "Detail zurücknehmen");
    await expect.poll(() => command.getAttribute("title"), { timeout: WAIT_TIMEOUT_MS }).toBe(reason);
    expect(await command.isEnabled()).toBe(false);

    // The infobox of the frame moves the panels down: the right click goes to where the row is then.
    await expectFrameInfobox();
    await expectRowAtRest(FRAME);
    await listRow(FRAME).click({ button: "right" });
    const entry = browser().$(".context-menu").$("button=Detail zurücknehmen");
    await entry.waitForDisplayed();
    expect(await entry.getAttribute("aria-disabled")).toBe("true");
    expect(await entry.getAttribute("title")).toBe(reason);
    expect(await browser().$(".context-menu").getText()).toContain(reason);
    // The menu lies inside the window, also at its right edge.
    expect(
      await browser().execute(() => {
        const { left, right, bottom } = document.querySelector(".context-menu")!.getBoundingClientRect();
        return left >= 0 && right <= window.innerWidth && bottom <= window.innerHeight;
      }),
      "the menu lies inside the window",
    ).toBe(true);
    await savePicture("5a-zuruecknehmen-gesperrt");
    await browser().keys(Key.Escape);
    await browser().$(".context-menu").waitForExist({ reverse: true });
  });

  await step("„Aus Block lösen“, then „Detail zurücknehmen“: the values are in the window again; „Rückgängig“ twice brings the chain back", async () => {
    const before = objectFiles();
    const frame = component(WALL, FRAME).parameters.frame;
    await chooseInList(FITTING);
    await runCommand("Aus Block lösen");
    await expectHistory({ undo: "Aus Block lösen", redo: null });
    const alone = readRecord<Component>(`objects/${FITTING}/object.json`);
    expect(alone.role).toBe("block");
    expect(alone.references.hostRef).toBeUndefined();
    await savePicture("5b-beschlag-geloest");

    await chooseInList(FRAME);
    await runCommand("Detail zurücknehmen");
    await expectHistory({ undo: "Detail zurücknehmen", redo: null });
    await expectHint(WINDOW);
    expect(Object.keys(objectFiles())).not.toContain(`objects/${WALL}/${FRAME}.json`);
    expect(component(WALL, WINDOW).parameters.frame).toEqual(frame);
    const right = infobox().$('input[aria-label="Ansichtsbreite rechts"]');
    await expect.poll(() => right.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(WIDE_SIDE);
    // No value the kernel wrote is marked as invalid.
    expect(await infobox().$$('[aria-invalid="true"]').length).toBe(0);
    await right.scrollIntoView();
    await savePicture("5c-werte-wieder-im-fenster");

    await commandButton(browser(), "Rückgängig").click();
    await expectHistory({ undo: "Aus Block lösen", redo: "Detail zurücknehmen" });
    await commandButton(browser(), "Rückgängig").click();
    await expectHistory({ undo: "Spiegeln", redo: "Aus Block lösen" });
    expect(objectFiles()).toEqual(before);
    await expectChain();
  });

  await step("6. „Löschen“ of the wall deletes the whole chain, one entry per level in the Working Changes; „Rückgängig“ brings back every file byte for byte", async () => {
    await modelCommit("Beschlag im Rahmen des Fensters");
    const before = projectFiles();
    await chooseInList(WALL);
    await showAll();
    await savePicture("6a-vor-dem-loeschen");
    await browser().keys(Key.Delete);
    await expectHistory({ undo: "Löschen", redo: null });
    expect(filesOf(WALL)).toEqual({});
    expect(Object.keys(filesOf(copyOf(WALL)))).toHaveLength(5);
    for (const [entry, level] of [
      [`Wand ${WALL}`, "1"],
      [`Fenster ${WINDOW} in ${WALL}`, "2"],
      [`Detail ${FRAME} in ${WINDOW}`, "3"],
      [`Freiform ${FITTING} in ${FRAME}`, "4"],
    ] as const) {
      expect(await (await expectChange(entry)).getAttribute("aria-level"), entry).toBe(level);
    }
    await saveChangesPicture("6b-wand-mit-allem-geloescht");

    await commandButton(browser(), "Rückgängig").click();
    await expect
      .poll(() => commandButton(browser(), "Wiederholen").getAttribute("title"), { timeout: WAIT_TIMEOUT_MS })
      .toBe("Wiederholen: Löschen (Strg+Shift+Z)");
    expect(projectFiles()).toEqual(before);
    expect(git("status", "--porcelain")).toBe("");
    await expectChain();
    await savePicture("6c-rueckgaengig-alles-wieder-da");
    await openThreeD();
    await savePicture("6d-alles-wieder-da-3d");
  });

  passed = true;
});

/** The parts of the file of a component the demo reads. */
interface Component {
  id: string;
  type: string;
  role: string;
  name?: string;
  references: { hostRef?: string };
  parameters: Record<string, unknown>;
}

/** The parts of the project state the demo reads. */
interface State {
  scenes: {
    outlines: { points: [number, number][] }[];
    lines: { points: [number, number][] }[];
  }[];
  allStoreysScene: { meshes: { entityId: string; meshKey: string }[] };
}

/** The Subblock `id` from its file in the folder of the wall `wall`. */
function component(wall: string, id: string): Component {
  return readRecord<Component>(`objects/${wall}/${id}.json`);
}

/** The ID the copy of `id` gets: every counter stands at 1 before it. */
function copyOf(id: string): string {
  return id.replace(/-001$/, "-002");
}

/** The hosts of the Subblocks `ids` in the folder of the wall `wall`. */
function hostsIn(wall: string, ids: readonly string[]): (string | undefined)[] {
  return ids.map((id) => component(wall, id).references.hostRef);
}

/** The widths of the sides of the promoted frame `id`; `undefined` while they are coupled. */
function frameWidths(wall: string, id: string): Record<string, number> | undefined {
  return (component(wall, id).parameters.frame as { widths?: Record<string, number> }).widths;
}

/** How far the middle of the window or door `opening` lies from the start of its wall. */
function centreOf(opening: Component): number {
  return (opening.parameters.opening as { centerDistanceAlongHost: number }).centerDistanceAlongHost;
}

/** Checks that the wall `id` runs as drawn, at the height `y` of the plan. */
function expectAxisAt(id: string, y: number): void {
  const [start, end] = axisOf(id);
  expect(start[0]).toBeCloseTo(START.x, 6);
  expect(start[1]).toBeCloseTo(y, 6);
  expect(end[0]).toBeCloseTo(END.x, 6);
  expect(end[1]).toBeCloseTo(y, 6);
}

/** Every file of the project outside `.git/` and the cache, by its path with „/“, sorted. */
function projectFiles(): Record<string, string> {
  return Object.fromEntries(
    Object.entries(folderContents())
      .map(([file, text]) => [file.split(path.sep).join("/"), text] as const)
      .filter(([file]) => !file.startsWith(".cache/"))
      .sort(([left], [right]) => (left < right ? -1 : 1)),
  );
}

/** Those of {@link projectFiles} that hold components. */
function objectFiles(): Record<string, string> {
  return filesBelow("objects/");
}

/** The files in the folder of the wall `wall`. */
function filesOf(wall: string): Record<string, string> {
  return filesBelow(`objects/${wall}/`);
}

function filesBelow(folder: string): Record<string, string> {
  return Object.fromEntries(Object.entries(projectFiles()).filter(([file]) => file.startsWith(folder)));
}

/** The files of components that are not as in `before`: changed, new or gone. */
function changedFiles(before: Record<string, string>): string[] {
  const after = objectFiles();
  return [...new Set([...Object.keys(before), ...Object.keys(after)])]
    .filter((file) => before[file] !== after[file])
    .sort();
}

/**
 * Writes the file of the fitting, a Freiform on the Layer of the wall, and its counter, as another
 * program would.
 */
function writeFitting(): void {
  writeRecord(`objects/${FITTING}/object.json`, {
    id: FITTING,
    recordSchemaVersion: 1,
    type: "freeform",
    role: "block",
    name: "Beschlag",
    layerRef: wallRecord(WALL).layerRef,
    references: { baseStorey: "storey-ground" },
    placement: { coordinateFrame: "project" },
    parameters: { size: [0.03, 0.02, 0.12] },
  });
  const counters = readRecord<{ counters: Record<string, number> }>("id-counters.json");
  writeRecord("id-counters.json", { ...counters, counters: { ...counters.counters, freeform: 1 } });
}

/** Writes `record` to `relativePath` in the project folder, laid out as Formwerk does. */
function writeRecord(relativePath: string, record: object): void {
  const file = path.join(projectFolder, relativePath);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, `${JSON.stringify(record, null, 2)}\n`);
}

/**
 * What the plan and the tab 3D draw, whichever component it belongs to: the lines and outlines of
 * the Erdgeschoss and the bodies. Fördern gives the meshes new keys, but not another shape.
 */
async function drawing(): Promise<unknown> {
  const state = await projectState<State>();
  const { meshes } = state.allStoreysScene;
  const bodies = (await geometriesOf(meshes)).map((mesh, index) => ({
    entityId: meshes[index].entityId,
    positions: [...mesh.positions],
    indices: [...mesh.indices],
    edges: [...mesh.edges],
    groups: mesh.groups,
  }));
  const shapes = (list: readonly { points: [number, number][] }[]) =>
    list.map(({ points }) => JSON.stringify(points)).sort();
  return {
    bodies: bodies.sort((left, right) => (left.entityId < right.entityId ? -1 : 1)),
    lines: shapes(state.scenes[0].lines),
    outlines: shapes(state.scenes[0].outlines),
  };
}

/** A picture of the window as it is now, under {@link PICTURES}, without the API key. */
async function savePicture(name: string): Promise<void> {
  await coverApiKeys();
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}

/**
 * Covers the state of each API key in the head of the KI-Chat, which names the last characters of
 * the real key of who runs the demo: pictures go to others. Only the view hides it, the accounts
 * stay as they are. The sheet stays in the document, so that the record of a failed step has it too.
 */
async function coverApiKeys(): Promise<void> {
  const text = await browser().execute((rule) => {
    const covers = (sheet: CSSStyleSheet) =>
      Array.from(sheet.cssRules).some(({ cssText }) => cssText === rule);
    if (!document.adoptedStyleSheets.some(covers)) {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(rule);
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    }
    // Only what is visible.
    return document.body.innerText;
  }, ".ai-chat-connection-state { visibility: hidden; }");
  expect(text, "the window shows an API key").not.toContain("••••");
}

/**
 * A picture with room for the Working Changes: the left panel wider and the history low, by the
 * arrow keys on their separators, and both as before afterwards.
 */
async function saveChangesPicture(name: string): Promise<void> {
  const step = async (label: string, key: string, times: number) => {
    const separator = browser().$(`[role="separator"][aria-label="${label}"]`);
    await browser().execute((line) => (line as unknown as HTMLElement).focus(), await separator.getElement());
    await browser().keys(Array.from({ length: times }, () => key));
  };
  const history = browser().$('[role="separator"][aria-label="Höhe des Verlaufs"]');
  const [height, lowest] = [
    Number(await history.getAttribute("aria-valuenow")),
    Number(await history.getAttribute("aria-valuemin")),
  ];
  const lower = Math.floor((height - lowest) / 10);
  await step("Breite des linken Panels", Key.ArrowRight, 12);
  await step("Höhe des Verlaufs", Key.ArrowDown, lower);
  await gitPanel().$('ul[aria-label="Working Changes"]').scrollIntoView();
  await savePicture(name);
  await step("Höhe des Verlaufs", Key.ArrowUp, lower);
  await step("Breite des linken Panels", Key.ArrowLeft, 12);
}

/** Waits until the project is open with its floor plan. */
async function expectOpen(): Promise<void> {
  await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
  await floorPlan().waitForDisplayed();
}

/** Switches „Rasterfang“ on, unless it is: clicks then land on the grid of 0.1 m. */
async function switchGridSnapOn(): Promise<void> {
  const gridSnap = snapButton(browser(), "Rasterfang");
  if ((await gridSnap.getAttribute("aria-pressed")) !== "true") {
    await gridSnap.click();
  }
  expect(await gridSnap.getAttribute("aria-pressed")).toBe("true");
}

/** Shows the tab 3D and waits until it has drawn the model. */
async function openThreeD(): Promise<void> {
  await browser().$("button.shell-tab*=3D").click();
  const view = await browser().$('[role="img"][aria-label="3D"]').getElement();
  await view.waitForDisplayed();
  await expect
    .poll(() => drawnShare(view), { timeout: WAIT_TIMEOUT_MS, message: "the tab 3D shows no model" })
    .toBeGreaterThan(0.02);
}

/** The share of the pixels of `view` that are not as its top left corner, 0 for an empty view. */
async function drawnShare(view: WebdriverIO.Element): Promise<number> {
  const picture = await browser().takeElementScreenshot(view.elementId);
  return browser().execute(async (png) => {
    const image = new Image();
    image.src = `data:image/png;base64,${png}`;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    let drawn = 0;
    for (let at = 0; at < data.length; at += 4) {
      if (data[at] !== data[0] || data[at + 1] !== data[1] || data[at + 2] !== data[2]) {
        drawn += 1;
      }
    }
    return drawn / (image.width * image.height);
  }, picture);
}

/** Shows the tab of the floor plan. */
async function openPlan(): Promise<void> {
  await browser().$("button.shell-tab*=Grundriss Erdgeschoss").click();
  await floorPlan().waitForDisplayed();
}

/** „Alles zeigen“ at the floor plan. */
async function showAll(): Promise<void> {
  await browser().$(".floor-plan-navigation").$("button=Alles zeigen").click();
}

/** Runs the command `name` of the topbar, once the selection allows it. */
async function runCommand(name: string): Promise<void> {
  const command = commandButton(browser(), name);
  await command.waitForEnabled();
  await command.click();
}

/** The infobox under the topbar. */
function infobox(): ChainablePromiseElement {
  return browser().$('[role="group"][aria-label="Infobox"]');
}

/** Waits for the infobox of the promoted frame, and returns its line of the host. */
async function expectFrameInfobox(): Promise<WebdriverIO.Element> {
  const host = infobox().$(`[role="group"][aria-label="Host ${WINDOW}"]`);
  await host.waitForDisplayed();
  return host.getElement();
}

/** Waits for the infobox of a wall, which moves the plan (#430): it is measured after that. */
async function expectWallInfobox(): Promise<void> {
  await infobox().$('input[aria-label="Dicke"]').waitForDisplayed();
}

/** The row of the component `id` in the Bauteil-Liste, by its tooltip „ID (type)“. */
function listRow(id: string): ChainablePromiseElement {
  return browser().$(`.component-list button.component-list-row[title^="${id} "]`);
}

/** Waits until the row of the component `id` is at the same place twice in a row. */
async function expectRowAtRest(id: string): Promise<void> {
  let last: number | undefined;
  await browser().waitUntil(
    async () => {
      const y = await listRow(id).getLocation("y");
      const atRest = y === last;
      last = y;
      return atRest;
    },
    { interval: 200, timeoutMsg: `the row of ${id} in the Bauteil-Liste does not come to rest` },
  );
}

/** Selects the component `id` with a click on its row, until the hint text shows it. */
async function chooseInList(id: string): Promise<void> {
  await listRow(id).waitForExist();
  await browser().waitUntil(
    async () => {
      await listRow(id).click();
      return (await browser().$(".statusbar-hint").getText()) === id;
    },
    { timeoutMsg: `a click on ${id} in the Bauteil-Liste does not show it in the status bar` },
  );
}

/** The rows of the Bauteil-Liste from the top, with their level: 1 for what sits in nothing. */
async function listed(): Promise<{ level: number; title: string; name: string }[]> {
  return browser().execute(() =>
    Array.from(document.querySelectorAll(".component-list button.component-list-row")).map((row) => ({
      level: Number(row.closest("li.component-list-item")?.getAttribute("aria-level")),
      title: row.getAttribute("title") ?? "",
      name: row.textContent ?? "",
    })),
  );
}

/** Waits until the Bauteil-Liste shows the chain of the wall down to the fitting. */
async function expectChain(): Promise<void> {
  const titles = CHAIN.map(({ title }) => title);
  await expect
    .poll(async () => (await listed()).filter(({ title }) => titles.includes(title)), {
      timeout: WAIT_TIMEOUT_MS,
    })
    .toEqual(CHAIN);
}

/** Waits for the entry of the Working Changes with the title `entry`, and returns it. */
async function expectChange(entry: string): Promise<WebdriverIO.Element> {
  const row = gitPanel().$(`ul[aria-label="Working Changes"] li[aria-label="${entry}"]`);
  await row.waitForDisplayed();
  return row.getElement();
}

/** Selects the wall at `y` and starts „Verschieben“ with a click on its body. */
async function startMoving(y: number): Promise<void> {
  const plan = await floorPlan().getElement();
  await chooseInList(WALL);
  await expectWallInfobox();
  const view = await viewShowing(plan, [onBody(y)]);
  await plan.click(offsetOf(view, onBody(y)));
  await expectHint("Zielpunkt klicken, Escape bricht ab.");
}

/** Types the way of a move at the pointer: the first digit opens „Länge“, Tab goes to „Winkel“. */
async function typeWay(length: string, angle: string): Promise<void> {
  await movePointer(await floorPlan().getElement(), { x: 40, y: 40 });
  await browser().keys([...length]);
  await browser().keys(Key.Tab);
  await browser().keys([...angle]);
  await browser().keys(Key.Enter);
}

/** How close to its edge a point of the plan may lie for a click. */
const EDGE_PIXELS = 40;

/** What `plan` shows once `points` lie in it: the wheel over the middle zooms out until they do. */
async function viewShowing(plan: WebdriverIO.Element, points: readonly PlanPoint[]): Promise<PlanFrame> {
  for (let zoomedOut = 0; ; zoomedOut += 1) {
    const { width, height } = await plan.getSize();
    const view = await readFrame(plan);
    const inside = points.every((point) => {
      const offset = offsetOf(view, point);
      return Math.abs(offset.x) < width / 2 - EDGE_PIXELS && Math.abs(offset.y) < height / 2 - EDGE_PIXELS;
    });
    if (inside) {
      return view;
    }
    if (zoomedOut === 10) {
      throw new Error(`the plan does not show ${JSON.stringify(points)} at ${JSON.stringify(view)}`);
    }
    // The pause lets the plan draw the new scale before the pointer measures it.
    await browser().action("wheel").scroll({ origin: plan, x: 0, y: 0, deltaY: 300 }).pause(150).perform();
  }
}

/** The offset in px from the middle of a plan that shows `view` to the point `point`. */
function offsetOf(view: PlanFrame, point: PlanPoint): { x: number; y: number } {
  return {
    x: Math.round((point.x - view.x) * view.pixelsPerMetre),
    // Up in the plan is down on the screen.
    y: Math.round((view.y - point.y) * view.pixelsPerMetre),
  };
}
