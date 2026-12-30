/**
 * End-to-end test of the „Fertig, wenn“ demo of M5.3 in the running desktop app (ADR 0001,
 * Seam D, #563): two gardens from before the Freiform was a kind of its own, built with Git from
 * the fixture `old-freeform`, played through:
 *
 * 1. „Garten“, with the branches `main` and `variante`, both with the old Freiform
 *    `generic-001`: opening it makes the commit „Freiform umgestellt“ on each branch, with the
 *    same new ID `freeform-001` on both (#553), then „Grundriss-Views anlegen“ (#579).
 * 2. the Freiform in the Bauteil-Liste and as a hit of *Suchen & Auswählen* („Typ ist
 *    Freiform“), which selects it: the hint text has its ID, the infobox the one it had before
 *    (#554); the comment and the note written for `#generic-001` show `#freeform-001`, and a
 *    click there selects it as well.
 * 3. the project opened a second time: no further commit.
 * 4. „Gartenhaus“, with a change in the working folder: the question names just „das neue
 *    Format“; „Erst committen…“ keeps the change in a Model Commit, then the branch is migrated.
 * 5. „Fenster“ and „Tür“ show their Voreinstellung in the infobox while the tool is on, the
 *    Methode first (#555, #556): another „Breite“ there holds for the opening set next, in its
 *    file and in its infobox.
 * 6. „Wand“ and „Decke“ start with the Methode as well; the slab brings its Pet Palette.
 *
 * What it reads outside the window it reads from the project folder and from Git. A Freiform has
 * no body in the scene, so no view shows it: the demo selects it in the panels, not in the plan. The
 * pictures of the steps go to `target/demo-m5-3/`. Each step fails the test if it does not work.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the other demos, the projects live in a temporary folder.
 */

import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
  methodButton,
  panelSwitch,
  titleBar,
  type ToolName,
} from "./shellButtons";
import { step } from "./step";
import {
  WAIT_TIMEOUT_MS,
  bindDemo,
  browser,
  chooseTool,
  clickPoints,
  expectHint,
  expectHistory,
  expectWallCount,
  floorPlan,
  git,
  movePointer,
  readRecord,
  selectAt,
  typeOver,
} from "./support";

/** A project in the old format: a wall „Gartenmauer“, a Freiform, an Objekt, a comment, a note. */
const FIXTURE = fileURLToPath(new URL("../../fixtures/old-freeform/", import.meta.url));

/** Where the pictures of the steps go, under Cargo's target folder, which Git ignores. */
const PICTURES = fileURLToPath(new URL("../../target/demo-m5-3/", import.meta.url));

/** The two projects, by their names, which are those of their folders too. */
const GARDEN = "Garten";
const GARDEN_HOUSE = "Gartenhaus";

/** The author of the commits, set in the repositories of the projects as in the demo of M1. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

const MAIN = "main";
const VARIANT = "variante";
const FIRST_COMMIT = "Projekt angelegt";
const VARIANT_COMMIT = "Hochbeet statt Trog";
const MIGRATED = "Freiform umgestellt";
/** The commit that follows it: the fixture is from before the Views too (#579). */
const VIEWS_COMMIT = "Grundriss-Views anlegen";
const KEPT_COMMIT = "Trog heißt Kräuterbeet";
const LAST_COMMIT = "Gartenhaus mit Fenster und Tür";

/** The Freiform before and after the migration, and the line of the commit that says so. */
const OLD_ID = "generic-001";
const NEW_ID = "freeform-001";
const RENAMED = `- ${OLD_ID} heißt jetzt ${NEW_ID}`;
const OBJECTS_AFTER = [NEW_ID, "generic-002", "wall-001"];

/** The name of the Freiform on `main`, on `variante` and in the working folder of step 4. */
const TROUGH = "Pflanzentrog";
const RAISED_BED = "Hochbeet";
const HERB_BED = "Kräuterbeet";

/** The wall of the fixture runs from (0, 0) to (4, 0). */
const GARDEN_WALL = "wall-001";

/** A point in the plan, x and y in metres. */
interface PlanPoint {
  x: number;
  y: number;
}

/**
 * An opening set in step 5 with its tool: where it goes, the side of the second click, the hint
 * between the two, and its „Breite“ of the Voreinstellung before and after the change.
 */
interface NextOpening {
  tool: Extract<ToolName, "Fenster" | "Tür">;
  kind: "window" | "door";
  id: string;
  at: PlanPoint;
  side: PlanPoint;
  /** In the hole beside its middle, off the hotspots. */
  inHole: PlanPoint;
  hint: RegExp;
  undo: string;
  standard: string;
  width: string;
}

const WINDOW: NextOpening = {
  tool: "Fenster",
  kind: "window",
  id: "window-001",
  at: { x: 1, y: 0 },
  side: { x: 1, y: -0.6 },
  inHole: { x: 1.2, y: -0.04 },
  hint: /auf die Außenseite der Wand klicken/,
  undo: "Fenster anlegen",
  standard: "1.00",
  width: "1.60",
};
const DOOR: NextOpening = {
  tool: "Tür",
  kind: "door",
  id: "door-001",
  at: { x: 3, y: 0 },
  side: { x: 2.8, y: -0.6 },
  inHole: { x: 3.2, y: -0.04 },
  hint: /in den Quadranten des Aufschlags klicken/,
  undo: "Tür anlegen",
  standard: "1.00",
  width: "1.20",
};

/** The garden house beside the wall, and its slab, which reaches 2.5 m out to the south. */
const HOUSE: readonly [PlanPoint, PlanPoint] = [{ x: 5, y: 1 }, { x: 8, y: 3.5 }];
const SLAB: readonly [PlanPoint, PlanPoint] = [{ x: 4.8, y: -1.5 }, { x: 8.2, y: 3.7 }];
const SLAB_ID = "slab-001";
/** On the slab in front of the house, off the hotspots at the corners and middles of its edges. */
const ON_TERRACE: PlanPoint = { x: 5.9, y: -0.5 };

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-m5-3-"));
  rmSync(PICTURES, { recursive: true, force: true });
  mkdirSync(PICTURES, { recursive: true });
  // An empty global Git configuration for the test's own Git calls.
  writeFileSync(path.join(temporary, "gitconfig"), "");
  oldProject(GARDEN_HOUSE);
  oldProject(GARDEN);
  // `variante` is in the ID system of ADR 0019 (it has a Branch Code): only its Freiform is old.
  git("checkout", "-q", "-b", VARIANT);
  writeRecord("branch-codes.json", { recordSchemaVersion: 1, type: "branchCodes", codes: { [VARIANT]: "VA" } });
  renameFreeform(OLD_ID, RAISED_BED);
  commitAll(VARIANT_COMMIT);
  git("checkout", "-q", MAIN);
  await start(GARDEN);
});

afterAll(async () => {
  await app?.close();
  if (passed) {
    rmSync(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else if (temporary !== "") {
    console.log(`The temporary folder stays for a look: ${temporary}`);
  }
});

test("the demo of M5.3: an old Freiform is freeform-001 on every branch after opening, once and with a question for Working Changes; Fenster and Tür show their Voreinstellung in the infobox, and its change holds for the next opening", async () => {
  await step(`1. „Projekt öffnen“ with an old Freiform on ${MAIN} and ${VARIANT}: each branch gets the commit „${MIGRATED}“, with the same ID ${NEW_ID}`, async () => {
    expect(objectsOn(MAIN)).toEqual([OLD_ID, "generic-002", "wall-001"]);
    expect(objectsOn(VARIANT)).toEqual([OLD_ID, "generic-002", "wall-001"]);

    await browser().$("button=Projekt öffnen").click();
    await expectOpen(GARDEN);

    expect(titlesOn(MAIN)).toEqual([VIEWS_COMMIT, MIGRATED, FIRST_COMMIT]);
    expect(titlesOn(VARIANT)).toEqual([VIEWS_COMMIT, MIGRATED, VARIANT_COMMIT, FIRST_COMMIT]);
    for (const [branch, name] of [
      [MAIN, TROUGH],
      [VARIANT, RAISED_BED],
    ] as const) {
      expect(git("log", "-1", "--format=%b", `${branch}~1`).trim(), branch).toBe(RENAMED);
      expect(objectsOn(branch), branch).toEqual(OBJECTS_AFTER);
      // The box itself is the one from before, with its name on the branch.
      expect(JSON.parse(git("show", `${branch}:objects/${NEW_ID}/object.json`)), branch).toMatchObject({
        id: NEW_ID,
        type: "freeform",
        name,
        placement: { origin: [1, 2, 0] },
        parameters: { size: [2, 0.5, 0.75], bepflanzung: "Lavendel" },
      });
    }
    // Nothing was checked out, and nothing is left to commit.
    expect(git("branch", "--show-current").trim()).toBe(MAIN);
    expect(git("status", "--porcelain")).toBe("");

    await chooseLeftTab(browser(), "Git");
    // The Verlauf shows every branch: one such commit on each.
    const commits = gitPanel().$('ol[aria-label="Verlauf"]').$$(`button.git-commit-head=${MIGRATED}`);
    await expect.poll(() => commits.length, { timeout: WAIT_TIMEOUT_MS }).toBe(2);
    await commits[0].click();
    await expect
      .poll(() => gitPanel().$(".git-commit-details").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toContain(RENAMED);
    await savePicture("1a-freiform-umgestellt-im-verlauf");
  });

  await step(`the Bauteil-Liste shows the Freiform as ${NEW_ID} on both branches: „${TROUGH}“ on ${MAIN}, „${RAISED_BED}“ on ${VARIANT}`, async () => {
    await chooseRightTab(browser(), "KI");
    await switchTo(VARIANT);
    await expectListed(RAISED_BED);
    await savePicture("1b-variante-hochbeet");
    await switchTo(MAIN);
    await expectListed(TROUGH);
    await savePicture("1c-main-pflanzentrog");
  });

  await step(`2. „Suchen & Auswählen“ with „Typ ist Freiform“ selects it: 1 Treffer, ${NEW_ID} in the hint text, „Früher“ ${OLD_ID} in the infobox`, async () => {
    const panel = await openPanel("Suchen & Auswählen", ".find-select");
    const type = panel.$('ol[aria-label="Kriterien"]').$('select[aria-label="Wert"]');
    await type.selectByVisibleText("Freiform");
    expect(await panel.$('ol[aria-label="Kriterien"]').$('select[aria-label="Feld"]').$("option:checked").getText()).toBe(
      "Typ",
    );
    await panel.$("button=Auswählen").click();
    await expect
      .poll(() => panel.$(".find-select-hits").getText(), { timeout: WAIT_TIMEOUT_MS })
      .toBe("1 Treffer");
    await expectHint(NEW_ID);
    const earlier = browser().$('[role="group"][aria-label="Infobox"] [role="group"][aria-label="Früher"]');
    await expect.poll(() => earlier.getText(), { timeout: WAIT_TIMEOUT_MS }).toContain(OLD_ID);
    await savePicture("2a-suchen-und-auswaehlen");
    await browser().keys(Key.Escape);
    await expectHint("Bereit.");
  });

  await step(`the comment and the note written for #${OLD_ID} show #${NEW_ID} with „früher ${OLD_ID}“; their texts stay as written`, async () => {
    const comments = await openPanel("Kommentare", "ul.comments-threads");
    expect(await comments.$(".comment-thread-components").getText()).toBe(NEW_ID);
    await expectLink(comments);
    await comments.scrollIntoView();
    await savePicture("2b-kommentar");

    const notes = await openPanel("Notizblock", ".notes");
    await notes.$("button.notes-item").click();
    const references = notes.$('p[aria-label="Verweise im Text"]');
    await references.waitForDisplayed();
    await expectLink(references);
    await references.scrollIntoView();
    await references.$("button.ai-ref-link").click();
    await expectHint(NEW_ID);
    await savePicture("2c-notiz");

    const comment = readRecord<{ references: { objectRefs: string[] } }>("comments/comment-001.json");
    expect(comment.references.objectRefs).toEqual([NEW_ID]);
    expect(JSON.stringify(comment)).toContain(`#${OLD_ID}`);
    expect(readRecord<{ text: string }>("notes/note-001.json").text).toContain(`#${OLD_ID}`);
  });

  await step("3. „Projekt schließen“ and opened again from „Zuletzt verwendet“: no further commit on either branch", async () => {
    const tips = git("rev-parse", MAIN, VARIANT);
    await chooseFromMenu(browser(), "Projekt", "Projekt schließen");
    const recent = browser().$(`.recent-project-name=${GARDEN}`);
    await recent.waitForDisplayed();
    await recent.click();
    await expectOpen(GARDEN);

    expect(git("rev-parse", MAIN, VARIANT)).toBe(tips);
    expect(git("status", "--porcelain")).toBe("");
    await chooseLeftTab(browser(), "Git");
    await gitPanel().$('ol[aria-label="Verlauf"]').waitForDisplayed();
    await savePicture("3-zweites-oeffnen");
  });

  await step("4. a project with a change in the working folder: the question names just „das neue Format“, and nothing is migrated before the answer", async () => {
    await app?.close();
    app = undefined;
    projectFolder = path.join(temporary, GARDEN_HOUSE);
    renameFreeform(OLD_ID, HERB_BED);
    await start(GARDEN_HOUSE);
    await browser().$("button=Projekt öffnen").click();

    const dialog = browser().$("dialog[open]");
    await dialog.waitForDisplayed();
    const text = await dialog.getText();
    expect(text).toContain("Du hast Änderungen, die nicht committet sind");
    expect(text).toContain(
      `Der Branch „${MAIN}“ wird auf das neue Format umgestellt. Die Änderungen im Projekt lassen sich vorher committen oder verwerfen.`,
    );
    // Each answer is whole inside the dialog, none cut off at its edge.
    const box = { ...(await dialog.getLocation()), ...(await dialog.getSize()) };
    for (const answer of ["Erst committen…", "Verwerfen und umstellen", "Abbrechen"]) {
      const button = dialog.$(`button=${answer}`);
      const { x } = await button.getLocation();
      const { width } = await button.getSize();
      expect(x, answer).toBeGreaterThanOrEqual(box.x);
      expect(x + width, answer).toBeLessThanOrEqual(box.x + box.width);
    }
    expect(titlesOn(MAIN)).toEqual([FIRST_COMMIT]);
    expect(readObject(OLD_ID).name).toBe(HERB_BED);
    await savePicture("4a-frage-vor-dem-umstellen");
  });

  await step(`„Erst committen…“: the Model Commit „${KEPT_COMMIT}“ keeps the change, then „${MIGRATED}“ follows by itself`, async () => {
    await browser().$("dialog[open]").$("button=Erst committen…").click();
    const title = browser().$("dialog[open] input");
    await title.waitForDisplayed();
    await title.setValue(KEPT_COMMIT);
    await browser().$("dialog[open]").$("button=Commit").click();

    await expect
      .poll(() => titlesOn(MAIN), { timeout: WAIT_TIMEOUT_MS })
      .toEqual([VIEWS_COMMIT, MIGRATED, KEPT_COMMIT, FIRST_COMMIT]);
    await browser().$("dialog[open]").waitForExist({ reverse: true });
    await expectOpen(GARDEN_HOUSE);
    // The commit before holds the change alone, in the old format; the migration took it along.
    expect(git("show", "--name-only", "--format=", `${MAIN}~2`).trim()).toBe(`objects/${OLD_ID}/object.json`);
    expect(readObject(NEW_ID)).toMatchObject({ type: "freeform", name: HERB_BED });
    expect(existsSync(path.join(projectFolder, "objects", OLD_ID))).toBe(false);
    expect(git("status", "--porcelain")).toBe("");

    await chooseLeftTab(browser(), "Git");
    await chooseRightTab(browser(), "KI");
    await expectListed(HERB_BED);
    await savePicture("4b-umgestellt-mit-der-aenderung");
  });

  for (const next of [WINDOW, DOOR]) {
    await step(`5. „${next.tool}“ shows its Voreinstellung in the infobox, the Methode first; „Breite“ ${next.standard} → ${next.width} is no Undo Step and holds for the next one in the wall`, async () => {
      const plan = await floorPlan();
      await chooseTool(next.tool);
      const width = infoboxField("Breite");
      await expect.poll(() => width.getValue(), { timeout: WAIT_TIMEOUT_MS }).toBe(next.standard);
      await expectMethodFirst(next.tool);
      await savePicture(`5-${next.kind}-a-voreinstellung`);

      const undo = await undoTitle();
      await typeOver(width, next.width);
      await browser().keys(Key.Enter);
      await expect
        .poll(() => savedPreset(next.kind, "width"), { timeout: WAIT_TIMEOUT_MS })
        .toBe(Number(next.width));
      expect(await width.getValue()).toBe(next.width);
      expect(await undoTitle()).toBe(undo);

      const view = await viewShowing(plan, [next.at, next.side]);
      await movePointer(plan, offsetOf(view, next.at));
      await expectHint(new RegExp(`${next.width}.*in die Wand klicken`));
      await savePicture(`5-${next.kind}-b-breite-geaendert`);
      await plan.click(offsetOf(view, next.at));
      await expectHint(next.hint);
      await plan.click(offsetOf(view, next.side));
      await expectHistory({ undo: next.undo, redo: null });

      const { opening } = readRecord<OpeningRecord>(`objects/${GARDEN_WALL}/${next.id}.json`).parameters;
      expect(opening.width).toBe(Number(next.width));
      // It goes where the pointer is, or to a snap within 0.1 m.
      expect(Math.abs(opening.centerDistanceAlongHost - next.at.x)).toBeLessThan(0.15);
      // The tool keeps the value for the one after it.
      expect(await width.getValue()).toBe(next.width);
    });

    await step(`the ${next.kind} selected: its infobox has the „Breite“ ${next.width}`, async () => {
      const plan = await floorPlan();
      await chooseTool("Auswahl");
      const view = await viewShowing(plan, [next.inHole]);
      await selectAt(plan, offsetOf(view, next.inHole), next.id);
      await expect
        .poll(() => infoboxField("Breite").getValue(), { timeout: WAIT_TIMEOUT_MS })
        .toBe(next.width);
      await savePicture(`5-${next.kind}-c-gesetzt`);
      await browser().keys(Key.Escape);
    });
  }

  await step("6. „Wand“ with „Rechteck“ draws the garden house, „Decke“ with „Rechteck“ its slab: the Methode comes first in both infoboxes", async () => {
    const plan = await floorPlan();
    await chooseTool("Wand");
    await expectMethodFirst("Wand");
    await methodButton(browser(), "Rechteck").click();
    let view = await viewShowing(plan, [...HOUSE, ...SLAB]);
    await clickPoints(plan, offsetOf(view, HOUSE[0]), offsetOf(view, HOUSE[1]));
    await expectWallCount(5);
    await expectHistory({ undo: "Wände anlegen", redo: null });
    await savePicture("6a-wand");

    await chooseTool("Decke");
    await expectMethodFirst("Decke");
    await methodButton(browser(), "Rechteck").click();
    view = await viewShowing(plan, SLAB);
    await clickPoints(plan, offsetOf(view, SLAB[0]), offsetOf(view, SLAB[1]));
    await expectHistory({ undo: "Decke anlegen", redo: null });
    expect(readObject(SLAB_ID).type).toBe("slab");
    await savePicture("6b-decke");
  });

  await step("a click on the body of the selected slab opens its Pet Palette", async () => {
    const plan = await floorPlan();
    await chooseTool("Auswahl");
    let view = await viewShowing(plan, [ON_TERRACE]);
    await selectAt(plan, offsetOf(view, ON_TERRACE), SLAB_ID);
    // The infobox moved the plan (#430).
    view = await viewShowing(plan, [ON_TERRACE]);
    await plan.click(offsetOf(view, ON_TERRACE));
    const palette = browser().$('[role="toolbar"][aria-label="Pet Palette"]');
    await palette.waitForDisplayed();
    for (const entry of ["Teilungslinie", "Gefälle"]) {
      expect(await palette.$(`button[aria-label="${entry}"]`).isDisplayed(), entry).toBe(true);
    }
    await savePicture("6c-pet-palette-der-decke");
    // The first Escape ends the action, the second drops the selection.
    await browser().keys(Key.Escape);
    await palette.waitForExist({ reverse: true });
    await browser().keys(Key.Escape);
  });

  await step("the tab 3D shows the garden house; a Model Commit records it, with nothing left to commit", async () => {
    await browser().$("button.shell-tab*=3D").click();
    await browser().$('[role="img"][aria-label="3D"]').waitForDisplayed();
    await modelCommit(LAST_COMMIT);
    expect(titlesOn(MAIN)).toEqual([LAST_COMMIT, VIEWS_COMMIT, MIGRATED, KEPT_COMMIT, FIRST_COMMIT]);
    expect(objectsOn(MAIN)).toEqual([
      NEW_ID,
      "generic-002",
      SLAB_ID,
      "wall-001",
      "wall-002",
      "wall-003",
      "wall-004",
      "wall-005",
    ]);
    await savePicture("6d-gartenhaus-in-3d");
  });

  passed = true;
});

/** The parts of the file of a window or door the demo reads. */
interface OpeningRecord {
  parameters: { opening: { centerDistanceAlongHost: number; width: number } };
}

/** The user-local folder of the app, the same for both starts. */
function userData(): string {
  return path.join(temporary, "user-data");
}

/** Starts the app, every folder dialog answering with the project `name`. */
async function start(name: string): Promise<void> {
  app = await startDesktopApp({
    pickedFolder: path.join(temporary, name),
    userDataFolder: userData(),
    webviewDataFolder: path.join(temporary, "webview"),
  });
}

/**
 * Makes the project `name` from the {@link FIXTURE}, a repository with one commit on `main`, and
 * goes on in it: {@link projectFolder} is its folder then.
 */
function oldProject(name: string): void {
  projectFolder = path.join(temporary, name);
  cpSync(FIXTURE, projectFolder, { recursive: true });
  const project = readRecord<Record<string, unknown>>("project.json");
  // Two projects with one ID would be one for the user-local data of the app.
  writeRecord("project.json", { ...project, id: `project-${name.toLowerCase()}`, name });
  writeFileSync(path.join(projectFolder, ".gitignore"), ".cache/\n");
  git("init", "-q", "-b", MAIN);
  git("config", "user.name", AUTHOR.name);
  git("config", "user.email", AUTHOR.email);
  git("config", "core.autocrlf", "false");
  commitAll(FIRST_COMMIT);
}

/** Commits everything in the project folder, by Git alone. */
function commitAll(message: string): void {
  git("add", "-A");
  git("commit", "-q", "-m", message);
}

/** Writes the Project Record at `relativePath`, as another program would. */
function writeRecord(relativePath: string, json: unknown): void {
  writeFileSync(path.join(projectFolder, relativePath), `${JSON.stringify(json, null, 2)}\n`);
}

/** Gives the Freiform `id` the name `name` in its file, as another program would. */
function renameFreeform(id: string, name: string): void {
  writeRecord(`objects/${id}/object.json`, { ...readObject(id), name });
}

/** The file of the component `id`, as JSON. */
function readObject(id: string): Record<string, unknown> {
  return readRecord<Record<string, unknown>>(`objects/${id}/object.json`);
}

/** The titles of the commits of `branch`, the newest first. */
function titlesOn(branch: string): string[] {
  return git("log", "--format=%s", branch).trim().split("\n");
}

/** The folders under `objects/` in the last commit of `branch`, sorted. */
function objectsOn(branch: string): string[] {
  return git("ls-tree", "--name-only", `${branch}:objects`).trim().split("\n").sort();
}

/** The value `key` of the Voreinstellung of `tool` in the user-local folder, if it is saved. */
function savedPreset(tool: string, key: string): unknown {
  const file = path.join(userData(), "tool-presets.json");
  if (!existsSync(file)) {
    return undefined;
  }
  return (JSON.parse(readFileSync(file, "utf8")) as Record<string, Record<string, unknown> | undefined>)[tool]?.[key];
}

/** Leaves a picture of the window as `name`.png in {@link PICTURES}. */
async function savePicture(name: string): Promise<void> {
  await browser().saveScreenshot(path.join(PICTURES, `${name}.png`));
}

/** Waits until the project `name` is open with its floor plan. */
async function expectOpen(name: string): Promise<void> {
  await titleBar(browser()).$(`h1=${name}`).waitForDisplayed();
  await floorPlan().waitForDisplayed();
}

/** The panel „Git“ at the left (#376). */
function gitPanel(): ChainablePromiseElement {
  return browser().$("aside.shell-left .git-panel");
}

/** A click on the branch `name` in the list of the branch button switches to it. */
async function switchTo(name: string): Promise<void> {
  const button = gitPanel().$("button.git-branch-button");
  await button.click();
  const branches = gitPanel().$('ul[role="listbox"][aria-label="Branches"]');
  await branches.waitForDisplayed();
  await branches.$(`li.git-branch-option*=${name}`).click();
  await expect
    .poll(() => button.getAttribute("aria-label"), { timeout: WAIT_TIMEOUT_MS })
    .toBe(`Aktueller Branch: ${name}`);
  expect(git("branch", "--show-current").trim()).toBe(name);
}

/** A Model Commit from the panel „Git“ (#374): `title` in its field, then „Commit“. */
async function modelCommit(title: string): Promise<void> {
  await gitPanel().$('input[aria-label="Titel"]').setValue(title);
  const commit = gitPanel().$("button.git-commit-button");
  await commit.waitForEnabled();
  await commit.click();
  await gitPanel().$(`p[role="status"]=Model Commit „${title}“ erstellt.`).waitForDisplayed();
  expect(git("status", "--porcelain")).toBe("");
}

/** Waits until the Bauteil-Liste has the Freiform as `name`, its new and old ID in the tooltip. */
async function expectListed(name: string): Promise<void> {
  const row = browser().$(".component-list").$(`button.component-list-row=${name}`);
  await row.waitForDisplayed();
  await row.scrollIntoView();
  await expect
    .poll(() => row.getAttribute("title"), { timeout: WAIT_TIMEOUT_MS })
    .toBe(`${NEW_ID} (freeform) · früher ${OLD_ID}`);
}

/**
 * The panel `name` of the tab „Panels“ at the right, whose content is `selector`; its switch
 * would hide it if it is there already.
 */
async function openPanel(name: string, selector: string): Promise<WebdriverIO.Element> {
  await chooseRightTab(browser(), "Panels");
  const panel = browser().$(selector);
  if (!(await panel.isDisplayed())) {
    await panelSwitch(browser(), name).click();
  }
  await panel.waitForDisplayed();
  return panel.getElement();
}

/** Waits until the reference in `text` shows the new ID of the Freiform and tells the old one. */
async function expectLink(text: WebdriverIO.Element | ChainablePromiseElement): Promise<void> {
  const link = text.$("button.ai-ref-link");
  await expect.poll(() => link.getText(), { timeout: WAIT_TIMEOUT_MS }).toBe(`#${NEW_ID}`);
  expect(await link.getAttribute("title")).toBe(`früher ${OLD_ID} · Im Modell auswählen`);
}

/** The length field `label` of the infobox. */
function infoboxField(label: string): ChainablePromiseElement {
  return browser().$(`[role="group"][aria-label="Infobox"] input[aria-label="${label}"]`);
}

/** Waits until the first field of the infobox is the „Methode“ of the tool `tool`. */
async function expectMethodFirst(tool: string): Promise<void> {
  await expect
    .poll(
      () =>
        browser().execute(() => {
          const methods = '[role="group"][aria-label="Methode"]';
          const first = document.querySelector('[role="group"][aria-label="Infobox"]')?.firstElementChild;
          return first != null && (first.matches(methods) || first.querySelector(methods) !== null);
        }),
      { timeout: WAIT_TIMEOUT_MS, message: `the Methode is not the first field of „${tool}“` },
    )
    .toBe(true);
}

/** The title of „Rückgängig“, which names the next Undo Step. */
async function undoTitle(): Promise<string | null> {
  return browser().$('header.shell-topbar button[aria-label="Rückgängig"]').getAttribute("title");
}

/** Where a floor plan shows the project: the point in its middle, and its scale. */
interface PlanView {
  middle: PlanPoint;
  pixelsPerMetre: number;
}

/** How far left and right of the middle {@link planView} puts the pointer to measure the scale. */
const SCALE_PIXELS = 100;

/** How close to its edge a point of the plan may lie for a click. */
const EDGE_PIXELS = 40;

/** What `plan` shows now, read from the status bar as in the demo of M9.3. */
async function planView(plan: WebdriverIO.Element): Promise<PlanView> {
  const left = await pointerPoint(plan, { x: -SCALE_PIXELS, y: 0 });
  const right = await pointerPoint(plan, { x: SCALE_PIXELS, y: 0 });
  const middle = await pointerPoint(plan, { x: 0, y: 0 });
  return { middle, pixelsPerMetre: (2 * SCALE_PIXELS) / (right.x - left.x) };
}

/**
 * What `plan` shows once `points` lie in it: a plan opened with a wall shows it at a scale of its
 * own, which may leave a point outside; the wheel over the middle zooms out until they are in.
 */
async function viewShowing(plan: WebdriverIO.Element, points: readonly PlanPoint[]): Promise<PlanView> {
  for (let zoomedOut = 0; ; zoomedOut += 1) {
    const { width, height } = await plan.getSize();
    const view = await planView(plan);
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

/** The offset in px from the middle of a plan that shows `view` to the project point `point`. */
function offsetOf(view: PlanView, point: PlanPoint): { x: number; y: number } {
  return {
    x: Math.round((point.x - view.middle.x) * view.pixelsPerMetre),
    // Up in the plan is down on the screen.
    y: Math.round((view.middle.y - point.y) * view.pixelsPerMetre),
  };
}

/** The project point the status bar shows with the pointer `offset` px from the middle of `plan`. */
async function pointerPoint(plan: WebdriverIO.Element, offset: { x: number; y: number }): Promise<PlanPoint> {
  await movePointer(plan, offset);
  const text = await browser().$(".statusbar-coordinates").getText();
  const match = /^x (-?\d+\.\d+) m · y (-?\d+\.\d+) m$/.exec(text);
  if (match === null) {
    throw new Error(`the status bar shows no coordinates: ${text}`);
  }
  return { x: Number(match[1]), y: Number(match[2]) };
}
