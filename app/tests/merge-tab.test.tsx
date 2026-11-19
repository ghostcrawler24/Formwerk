import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Merge ohne Widerspruch (#363): das Kontextmenü „In main mergen“ im Teil „Branches“ öffnet
// den Tab „Merge variante → main“ mit der Schrittleiste (Schritt 1, Schritt 2, Ergebnis) und
// ihren Zählern, den Listen der Schritte und den Knöpfen „Alle behalten“ und „Alle ohne
// Widerspruch übernehmen“; „Merge abschließen“ lädt den Arbeitsbereich neu, „Abbrechen“ ändert
// nichts.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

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

/** On the body of wall-001 and of wall-002, beside their axes, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}. */
const CENTRE: Metres = { x: 2, y: 1.5 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** The floor plan of the Erdgeschoss, once it is shown. */
function findPlan(): Promise<HTMLElement> {
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The entry `name` of the context menu of the branch `branch`. */
async function branchMenu(branch: string, name: string): Promise<void> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  fireEvent.contextMenu(await within(list).findByRole("button", { name: branch }));
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

/** Deletes the wall at `at` in `plan` and waits until only `left` remain. */
async function deleteWall(plan: HTMLElement, at: Metres, left: string[]): Promise<void> {
  fireEvent.click(plan, clientPoint(plan, at, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(left));
}

/**
 * Musterhaus opened, with the branch `variante` without wall-002 and `main` without
 * wall-001, each committed; `main` is current.
 */
async function twoBranches(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  let plan = await findPlan();
  await findToolButton("Wand");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await deleteWall(plan, ON_WALL_002, ["wall-001"]);
  expect((await backend.modelCommit("Ohne wall-002", "")).status).toBe("ok");
  await branchMenu("main", "Wechseln");
  plan = await findPlan();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  await deleteWall(plan, ON_WALL_001, ["wall-002"]);
  expect((await backend.modelCommit("Ohne wall-001", "")).status).toBe("ok");
}

/** The tab Merge, once it is shown. */
async function findMergeTab(): Promise<HTMLElement> {
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  return screen.getByRole("region", { name: TAB });
}

/** The tabs of the left panel, the one chosen with „ (gewählt)“ (#377). */
function leftTabs(): string[] {
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  return within(left)
    .getAllByRole("tab")
    .map((tab) =>
      tab.getAttribute("aria-selected") === "true"
        ? `${tab.textContent} (gewählt)`
        : (tab.textContent ?? ""),
    );
}

/** The tab Merge in the middle, with the views of the merge (#377). */
function views(): HTMLElement {
  return screen.getByRole("tabpanel", { name: TAB });
}

/** The steps of the step bar with their counters, the one shown with „ (gezeigt)“. */
function steps(tab: HTMLElement): string[] {
  return within(within(tab).getByRole("navigation", { name: "Schritte" }))
    .getAllByRole("button")
    .map((button) =>
      button.getAttribute("aria-current") === "step"
        ? `${button.textContent} (gezeigt)`
        : (button.textContent ?? ""),
    );
}

/** The entries of the list `name` in the tab, each as its text without its parameters. */
function entries(tab: HTMLElement, name: string): string[] {
  return [...within(tab).getByRole("list", { name }).children].map(
    (item) => item.firstElementChild?.textContent ?? "",
  );
}

test("„In main mergen“ opens the tab Merge with step 1, and the answers lead through both steps to the result", async () => {
  const backend = musterhausBackend();
  const start = vi.spyOn(backend, "mergeStart");
  await twoBranches(backend);

  await branchMenu("variante", "In main mergen");

  const tab = await findMergeTab();
  expect(start).toHaveBeenCalledExactlyOnceWith("variante");
  expect(steps(tab)).toEqual(["Schritt 1 · 0/1 (gezeigt)", "Schritt 2 · 0/1", "Ergebnis"]);
  expect(within(tab).getByRole("button", { name: "Ergebnis" })).toBeDisabled();
  expect(entries(tab, "Schritt 1")).toEqual(["Wand wall-001 gelöscht (offen)"]);

  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));

  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 0/1 (gezeigt)", "Ergebnis"]),
  );
  expect(entries(tab, "Schritt 2")).toEqual(["Wand wall-002 gelöscht (offen)"]);

  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));

  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 1/1", "Ergebnis (gezeigt)"]),
  );
  expect(entries(tab, "Ergebnis")).toEqual(["Wand wall-001 gelöscht", "Wand wall-002 gelöscht"]);
  expect(within(tab).getByRole("button", { name: "Merge abschließen" })).toBeEnabled();

  // The steps stay open to look back.
  fireEvent.click(within(tab).getByRole("button", { name: "Schritt 1 · 1/1" }));
  expect(entries(tab, "Schritt 1")).toEqual(["Wand wall-001 gelöscht (behalten)"]);
});

test("the list of the merge stands in the tab Merge of the left panel, chosen at the start; the tab Merge in the middle shows only the views", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  expect(leftTabs()).toEqual(["Git (gewählt)", "Panels"]);

  await branchMenu("variante", "In main mergen");

  const list = await findMergeTab();
  expect(leftTabs()).toEqual(["Git", "Merge (gewählt)", "Panels"]);
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  expect(left).toContainElement(list);
  expect(within(list).getByRole("navigation", { name: "Schritte" })).toBeInTheDocument();
  expect(within(list).getByRole("list", { name: "Schritt 1" })).toBeInTheDocument();
  expect(within(list).getByRole("button", { name: "Alle behalten" })).toBeInTheDocument();
  expect(within(list).getByRole("button", { name: "Abbrechen" })).toBeInTheDocument();
  expect(
    await within(views()).findByRole("img", { name: "Grundriss main (Ziel)" }),
  ).toBeInTheDocument();
  expect(within(views()).queryByRole("navigation", { name: "Schritte" })).toBeNull();
  expect(within(views()).queryByRole("list", { name: "Schritt 1" })).toBeNull();
  expect(within(views()).queryByRole("button", { name: "Abbrechen" })).toBeNull();

  fireEvent.click(within(list).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(leftTabs()).toEqual(["Git (gewählt)", "Panels"]));
  expect(screen.queryByRole("tab", { name: TAB })).toBeNull();
});

test("„Merge abschließen“ closes the tab and loads the workspace with the merged state", async () => {
  const backend = musterhausBackend();
  const finish = vi.spyOn(backend, "mergeFinish");
  await twoBranches(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  const takeAll = await within(tab).findByRole("button", {
    name: "Alle ohne Widerspruch übernehmen",
  });
  fireEvent.click(takeAll);
  const button = await within(tab).findByRole("button", { name: "Merge abschließen" });

  fireEvent.click(button);

  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  expect(leftTabs()).toEqual(["Git (gewählt)", "Panels"]);
  expect(finish).toHaveBeenCalledOnce();
  const plan = await findPlan();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toBeDisabled();
});

test("„Abbrechen“ closes the tab and changes nothing", async () => {
  const backend = musterhausBackend();
  const abort = vi.spyOn(backend, "mergeAbort");
  await twoBranches(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();

  fireEvent.click(within(tab).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  expect(abort).toHaveBeenCalledOnce();
  const plan = await findPlan();
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]);
  expect(await backend.mergeState()).toEqual({ status: "ok", data: null });
});

test("a change in the current branch aborts the merge: the tab closes with the core's notice", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 0/1 (gezeigt)", "Ergebnis"]),
  );

  // Rückgängig brings back wall-001, which main deleted before its commit.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Der Merge von „variante“ wurde abgebrochen, weil sich „main“ geändert hat.",
  );
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  expect(leftTabs()).toEqual(["Git (gewählt)", "Panels"]);
  expect(await backend.mergeState()).toEqual({ status: "ok", data: null });
});

test("a merge the core refuses shows its message in the part Branches and opens no tab", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  // A Working Change: wall-002 deleted on main too.
  await deleteWall(await findPlan(), ON_WALL_002, []);

  await branchMenu("variante", "In main mergen");

  expect(await within(branchesPart()).findByRole("alert")).toHaveTextContent(
    "Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.",
  );
  expect(screen.queryByRole("tab", { name: TAB })).toBeNull();
});

/**
 * Musterhaus opened, with wall-001 3.2 m high on the branch `variante` and 3 m high on `main`,
 * each committed; `main` is current (#365).
 */
async function twoHeights(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findPlan();
  await findToolButton("Wand");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  const height = async (value: number) =>
    expect(
      (await backend.changeObjectParameters(["wall-001"], [{ key: "height", value }])).status,
    ).toBe("ok");
  await height(3.2);
  expect((await backend.modelCommit("Höher", "")).status).toBe("ok");
  await branchMenu("main", "Wechseln");
  await waitFor(() =>
    expect(within(branchesPart()).getByRole("button", { name: "main" })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
  await height(3.0);
  expect((await backend.modelCommit("Weniger hoch", "")).status).toBe("ok");
}

test("a contradiction shows both values per parameter with two choices, and the result stays greyed out until it is answered", async () => {
  const backend = musterhausBackend();
  const answer = vi.spyOn(backend, "mergeAnswer");
  await twoHeights(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 0/1 (gezeigt)", "Ergebnis"]),
  );

  const conflict = within(
    within(tab).getByRole("list", { name: "Widersprüche von wall-001" }),
  ).getByRole("group", { name: "Höhe" });
  const asTarget = within(conflict).getByRole("button", { name: "wie main: 3.00" });
  const asIncoming = within(conflict).getByRole("button", { name: "wie variante: 3.20" });
  expect(asTarget).toHaveAttribute("aria-pressed", "false");
  expect(asIncoming).toHaveAttribute("aria-pressed", "false");
  expect(within(tab).getByRole("button", { name: "Ergebnis" })).toBeDisabled();

  // „Alle ohne Widerspruch übernehmen“ leaves the contradiction open.
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await waitFor(() => expect(within(tab).queryByRole("alert")).toBeNull());
  expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 0/1 (gezeigt)", "Ergebnis"]);
  expect(within(tab).getByRole("button", { name: "Ergebnis" })).toBeDisabled();

  fireEvent.click(asIncoming);

  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 1/1", "Ergebnis (gezeigt)"]),
  );
  expect(answer).toHaveBeenCalledExactlyOnceWith("chg:wall-001|parameters.height", "incoming");
  expect(
    within(within(tab).getByRole("list", { name: "Parameter von wall-001" })).getByText(
      /^Höhe: 2\.80 → 3\.20$/,
    ),
  ).toBeInTheDocument();
  fireEvent.click(within(tab).getByRole("button", { name: "Schritt 2 · 1/1" }));
  expect(within(tab).getByRole("button", { name: "wie variante: 3.20" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the tab Merge shows the axis of a moved wall in metres with two decimals, not as JSON (#375)", async () => {
  const backend = musterhausBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findPlan();
  await findToolButton("Wand");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect((await backend.moveObjects(["wall-001"], [0.3, -0.4])).status).toBe("ok");
  expect((await backend.modelCommit("Verschoben", "")).status).toBe("ok");
  await branchMenu("main", "Wechseln");
  await waitFor(() =>
    expect(within(branchesPart()).getByRole("button", { name: "main" })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
  expect(
    (await backend.changeObjectParameters(["wall-002"], [{ key: "height", value: 3 }])).status,
  ).toBe("ok");
  expect((await backend.modelCommit("Höher", "")).status).toBe("ok");

  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() =>
    expect(steps(tab)).toEqual(["Schritt 1 · 1/1", "Schritt 2 · 0/1 (gezeigt)", "Ergebnis"]),
  );

  const parameters = within(tab).getByRole("list", { name: "Parameter von wall-001" });
  expect(within(parameters).getAllByRole("listitem").map((item) => item.textContent)).toEqual([
    "Achse: (0.00, 0.00) – (4.00, 0.00) → (0.30, -0.40) – (4.30, -0.40)",
  ]);
});
