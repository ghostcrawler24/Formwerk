import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// Model Branches (#360): der Teil „Branches“ im Panel Git listet die Branches, der aktuelle ist
// markiert; „Neuer Branch…“ legt einen ab dem aktuellen Stand an (mit der Meldung des Kerns bei
// einem ungültigen Namen), das Kontextmenü „Wechseln“ wechselt und lädt den Arbeitsbereich neu.
// Der aktuelle Branch steht in der Statusleiste als Knopf, der das Panel Git zeigt.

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

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The names of the branches as listed, the current one with „ (aktuell)“. */
async function listedBranches(): Promise<string[]> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  return within(list)
    .getAllByRole("button")
    .map((button) =>
      button.getAttribute("aria-current") === "true"
        ? `${button.textContent} (aktuell)`
        : (button.textContent ?? ""),
    );
}

/** The button of the current branch in the status bar. */
function statusbarBranch(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("button", { name: /^Branch / });
}

/** „Neuer Branch…“ with `name`; returns the dialog. */
async function createBranch(name: string): Promise<HTMLElement> {
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: name },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  return dialog;
}

/** „Wechseln“ in the context menu of the branch `name`. */
async function switchTo(name: string): Promise<void> {
  const list = within(branchesPart()).getByRole("list", { name: "Branches" });
  fireEvent.contextMenu(within(list).getByRole("button", { name }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Wechseln" }));
}

test("the part Branches lists the branches with the current one marked, and the status bar names it", async () => {
  await openPlan(musterhausBackend());

  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("main"));
  expect(
    within(screen.getByRole("region", { name: "Git" })).getByRole("button", { name: "Branches" }),
  ).toHaveAttribute("aria-expanded", "true");
});

test("„Neuer Branch…“ creates a branch from the current state, which becomes the current one", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createBranch");
  await openPlan(backend);
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));

  const dialog = await createBranch("variante");

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(create).toHaveBeenCalledExactlyOnceWith("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("variante"));
});

test("an invalid name keeps the dialog open with the core's message, and „Anlegen“ is grey without a name", async () => {
  await openPlan(musterhausBackend());
  await waitFor(async () => expect(await listedBranches()).toEqual(["main (aktuell)"]));

  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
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

test("Working Changes block „Wechseln“ with the core's message and nothing changes", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await createBranch("variante");
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]),
  );
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  await switchTo("main");

  expect(await within(branchesPart()).findByRole("alert")).toHaveTextContent(
    "Der Branch „main“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind.",
  );
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]);
});

test("the branch in the status bar shows the panel Git", async () => {
  await openPlan(musterhausBackend());
  await showLeftPanels();
  expect(screen.queryByRole("region", { name: "Git" })).toBeNull();
  await waitFor(() => expect(statusbarBranch()).toHaveTextContent("main"));

  fireEvent.click(statusbarBranch());

  expect(screen.getByRole("region", { name: "Git" })).toBeVisible();
});
