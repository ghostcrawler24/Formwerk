/**
 * End-to-end test of the rule that no dialog and no popup scrolls sideways (#400, M9.2) in the
 * running desktop app (ADR 0001, Seam D): jsdom measures no layout, so only the real window
 * shows whether the content of a dialog fits its width. Every dialog the menus and buttons
 * open without building up a project (Konten first), the menus of the title bar, the list of
 * the branch button, the context menus of the panel „Git“ and the Navigator are opened, and each has
 * `scrollWidth <= clientWidth`. Scrolling up and down stays allowed.
 *
 * GitHub is the fake of a debug build (`FORMWERK_E2E_GITHUB`, as in the demo of M9): signed
 * in, so „Konten“ and „Von GitHub öffnen…“ show the account and its repository, and the
 * keychain of the user stays untouched.
 *
 * Runs locally before a PR, not in the CI: `npm run e2e`, prerequisites in app/README.md.
 * As in the demos, everything lives in a temporary folder.
 */

import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, expect, test } from "vitest";
import { Key } from "webdriverio";

import { startDesktopApp, type DesktopApp } from "./desktopApp";
import {
  chooseLeftTab,
  commandButton,
  menuButton,
  snapButton,
  titleBar,
  toolButton,
  type MenuName,
} from "./shellButtons";
import { step } from "./step";
import { bindDemo, browser, clickPoints, floorPlan, git, gitIn } from "./support";

/** The folder of the new project; the app names the project after it. */
const PROJECT_NAME = "E2E-Projekt-Popups";

/** The bare repository of the fake GitHub. */
const REPOSITORY_FOLDER = "haus-popups.git";

/** The author of the Model Commit, set in the new project's repository. */
const AUTHOR = { name: "Formwerk E2E", email: "e2e@formwerk.invalid" };

/** The menus of the title bar. */
const MENUS: readonly MenuName[] = ["Projekt", "Bearbeiten", "Attribute", "Einstellungen"];

/**
 * Entries of the menus not to choose: they leave the project or change it. The entries of
 * „Bearbeiten“ (Kopieren, Einfügen, …) open no dialog; the menu itself is measured.
 */
const NOT_CHOSEN = new Set([
  "Projekt schließen",
  // No dialog, and greyed out without a Saved View shown (#581).
  "Saved View speichern",
  "Saved View zurücksetzen",
]);
const MENUS_CHOSEN_FROM: readonly MenuName[] = ["Projekt", "Attribute", "Einstellungen"];

/**
 * The dialogs registered with the layout contract (`useDialog`, `useDialogFor`) that this run
 * opens and measures, by the constant of their id, with the title they show; `editor.id` are
 * the editors of the menu „Attribute“, each of its entries.
 */
const MEASURED: Readonly<Record<string, string>> = {
  CLONE_DIALOG: "Von GitHub öffnen",
  ACCOUNTS_DIALOG: "Konten",
  WORK_ENVIRONMENT_DIALOG: "Arbeitsumgebung",
  PROJECT_SETTINGS_DIALOG: "Projekt-Einstellungen",
  STOREYS_DIALOG: "Geschosse",
  SPECIAL_SNAP_DIALOG: "Sonderfang",
  MODEL_COMMIT_DIALOG: "Model Commit",
  NEW_BRANCH_DIALOG: "Neuer Branch",
  NEW_BRANCH_AT_DIALOG: "Branch hier anlegen",
  NEW_SAVED_VIEW_DIALOG: "Saved View anlegen",
  RENAME_SAVED_VIEW_DIALOG: "Saved View umbenennen",
  VIEW_APPEARANCE_DIALOG: "Darstellung in dieser View",
  OWN_SETTINGS_DIALOG: "Eigene Einstellungen",
  SAVE_AS_COMBINATION_DIALOG: "Als Kombination speichern",
};

/**
 * The registered dialogs this run does not measure: each needs a project or a state it does
 * not build up („braucht Projekt/Zustand, nicht gemessen“), with the reason.
 */
const NOT_MEASURED: Readonly<Record<string, string>> = {
  COMMENT_DIALOG: "needs a selected component and „Kommentar“ of its context menu in the plan",
  ISSUE_DIALOG: "needs a Comment Thread and a project with a remote on GitHub",
  SWITCH_CHANGES_DIALOG: "needs a second branch and Working Changes when switching to it",
  SWITCH_UNSAVED_DIALOG: "needs a second branch without a Saved View that has something unsaved",
  CLOSE_UNSAVED_DIALOG: "needs a Saved View that has something unsaved at „Projekt schließen“",
  DELETE_BRANCH_DIALOG: "needs a second branch, not the current one",
  NEW_BRANCH_AT_CHANGES_DIALOG: "needs Working Changes at „Branch hier anlegen“",
  NEW_BRANCH_AT_UNSAVED_DIALOG: "needs a commit without a Saved View that has something unsaved",
  PULL_CHANGES_DIALOG: "needs new commits on the remote and Working Changes at „Pull“",
  GITHUB_SIGN_IN_DIALOG: "needs GitHub signed out; the fake GitHub of this run is signed in",
  OBJECT_SETTINGS_DIALOG: "needs a component selected in the plan (Strg+T)",
  TOOL_PRESETS_DIALOG: "needs a tool with presets on and Strg+T, which the webview may take",
  MULTIPLY_DIALOG: "needs a selection and the clicks of „Multiplizieren“ in the plan",
  MULTIPLY_OPENING_DIALOG: "needs a window or a door in a wall",
  SAVE_AS_TYPE_DIALOG: "needs a window or a door to save as a type",
  STOREY_MOVE_DIALOG: "needs a selection and „Auf Geschoss“ with a second Storey",
  CHANGE_BRANCH_CODE_DIALOG: "needs a current branch other than main, where „Kürzel ändern…“ is greyed out",
  ID_MIGRATION_DIALOG: "needs a project from before M9.3 with a branch without a Branch Code",
};

/** The sources of the app, where the dialogs are registered. */
const SOURCES = fileURLToPath(new URL("../src/", import.meta.url));

/** How long a dialog may take to appear after its entry is chosen; panels open none. */
const DIALOG_APPEARS_MS = 2_000;

let temporary = "";
let projectFolder = "";
let app: DesktopApp | undefined;
let passed = false;
/** How many dialogs and popups did not fit (soft failures: the run goes on). */
let misfits = 0;

bindDemo({ app: () => app, projectFolder: () => projectFolder, temporary: () => temporary });

beforeAll(async () => {
  temporary = mkdtempSync(path.join(tmpdir(), "formwerk-e2e-popups-"));
  writeFileSync(path.join(temporary, "gitconfig"), "");
  projectFolder = path.join(temporary, PROJECT_NAME);
  mkdirSync(projectFolder);
  const remote = path.join(temporary, "remote");
  mkdirSync(remote);
  const repository = path.join(remote, REPOSITORY_FOLDER);
  gitIn(remote, "init", "--bare", "--initial-branch=main", repository);
  app = await startDesktopApp({
    pickedFolder: projectFolder,
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
    githubRepository: repository,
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

test("no dialog and no popup scrolls sideways: the dialogs of the menus and buttons, the menus of the title bar, the branch list and the context menus", async () => {
  const seen: string[] = [];

  await step("„Von GitHub öffnen…“ on the start screen fits its dialog", async () => {
    await browser().$("button=Von GitHub öffnen…").click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
  });

  await step("„Neues Projekt“ opens the project", async () => {
    await browser().$("button=Neues Projekt").click();
    await titleBar(browser()).$(`h1=${PROJECT_NAME}`).waitForDisplayed();
    await floorPlan().waitForDisplayed();
    git("config", "user.name", AUTHOR.name);
    git("config", "user.email", AUTHOR.email);
  });

  await step("every menu of the title bar fits its list", async () => {
    for (const menu of MENUS) {
      const button = menuButton(browser(), menu);
      if (!(await button.isEnabled())) {
        continue;
      }
      await button.click();
      const list = `[role="menu"][aria-label="${menu}"]`;
      await browser().$(list).waitForDisplayed();
      await expectFits(list, `menu „${menu}“`);
      seen.push(`menu ${menu}`);
      await closeMenu(menu);
    }
  });

  const attributeEditors: string[] = [];
  await step("every dialog of the menus fits, „Konten“ first among them", async () => {
    for (const menu of MENUS_CHOSEN_FROM) {
      const entries = await menuEntries(menu);
      for (const entry of entries) {
        if (NOT_CHOSEN.has(entry)) {
          continue;
        }
        await menuButton(browser(), menu).click();
        await browser().$(`[role="menu"][aria-label="${menu}"]`).$(`button=${entry}`).click();
        const opened = await browser()
          .$("dialog[open]")
          .waitForDisplayed({ timeout: DIALOG_APPEARS_MS })
          .catch(() => false);
        if (opened === false) {
          // „Ebenen“ and „Oberflächen-Katalog“ of the menu „Attribute“ open panels, no dialog.
          continue;
        }
        if (menu === "Attribute") {
          attributeEditors.push(entry);
        }
        seen.push(await expectOpenDialogFits());
        await closeOpenDialog();
      }
    }
    expect(seen).toContain("dialog Konten");
  });

  await step("the dialog „Sonderfang“ of the snap palette fits", async () => {
    await snapButton(browser(), "Sonderfang").click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
  });

  await step("the dialog „Model Commit“ fits, with a wall drawn to commit", async () => {
    const plan = floorPlan();
    const wallTool = toolButton(browser(), "Wand");
    await wallTool.click();
    await clickPoints(plan, { x: -100, y: 0 }, { x: 100, y: 0 });
    await wallTool.click();
    await commandButton(browser(), "Model Commit").click();
    seen.push(await expectOpenDialogFits());
    const dialog = browser().$("dialog[open]");
    await dialog.$("input").setValue("Wand");
    await dialog.$("button=Commit").click();
    await dialog.waitForExist({ reverse: true });
  });

  await step("in the panel „Git“ the branch list, its context menu, the context menu of a commit and „Neuer Branch…“ fit", async () => {
    await chooseLeftTab(browser(), "Git");
    const panel = browser().$("aside.shell-left .git-panel");
    await panel.$("button.git-branch-button").click();
    const list = 'aside.shell-left .git-panel ul[role="listbox"][aria-label="Branches"]';
    await browser().$(list).waitForDisplayed();
    await expectFits(list, "branch list");
    seen.push("branch list");

    await browser().$(list).$("li.git-branch-option=main").click({ button: "right" });
    await expectContextMenuFits("Branch main");
    seen.push("context menu of a branch");
    await panel.$("button.git-branch-button").click();
    await browser().$(list).waitForExist({ reverse: true });

    const commit = panel.$("button.git-commit-head=Wand");
    await commit.waitForDisplayed();
    await commit.click({ button: "right" });
    await expectContextMenuFits("Commit Wand");
    seen.push("context menu of a commit");

    await commit.click({ button: "right" });
    await browser()
      .$('.context-menu[aria-label="Commit Wand"]')
      .$("button=Branch hier anlegen")
      .click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();

    await panel.$('button[aria-label="Neuer Branch…"]').click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
  });

  await step("„Saved View anlegen…“ fits, and the Navigator with a Saved View of a long name", async () => {
    await chooseLeftTab(browser(), "Panels");
    const navigator = browser().$("aside.shell-left .navigator");
    await navigator.$('button[aria-label="Saved View anlegen…"]').click();
    seen.push(await expectOpenDialogFits());
    const dialog = browser().$("dialog[open]");
    await dialog.$("input").setValue("Möblierungsplan Erdgeschoss mit allen Einbauten 1:50");
    await dialog.$("button=Anlegen").click();
    await dialog.waitForExist({ reverse: true });
    await navigator.$('ul[aria-label="Saved Views"]').waitForDisplayed();
    await expectFits("aside.shell-left .navigator", "Navigator");
    seen.push("Navigator");
    // Its context menu, and „Umbenennen…“ with the long name.
    await navigator.$('ul[aria-label="Saved Views"] button').click({ button: "right" });
    await navigator.$(".context-menu").waitForDisplayed();
    await expectFits("aside.shell-left .navigator .context-menu", "context menu of a Saved View");
    await navigator.$(".context-menu").$("button=Umbenennen…").click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
  });

  await step("the own settings of the Saved View (#594): „bearbeiten…“ and „Als Kombination speichern…“ fit", async () => {
    // The Saved View made above is selected: its settings stand in the Navigator.
    const navigator = browser().$("aside.shell-left .navigator");
    await navigator.$('button[aria-label="Stiftset: Eigene Einstellungen"]').click();
    const edit = navigator.$('button[aria-label="Stiftset: Eigene Einstellungen bearbeiten…"]');
    await edit.waitForDisplayed();
    await expectFits("aside.shell-left .navigator", "Navigator with own settings");
    await edit.click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
    await navigator.$('button[aria-label="Stiftset: Als Kombination speichern…"]').click();
    seen.push(await expectOpenDialogFits());
    await closeOpenDialog();
  });

  await step("„Darstellung in dieser View“ of the wall fits, and the Navigator with its View Override", async () => {
    // The wall drawn above goes through the middle of the plan.
    await floorPlan().click({ button: "right", x: 0, y: 0 });
    const menu = browser().$(".floor-plan .context-menu");
    await menu.waitForDisplayed();
    await expectFits(".floor-plan .context-menu", "context menu of a component");
    await menu.$("button=Darstellung in dieser View…").click();
    const dialog = browser().$("dialog[open]");
    await dialog.$('select[aria-label="Sichtbarkeit"]').waitForDisplayed();
    seen.push(await expectOpenDialogFits());
    await dialog.$('select[aria-label="Sichtbarkeit"]').selectByAttribute("value", "hidden");
    await dialog.$("button=OK").click();
    await dialog.waitForExist({ reverse: true });
    await browser().$('aside.shell-left .navigator ul[aria-label="View Overrides"]').waitForDisplayed();
    await expectFits("aside.shell-left .navigator", "Navigator with a View Override");
  });

  await step("the bar of the plan stands beside the Storey switcher, with both sides open and „Ausschnitt zeigen“ (#598)", async () => {
    // The Saved View made above keeps the region it was made with.
    await browser().$('aside.shell-left .navigator ul[aria-label="Saved Views"] button').doubleClick();
    const bar = browser().$(".floor-plan-navigation");
    await bar.$("button=Ausschnitt zeigen").waitForDisplayed();
    expect(await browser().$("aside.shell-left").isDisplayed()).toBe(true);
    expect(await browser().$("aside.shell-right").isDisplayed()).toBe(true);
    await bar.$(".view-display-button").click();
    await browser().$(".view-display-popup").waitForDisplayed();
    await expectFits(".view-display-popup", "„Darstellung“ at the plan");
    await expectBarOfPlanFree();
    seen.push("bar of the plan");
    await browser().keys(Key.Escape);
    await browser().$(".view-display-popup").waitForExist({ reverse: true });
  });

  await step("with five tabs the active one is wholly in sight, without a scroll bar in their row (#598)", async () => {
    const navigator = browser().$("aside.shell-left .navigator");
    const savedViews =
      'aside.shell-left .navigator ul[aria-label="Saved Views"] button.navigator-entry';
    for (const name of ["Abbruchplan Erdgeschoss mit allen Einbauten", "Elektroplan Erdgeschoss"]) {
      await navigator.$('button[aria-label="Saved View anlegen…"]').click();
      const dialog = browser().$("dialog[open]");
      await dialog.$("input").setValue(name);
      await dialog.$("button=Anlegen").click();
      await dialog.waitForExist({ reverse: true });
    }
    await expect.poll(() => browser().$$(savedViews).length).toBe(3);
    for (const index of [1, 2, 0]) {
      await browser().$$(savedViews)[index].doubleClick();
      // Marked once its tab is the one shown.
      await expect
        .poll(() => browser().$$(savedViews)[index].getAttribute("aria-current"))
        .toBe("true");
      await expectActiveTabInSight();
    }
    expect(await browser().$$("button.shell-tab").length).toBe(5);
    seen.push("tabs");
  });

  await step("every dialog registered in the sources is measured or named as not measured", async () => {
    const registered = registeredDialogs();
    expect(registered.length).toBeGreaterThanOrEqual(20);
    expect(
      registered.filter((id) => !(id in MEASURED || id in NOT_MEASURED || id === "editor.id")),
      "registered dialogs neither measured nor named in NOT_MEASURED",
    ).toEqual([]);
    expect(attributeEditors.length).toBeGreaterThanOrEqual(10);
    const titles = [...Object.values(MEASURED), ...attributeEditors];
    expect(titles.filter((title) => !seen.includes(`dialog ${title}`))).toEqual([]);
  });

  console.log(`Measured: ${seen.join(", ")}`);
  console.log(`Not measured: ${Object.keys(NOT_MEASURED).join(", ")}`);
  passed = misfits === 0;
});

/**
 * The ids of the dialogs the sources register with `useDialog` or `useDialogFor`, as written
 * there (the constant, or `editor.id` of the attribute editors); without the one inside
 * `useDialog` itself.
 */
function registeredDialogs(): string[] {
  const files = readdirSync(SOURCES, { recursive: true, encoding: "utf8" }).filter((file) =>
    /\.tsx?$/.test(file),
  );
  const ids = files.flatMap((file) =>
    [
      ...readFileSync(path.join(SOURCES, file), "utf8").matchAll(
        /useDialog(?:For)?(?:<[^>]*>)?\(\{\s*id:\s*([\w.]+)/g,
      ),
    ].map((match) => match[1]),
  );
  return [...new Set(ids)].filter((id) => id !== "dialog.id");
}

/** The entries of the menu `menu` in the title bar, read with the menu open, then closed again. */
async function menuEntries(menu: MenuName): Promise<string[]> {
  await menuButton(browser(), menu).click();
  const list = browser().$(`[role="menu"][aria-label="${menu}"]`);
  await list.waitForDisplayed();
  const entries = await list.$$('[role="menuitem"]').map((entry) => entry.getText());
  await closeMenu(menu);
  return entries;
}

/** Closes the open menu `menu` of the title bar with its button (Escape works only in the list). */
async function closeMenu(menu: MenuName): Promise<void> {
  await menuButton(browser(), menu).click();
  await browser().$(`[role="menu"][aria-label="${menu}"]`).waitForExist({ reverse: true });
}

/** Waits for the open dialog and checks it fits its width; returns „dialog <title>“. */
async function expectOpenDialogFits(): Promise<string> {
  const dialog = browser().$("dialog[open]");
  await dialog.waitForDisplayed();
  const title = await dialog.$(".dialog-title").getText();
  // The content of some dialogs (Konten, Von GitHub öffnen…) loads a moment after it opens.
  await browser().pause(500);
  await expectFits("dialog[open]", `dialog „${title}“`);
  return `dialog ${title}`;
}

/** Closes the open dialog with Escape, as the browser does. */
async function closeOpenDialog(): Promise<void> {
  await browser().keys(Key.Escape);
  await browser().$("dialog[open]").waitForExist({ reverse: true });
}

/** Checks the open context menu `label` fits its width, then closes it with Escape. */
async function expectContextMenuFits(label: string): Promise<void> {
  const menu = `.context-menu[aria-label="${label}"]`;
  await browser().$(menu).waitForDisplayed();
  await expectFits(menu, `context menu „${label}“`);
  await browser().keys(Key.Escape);
  await browser().$(menu).waitForExist({ reverse: true });
}

/**
 * Checks that the element `selector` does not scroll sideways: its content is no wider than
 * its box (`scrollWidth` counts content cut off by `overflow-x: hidden` as well), and it has
 * no scroll bar at the bottom.
 */
async function expectFits(selector: string, name: string): Promise<void> {
  const measured = await browser().execute((found) => {
    const element = document.querySelector(found)!;
    const style = getComputedStyle(element);
    return { scroll: element.scrollWidth, client: element.clientWidth, overflowX: style.overflowX };
  }, selector);
  // Soft: the run goes on and names every dialog and popup that does not fit.
  if (measured.scroll > measured.client || /^(auto|scroll)$/.test(measured.overflowX)) {
    misfits += 1;
  }
  expect
    .soft(measured.scroll, `${name}: scrollWidth ${measured.scroll} > clientWidth ${measured.client}`)
    .toBeLessThanOrEqual(measured.client);
  expect.soft(measured.overflowX, `overflow-x of ${name}`).not.toMatch(/^(auto|scroll)$/);
}

/**
 * Checks that the buttons over the plan shown lie in it and cover neither each other nor the
 * Storey switcher, and that what „Darstellung“ folds out lies in it too.
 */
async function expectBarOfPlanFree(): Promise<void> {
  const wrong = await browser().execute(() => {
    const view = document.querySelector(".floor-plan-view")!;
    const boxOf = (element: Element) => ({
      name: element.textContent || element.className,
      box: element.getBoundingClientRect(),
    });
    const boxesOf = (selector: string) => Array.from(view.querySelectorAll(selector)).map(boxOf);
    const parts = boxesOf(".storey-switcher, .floor-plan-navigation > *");
    const outer = view.getBoundingClientRect();
    const outside = [...parts, ...boxesOf(".view-display-popup")]
      .filter(
        ({ box }) =>
          box.left < outer.left ||
          box.top < outer.top ||
          box.right > outer.right ||
          box.bottom > outer.bottom,
      )
      .map(({ name }) => `${name} reaches out of the plan`);
    const covered = parts.flatMap((one, index) =>
      parts
        .slice(index + 1)
        .filter(
          ({ box }) =>
            box.left < one.box.right &&
            one.box.left < box.right &&
            box.top < one.box.bottom &&
            one.box.top < box.bottom,
        )
        .map(({ name }) => `${one.name} and ${name} cover each other`),
    );
    return [...outside, ...covered];
  });
  misfits += wrong.length;
  expect.soft(wrong, "the bar of the plan").toEqual([]);
}

/** Checks that the active tab is wholly in sight in its row, and that the row has no scroll bar. */
async function expectActiveTabInSight(): Promise<void> {
  const measured = await browser().execute(() => {
    const row = document.querySelector<HTMLElement>(".shell-tabs")!;
    const tab = row.querySelector(".shell-tab-item--active")!;
    const outer = row.getBoundingClientRect();
    const box = tab.getBoundingClientRect();
    return {
      title: tab.textContent,
      inSight: box.left >= outer.left - 1 && box.right <= outer.right + 1,
      scrollBar: row.offsetHeight - row.clientHeight,
    };
  });
  misfits += measured.inSight && measured.scrollBar === 0 ? 0 : 1;
  expect.soft(measured, "the active tab").toMatchObject({ inSight: true, scrollBar: 0 });
}
