import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Drei Grundrisse im Tab Merge (#368): Ziel und hereinkommend, je gegen den gemeinsamen Stand
// gefärbt (neu, geändert, gelöscht; bestätigt grau), das Ergebnis erst nach beiden Schritten.
// Der aktuelle Eintrag ist in Liste und Grundriss markiert, ein Klick auf eine Zeile zeigt das
// Bauteil, ein Klick auf ein Bauteil markiert seine Zeile. Ein gemeinsamer Storey-Wechsler und
// ein gekoppelter Ausschnitt. Die Liste steht im Tab Merge des linken Panels, die Grundrisse im
// Tab Merge in der Mitte (#377). In Schritt 1 und 2 stehen Ziel und hereinkommend als
// Splitscreen nebeneinander, danach ist das Ergebnis die große Ansicht links; jede Ansicht
// wechselt oben rechts ins Vollbild und zurück (#378).

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus: in the Erdgeschoss the walls wall-001 on y = 0 and wall-002 on
 * y = 3, each 4 m along x; in the Obergeschoss wall-003 on y = 6.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
  ];
  return project;
}

/** On the body of wall-001 and of wall-002, beside their axes, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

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

/** A click on `at` in `plan`, at the view it shows now. */
function clickAt(plan: HTMLElement, at: Metres): void {
  fireEvent.click(plan, clientPoint(plan, at, viewportContent(plan)?.centre));
}

/** Deletes the wall at `at` in `plan` and waits until only `left` remain. */
async function deleteWall(plan: HTMLElement, at: Metres, left: string[]): Promise<void> {
  clickAt(plan, at);
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(left));
}

/**
 * Musterhaus opened, with the branch `variante` without wall-002 and `main` without
 * wall-001, each committed; `main` is current. Then „In main mergen“ of `variante`; returns
 * the list of the merge in the tab Merge of the left panel (#377).
 */
async function mergeOfTwoBranches(backend: MockBackendClient): Promise<HTMLElement> {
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
  await branchMenu("variante", "In main mergen");
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  return screen.getByRole("region", { name: TAB });
}

/** The tab Merge in the middle, with the views of the merge (#377). */
function views(): HTMLElement {
  return screen.getByRole("tabpanel", { name: TAB });
}

/** The three floor plans of the tab: target, incoming, result (`null` before it exists). */
function plans(): {
  target: HTMLElement;
  incoming: HTMLElement;
  result: HTMLElement | null;
} {
  return {
    target: within(views()).getByRole("img", { name: "Grundriss main (Ziel)" }),
    incoming: within(views()).getByRole("img", { name: "Grundriss variante (hereinkommend)" }),
    result: within(views()).queryByRole("img", { name: "Grundriss Ergebnis" }),
  };
}

/** The views of the tab by their names, in the order they stand. */
function viewNames(): string[] {
  return within(views())
    .getAllByRole("group")
    .map((view) => view.getAttribute("aria-label") ?? "");
}

/** The view `name` of the tab, e.g. „main (Ziel)“. */
function view(name: string): HTMLElement {
  return within(views()).getByRole("group", { name });
}

/** The marks of `plan` as `<ID> <change>`, ` grau` once confirmed. */
function marks(plan: HTMLElement | null): string[] {
  return (viewportContent(plan!)?.marks ?? []).map(
    ({ entityId, change, confirmed }) => `${entityId} ${change}${confirmed ? " grau" : ""}`,
  );
}

/** The row of the list `name` that is the current entry, as its text without its parameters. */
function currentRow(list: HTMLElement, name: string): string | null {
  const row = [...within(list).getByRole("list", { name }).children].find(
    (item) => item.getAttribute("aria-current") === "true",
  );
  return row === undefined ? null : (row.firstElementChild?.textContent ?? "");
}

test("the plans of the target and of the incoming branch are coloured against the common state, the result comes after both steps", async () => {
  const backend = musterhausBackend();
  const scene = vi.spyOn(backend, "mergeScene");
  const list = await mergeOfTwoBranches(backend);

  await waitFor(() => expect(marks(plans().target)).toEqual(["wall-001 deleted"]));
  expect(scene).toHaveBeenCalledWith("storey-ground");
  const { target, incoming, result } = plans();
  expect(viewportContent(target)?.objectIds).toEqual(["wall-002"]);
  expect(viewportContent(incoming)?.objectIds).toEqual(["wall-001"]);
  expect(marks(incoming)).toEqual(["wall-002 deleted"]);
  expect(result).toBeNull();

  // Kept, the deletion of main turns grey.
  fireEvent.click(within(list).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() => expect(marks(plans().target)).toEqual(["wall-001 deleted grau"]));
  expect(plans().result).toBeNull();

  fireEvent.click(within(list).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await waitFor(() => expect(plans().result).not.toBeNull());
  expect(marks(plans().incoming)).toEqual(["wall-002 deleted grau"]);
  expect(viewportContent(plans().result!)?.objectIds).toEqual([]);
  expect(marks(plans().result)).toEqual(["wall-001 deleted", "wall-002 deleted"]);
});

test("the current entry is marked in its list and in the plans; a click on a component marks its row, a click on a row shows its component", async () => {
  const list = await mergeOfTwoBranches(musterhausBackend());
  await waitFor(() => expect(marks(plans().target)).toEqual(["wall-001 deleted"]));

  // The first open entry of step 1: wall-001, which only the incoming plan still shows.
  expect(currentRow(list, "Schritt 1")).toBe("Wand wall-001 gelöscht (offen)");
  expect(viewportContent(plans().incoming)?.highlightedIds).toEqual(["wall-001"]);
  expect(viewportContent(plans().target)?.highlightedIds).toEqual([]);

  // wall-002, which variante deleted, in the plan of main: its entry in step 2.
  clickAt(plans().target, ON_WALL_002);

  await waitFor(() => expect(currentRow(list, "Schritt 2")).toBe("Wand wall-002 gelöscht (offen)"));
  expect(viewportContent(plans().target)?.highlightedIds).toEqual(["wall-002"]);
  expect(viewportContent(plans().incoming)?.highlightedIds).toEqual([]);

  // Back in step 1, a click on the row of wall-001 shows it in the middle of all plans.
  fireEvent.click(within(list).getByRole("button", { name: /^Schritt 1/ }));
  const row = within(within(list).getByRole("list", { name: "Schritt 1" })).getAllByRole(
    "listitem",
  )[0];
  fireEvent.click(row);

  await waitFor(() => expect(row).toHaveAttribute("aria-current", "true"));
  for (const plan of [plans().target, plans().incoming]) {
    expect(viewportContent(plan)?.centre.x).toBeCloseTo(2);
    expect(viewportContent(plan)?.centre.y).toBeCloseTo(0);
  }
  expect(viewportContent(plans().incoming)?.highlightedIds).toEqual(["wall-001"]);
});

test("zooming and moving one plan zoom and move the others with it", async () => {
  const list = await mergeOfTwoBranches(musterhausBackend());
  fireEvent.click(within(list).getByRole("button", { name: "Alle behalten" }));
  fireEvent.click(
    await within(list).findByRole("button", { name: "Alle ohne Widerspruch übernehmen" }),
  );
  await waitFor(() => expect(plans().result).not.toBeNull());
  const { target, incoming, result } = plans();
  const view = (plan: HTMLElement | null) => {
    const content = viewportContent(plan!)!;
    return { centre: content.centre, pixelsPerMetre: content.pixelsPerMetre };
  };
  await waitFor(() => expect(view(result)).toEqual(view(target)));
  const before = view(incoming);

  // Ten notches further away, about a point beside the middle.
  fireEvent.wheel(incoming, { deltaY: 1000, ...clientPoint(incoming, { x: 0, y: 0 }, before.centre) });

  const after = view(incoming);
  expect(after.pixelsPerMetre).toBeLessThan(before.pixelsPerMetre);
  expect(view(target)).toEqual(after);
  expect(view(result)).toEqual(after);

  // The middle button moves the view: drag 50 px to the right in the result.
  const middle = clientPoint(result!, after.centre, after.centre);
  fireEvent.pointerDown(result!, { ...middle, button: 1, buttons: 4, pointerId: 1 });
  fireEvent.pointerMove(result!, { ...middle, clientX: middle.clientX + 50, buttons: 4, pointerId: 1 });
  fireEvent.pointerUp(result!, { ...middle, clientX: middle.clientX + 50, button: 1, pointerId: 1 });

  const moved = view(result);
  expect(moved.centre.x).not.toBeCloseTo(after.centre.x);
  expect(view(target)).toEqual(moved);
  expect(view(incoming)).toEqual(moved);
});

test("the Storey switcher of the tab shows the same Storey in all plans", async () => {
  const backend = musterhausBackend();
  const scene = vi.spyOn(backend, "mergeScene");
  await mergeOfTwoBranches(backend);
  const switcher = within(views()).getByRole("navigation", { name: "Geschoss der Grundrisse" });
  expect(within(switcher).getByRole("button", { name: "Erdgeschoss" })).toHaveAttribute(
    "aria-current",
    "true",
  );

  fireEvent.click(within(switcher).getByRole("button", { name: "Obergeschoss" }));

  await waitFor(() =>
    expect(viewportContent(plans().target)?.objectIds).toEqual(["wall-003"]),
  );
  expect(scene).toHaveBeenLastCalledWith("storey-upper");
  expect(viewportContent(plans().incoming)?.objectIds).toEqual(["wall-003"]);
  expect(marks(plans().target)).toEqual([]);
  expect(within(switcher).getByRole("button", { name: "Obergeschoss" })).toHaveAttribute(
    "aria-current",
    "true",
  );
});

test("in step 1 and 2 target and incoming stand side by side, then the result is the large view; each view goes to full screen and back", async () => {
  const list = await mergeOfTwoBranches(musterhausBackend());
  await waitFor(() => expect(marks(plans().target)).toEqual(["wall-001 deleted"]));

  // Splitscreen of the two branches, without room for a result that is not there yet.
  expect(viewNames()).toEqual(["main (Ziel)", "variante (hereinkommend)"]);
  expect(view("main (Ziel)").parentElement).toHaveClass("merge-plans-row--split");
  expect(within(views()).queryByText(/Das Ergebnis erscheint/)).toBeNull();

  // Full screen of the incoming branch: it alone fills the tab, its button leads back.
  fireEvent.click(within(view("variante (hereinkommend)")).getByRole("button", { name: "Vollbild" }));
  expect(viewNames()).toEqual(["variante (hereinkommend)"]);
  expect(
    viewportContent(within(view("variante (hereinkommend)")).getByRole("img"))?.highlightedIds,
  ).toEqual(["wall-001"]);
  fireEvent.click(
    within(view("variante (hereinkommend)")).getByRole("button", { name: "Splitscreen" }),
  );
  expect(viewNames()).toEqual(["main (Ziel)", "variante (hereinkommend)"]);

  // All answered: the result, large on the left, the two branches beside it.
  fireEvent.click(within(list).getByRole("button", { name: "Alle behalten" }));
  fireEvent.click(
    await within(list).findByRole("button", { name: "Alle ohne Widerspruch übernehmen" }),
  );
  await waitFor(() => expect(plans().result).not.toBeNull());
  expect(viewNames()).toEqual(["Ergebnis", "main (Ziel)", "variante (hereinkommend)"]);
  expect(view("Ergebnis").parentElement).toHaveClass("merge-plans-row--result");

  // Full screen of the result, zoomed there, back with Escape: the others show its view.
  fireEvent.click(within(view("Ergebnis")).getByRole("button", { name: "Vollbild" }));
  expect(viewNames()).toEqual(["Ergebnis"]);
  const shown = (plan: HTMLElement | null) => {
    const content = viewportContent(plan!)!;
    return { centre: content.centre, pixelsPerMetre: content.pixelsPerMetre };
  };
  const alone = within(view("Ergebnis")).getByRole("img");
  const before = shown(alone);
  fireEvent.wheel(alone, { deltaY: 1000, ...clientPoint(alone, { x: 0, y: 0 }, before.centre) });
  const zoomed = shown(alone);
  expect(zoomed.pixelsPerMetre).toBeLessThan(before.pixelsPerMetre);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewNames()).toEqual(["Ergebnis", "main (Ziel)", "variante (hereinkommend)"]);
  expect(shown(plans().result)).toEqual(zoomed);
  expect(shown(plans().target)).toEqual(zoomed);
  expect(shown(plans().incoming)).toEqual(zoomed);
});
