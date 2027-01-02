import { readFileSync } from "node:fs";

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import {
  branchOption,
  createBranch,
  findBranchButton,
  gitPanel,
  listedBranches,
  historyRegion,
  newBranchButton,
  openBranchList,
  switchToBranch,
} from "./branchSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// Model Branches (#360, #376): oben im Panel Git ein Knopf mit dem aktuellen Branch; ein Klick
// klappt eine kompakte Liste aus wie der Quick Pick von VS Code: oben „Neuer Branch…“, darunter
// die Branches, der aktuelle markiert. „Neuer Branch…“ legt einen ab dem aktuellen Stand an (mit
// der Meldung des Kerns bei einem ungültigen Namen), ein Klick auf einen Branch wechselt und lädt
// den Arbeitsbereich neu; Pfeiltasten, Enter und Escape tun dasselbe mit der Tastatur. Der
// aktuelle Branch steht in der Statusleiste als Knopf, der dieselbe Liste im Panel Git öffnet.
// Mit Working Changes fragt das Wechseln (#361): erst committen, verwerfen (mit Nachfrage) oder
// abbrechen; „Löschen“ im Kontextmenü eines Branches fragt nur bei Commits, die sonst nirgends
// stehen.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x, as last committed on `main`.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** On the body of wall-002, beside its axis, in the plan of {@link musterhaus}. */
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}. */
const CENTRE: Metres = { x: 2, y: 1.5 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The button of the current branch in the status bar. */
function statusbarBranch(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("button", { name: /^Branch / });
}

/** „Wechseln“ to the branch `name`: a click on it in the list of the branch button (#376). */
const switchTo = switchToBranch;

test("the branch button stands in the head of the history, also folded in, and folds out the branches, the current one marked, without „Neuer Branch…“ (#427)", async () => {
  await openPlan(musterhausBackend());

  const button = await findBranchButton();
  expect(button).toHaveAccessibleName("Aktueller Branch: main");
  expect(button).toHaveTextContent("main");
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(within(gitPanel()).queryByRole("listbox")).toBeNull();
  expect(within(gitPanel()).queryByRole("region", { name: "Branches" })).toBeNull();
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("main"));

  const list = await openBranchList();

  expect(button).toHaveAttribute("aria-expanded", "true");
  expect(within(list).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "main",
  ]);
  expect(await listedBranches()).toEqual(["main (aktuell)"]);

  fireEvent.click(button);
  expect(within(gitPanel()).queryByRole("listbox")).toBeNull();
});

test("the branch button is in the region „Verlauf“ between the head and the symbol buttons, and stays when the history is folded in (#427)", async () => {
  await openPlan(musterhausBackend());
  const button = await findBranchButton();

  const region = historyRegion();
  expect(region).toContainElement(button);
  const bar = button.closest(".git-section-bar") as HTMLElement;
  const order = [...bar.querySelectorAll("button")].map(
    (each) => each.getAttribute("aria-label") ?? each.textContent,
  );
  expect(order.slice(0, 3)).toEqual(["Verlauf", "Aktueller Branch: main", "Fetch"]);

  fireEvent.click(within(region).getByRole("button", { name: "Verlauf" }));

  expect(button).toBeVisible();
  const list = await openBranchList();
  expect(list).toBeVisible();
  expect(button).toHaveAttribute("aria-expanded", "true");
});

test("a long branch name is cut by the button with „…“ instead of widening the head (#427)", async () => {
  await openPlan(musterhausBackend());
  await createBranch("ein-sehr-langer-name-fuer-einen-branch-der-nicht-passt");

  const button = await findBranchButton();
  await waitFor(() =>
    expect(button).toHaveTextContent("ein-sehr-langer-name-fuer-einen-branch-der-nicht-passt"),
  );
  expect(button.querySelector(".git-branch-name")).toHaveClass("git-branch-name");
  const stylesheet = readFileSync("src/workspace/GitPanel.css", "utf8");
  expect(stylesheet).toMatch(/\.git-branch-name\s*\{[^}]*text-overflow:\s*ellipsis/);
  // The list never scrolls sideways: it is a popup, and the popup rule (#400) hides overflow-x.
  expect(readFileSync("src/workspace/GitBranches.tsx", "utf8")).toContain("git-branch-list popup");
});

test("the keys move through the list: Enter switches to the branch the arrows are on, Escape folds it in", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  // On variante: wall-002 deleted and committed.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect((await backend.modelCommit("Ohne Wand", "")).status).toBe("ok");
  const switchBranch = vi.spyOn(backend, "switchBranch");

  let list = await openBranchList();
  expect(list).toHaveFocus();
  // On the current branch at first.
  expect(list).toHaveAttribute(
    "aria-activedescendant",
    within(list).getByRole("option", { name: "variante" }).id,
  );
  fireEvent.keyDown(list, { key: "Escape" });
  expect(within(gitPanel()).queryByRole("listbox")).toBeNull();
  expect(switchBranch).not.toHaveBeenCalled();
  expect(await findBranchButton()).toHaveFocus();

  list = await openBranchList();
  fireEvent.keyDown(list, { key: "ArrowUp" });
  expect(list).toHaveAttribute(
    "aria-activedescendant",
    within(list).getByRole("option", { name: "main" }).id,
  );
  fireEvent.keyDown(list, { key: "Enter" });

  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(switchBranch).toHaveBeenCalledExactlyOnceWith("main", null);
  expect(within(gitPanel()).queryByRole("listbox")).toBeNull();
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));

  // The list starts on the current branch and Home goes to the first branch, not to a „Neuer Branch…“.
  list = await openBranchList();
  fireEvent.keyDown(list, { key: "Home" });
  expect(list).toHaveAttribute(
    "aria-activedescendant",
    within(list).getAllByRole("option")[0].id,
  );
  expect(within(list).queryByRole("option", { name: "Neuer Branch…" })).toBeNull();
});

test("the context menu of a branch in the list offers „View auf Branch öffnen“ (#385), „In <aktuell> mergen“ and „Löschen“", async () => {
  await openPlan(musterhausBackend());
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );

  fireEvent.contextMenu(await branchOption("main"));

  const menu = await screen.findByRole("menu", { name: "Branch main" });
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "View auf Branch öffnen",
    "In variante mergen",
    "Branch aktualisieren",
    "Löschen",
    "Kürzel ändern…",
  ]);
});

test("„Neuer Branch…“ in the head of the history creates a branch from the current state, which becomes the current one", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createBranch");
  await openPlan(backend);
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));

  const dialog = await createBranch("variante");

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(create).toHaveBeenCalledExactlyOnceWith("variante", "VA");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("variante"));
});

test("an invalid name keeps the dialog open with the core's message, and „Anlegen“ is grey without a name", async () => {
  await openPlan(musterhausBackend());
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));

  fireEvent.click(newBranchButton());
  const empty = await screen.findByRole("dialog", { name: "Neuer Branch" });
  expect(within(empty).getByRole("button", { name: "Anlegen" })).toBeDisabled();
  fireEvent.click(within(empty).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(empty).not.toBeInTheDocument());

  const dialog = await createBranch("neue variante");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "„neue variante“ ist kein gültiger Name für einen Branch: Der Name darf keine Leerzeichen enthalten.",
  );
  expect(dialog).toBeInTheDocument();
  expect(await listedBranches()).toEqual(["main (aktuell)"]);
});

test("„Wechseln“ loads the workspace with the state of the other branch, without Undo Steps", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  // On variante: wall-002 deleted and committed.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect((await backend.modelCommit("Ohne Wand", "")).status).toBe("ok");

  await switchTo("main");

  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("main"));
  expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toBeDisabled();

  await switchTo("variante");

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

const CHANGES_DIALOG = "Du hast Änderungen, die nicht committet sind";

/**
 * Musterhaus on the branch `variante`, with wall-002 deleted and not committed: Working
 * Changes. Returns the backend and the plan.
 */
async function variantWithWorkingChanges() {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  return { backend, plan };
}

test("Working Changes make „Wechseln“ ask what to do, and „Abbrechen“ changes nothing", async () => {
  const { backend, plan } = await variantWithWorkingChanges();
  const switchBranch = vi.spyOn(backend, "switchBranch");

  await switchTo("main");

  const dialog = await screen.findByRole("dialog", { name: CHANGES_DIALOG });
  for (const name of ["Erst committen…", "Verwerfen und wechseln", "Abbrechen"]) {
    expect(within(dialog).getByRole("button", { name })).toBeEnabled();
  }
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(switchBranch).toHaveBeenCalledExactlyOnceWith("main", null);
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]);
});

test("„Erst committen…“ opens the Model Commit dialog and switches once the commit is made", async () => {
  const { backend, plan } = await variantWithWorkingChanges();
  const modelCommit = vi.spyOn(backend, "modelCommit");
  await switchTo("main");
  const question = await screen.findByRole("dialog", { name: CHANGES_DIALOG });

  fireEvent.click(within(question).getByRole("button", { name: "Erst committen…" }));

  const commit = await screen.findByRole("dialog", { name: "Model Commit" });
  expect(modelCommit).not.toHaveBeenCalled();
  fireEvent.change(within(commit).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Ohne Wand" },
  });
  fireEvent.click(within(commit).getByRole("button", { name: "Commit" }));

  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(modelCommit).toHaveBeenCalledExactlyOnceWith("Ohne Wand", "");
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));
  // The commit stays on variante.
  await switchTo("variante");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
});

test("cancelling the Model Commit dialog does not switch, and a later commit does not either", async () => {
  const { plan } = await variantWithWorkingChanges();
  await switchTo("main");
  fireEvent.click(
    within(await screen.findByRole("dialog", { name: CHANGES_DIALOG })).getByRole("button", {
      name: "Erst committen…",
    }),
  );
  const commit = await screen.findByRole("dialog", { name: "Model Commit" });
  fireEvent.click(within(commit).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(commit).not.toBeInTheDocument());

  // A commit from the topbar later on is just a commit.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Model Commit" }));
  const topbarCommit = await screen.findByRole("dialog", { name: "Model Commit" });
  fireEvent.change(within(topbarCommit).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Später" },
  });
  fireEvent.click(within(topbarCommit).getByRole("button", { name: "Commit" }));

  await waitFor(() => expect(topbarCommit).not.toBeInTheDocument());
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]);
});

test("„Verwerfen und wechseln“ asks once more, then drops the changes and switches", async () => {
  const { backend, plan } = await variantWithWorkingChanges();
  const switchBranch = vi.spyOn(backend, "switchBranch");
  await switchTo("main");
  const question = await screen.findByRole("dialog", { name: CHANGES_DIALOG });

  fireEvent.click(within(question).getByRole("button", { name: "Verwerfen und wechseln" }));

  // Not yet: the second question names what is lost.
  expect(await screen.findByText(/gehen verloren/)).toBeInTheDocument();
  expect(switchBranch).toHaveBeenCalledExactlyOnceWith("main", null);
  fireEvent.click(screen.getByRole("button", { name: "Zurück" }));
  fireEvent.click(await screen.findByRole("button", { name: "Verwerfen und wechseln" }));
  fireEvent.click(await screen.findByRole("button", { name: "Verwerfen" }));

  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  expect(switchBranch).toHaveBeenLastCalledWith("main", { kind: "discard" });
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));
  // variante itself is as it was committed: it has both walls.
  await switchTo("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

/** Opens the context menu of the branch `name` in the list; returns its item „Löschen“. */
async function openDeleteItem(name: string): Promise<HTMLElement> {
  fireEvent.contextMenu(await branchOption(name));
  return await screen.findByRole("menuitem", { name: "Löschen" });
}

test("„Löschen“ is grey for the current branch and for main", async () => {
  await openPlan(musterhausBackend());
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );

  expect(await openDeleteItem("variante")).toHaveAttribute("aria-disabled", "true");
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  expect(await openDeleteItem("main")).toHaveAttribute("aria-disabled", "true");
});

test("a branch whose commits stand in `main` as well is deleted at once", async () => {
  const backend = musterhausBackend();
  const deleteBranch = vi.spyOn(backend, "deleteBranch");
  await openPlan(backend);
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  await switchTo("main");
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));
  // Its one commit, the one of its Branch Code (#455), goes into `main` by a merge.
  expect((await backend.mergeStart("variante")).status).toBe("ok");
  expect((await backend.mergeKeepAll()).status).toBe("ok");
  expect((await backend.mergeTakeAllWithoutConflict()).status).toBe("ok");
  expect((await backend.mergeFinish()).status).toBe("ok");

  fireEvent.click(await openDeleteItem("variante"));

  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));
  expect(deleteBranch).toHaveBeenCalledExactlyOnceWith("variante");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("a branch with commits that stand nowhere else is deleted only after the question", async () => {
  const { backend, plan } = await variantWithWorkingChanges();
  expect((await backend.modelCommit("Ohne Wand", "")).status).toBe("ok");
  await switchTo("main");
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]));
  const deleteBranch = vi.spyOn(backend, "deleteBranch");

  fireEvent.click(await openDeleteItem("variante"));

  const dialog = await screen.findByRole("dialog", { name: "Branch löschen" });
  expect(dialog).toHaveTextContent(
    "variante hat 2 Commits, die sonst nirgends stehen. Trotzdem löschen?",
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(deleteBranch).not.toHaveBeenCalled();
  expect(await listedBranches()).toEqual(["main (aktuell)", "variante"]);

  fireEvent.click(await openDeleteItem("variante"));
  fireEvent.click(
    within(await screen.findByRole("dialog", { name: "Branch löschen" })).getByRole("button", {
      name: "Löschen",
    }),
  );

  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));
  expect(deleteBranch).toHaveBeenCalledExactlyOnceWith("variante");
});

test("the branch in the status bar shows the panel Git with the list of the branch button folded out", async () => {
  await openPlan(musterhausBackend());
  await showLeftPanels();
  expect(screen.queryByRole("region", { name: "Git" })).toBeNull();
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("main"));
  // The list only switches, a new branch comes from the head of the history (#427).
  expect(statusbarBranch()).toHaveAccessibleDescription("Branch wechseln");

  fireEvent.click(statusbarBranch());

  expect(screen.getByRole("region", { name: "Git" })).toBeVisible();
  const list = await within(gitPanel()).findByRole("listbox", { name: "Branches" });
  expect(await findBranchButton()).toHaveAttribute("aria-expanded", "true");
  await waitFor(() => expect(list).toHaveFocus());
  expect(within(list).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "main",
  ]);
});

test("the mock lets an open AI Change Set lapse only once the switch is made, as the core does", async () => {
  const scene = mockStoreyScene("storey-ground", []);
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: {
      replies: [
        {
          lines: [{ kind: "ai", text: "Vorschlag fertig." }],
          openSet: {
            order: "Lege eine Wand an",
            entries: [],
            preview: { scenes: [scene], allStoreysScene: { parts: [], meshes: [], surfaces: [] } },
          },
        },
      ],
    },
  });
  expect(await backend.openProject(FOLDER)).toMatchObject({ status: "ok" });
  expect(await backend.createBranch("variante", null)).toMatchObject({ status: "ok" });
  expect(
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]),
  ).toMatchObject({ status: "ok" });
  await backend.sendAiOrder({
    text: "Lege eine Wand an",
    mode: "approval",
    provider: null,
    model: null,
  });
  await waitFor(async () => expect(await backend.aiOpenSet()).not.toBeNull());

  // Story 20: refused for the Working Changes („Abbrechen“), the set stays open.
  expect((await backend.switchBranch("main")).status).toBe("error");
  expect(await backend.aiOpenSet()).not.toBeNull();

  // Story 23: switched, it lapses.
  expect((await backend.switchBranch("main", { kind: "discard" })).status).toBe("ok");
  expect(await backend.aiOpenSet()).toBeNull();
});
