import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent, viewportDrawCount } from "../src/viewport";
import { DEFAULT_COMPARE_COLORS } from "../src/workspace/CompareMode";
import { clientPoint, type Metres } from "./planSupport";
import {
  branchMenu,
  newBranchButton,
  switchToBranch,
} from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Drei Grundrisse im Tab Merge (#368): Ziel und hereinkommend, je gegen den gemeinsamen Stand
// gefärbt (neu, geändert, gelöscht; bestätigt grau), das Ergebnis erst nach beiden Schritten.
// Der aktuelle Eintrag ist in Liste und Grundriss markiert, ein Klick auf eine Zeile zeigt das
// Bauteil, ein Klick auf ein Bauteil markiert seine Zeile. Ein gekoppelter Ausschnitt. Die Liste
// steht im Tab Merge des linken Panels, die Grundrisse im Tab Merge in der Mitte (#377). In
// Schritt 1 und 2 stehen Ziel und hereinkommend als Splitscreen nebeneinander, danach ist das
// Ergebnis die große Ansicht links; jede Ansicht wechselt oben rechts ins Vollbild und zurück
// (#378). Oben links wählt jede Ansicht für sich ihre View: den Grundriss eines Storeys oder 3D
// mit allen Storeys ihres Stands, gleich gefärbt, mit gekoppelter Kamera (#379). Die Marken haben
// die Diff-Farben der Arbeitsumgebung, dieselben wie der Vergleich (#474).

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
 * wall-001, each committed; `main` is current. With `shownStorey`, its floor plan is shown
 * last. Then „In main mergen“ of `variante`; returns the list of the merge in the tab Merge of
 * the left panel (#377).
 */
async function mergeOfTwoBranches(
  backend: MockBackendClient,
  shownStorey?: string,
): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  let plan = await findPlan();
  await findToolButton("Wand");
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  await waitFor(() =>
    expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled(),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await deleteWall(plan, ON_WALL_002, ["wall-001"]);
  expect((await backend.modelCommit("Ohne wall-002", "")).status).toBe("ok");
  await switchToBranch("main");
  plan = await findPlan();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  await deleteWall(plan, ON_WALL_001, ["wall-002"]);
  expect((await backend.modelCommit("Ohne wall-001", "")).status).toBe("ok");
  if (shownStorey !== undefined) {
    fireEvent.click(screen.getByRole("tab", { name: `Grundriss ${shownStorey} · main` }));
    await screen.findByRole("img", { name: `Grundriss ${shownStorey}` });
  }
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

/** The floor plan of the view `name`, e.g. „main (Ziel)“; `null` while it shows none. */
function plan(name: string): HTMLElement | null {
  return within(views()).queryByRole("img", { name: `Grundriss ${name}` });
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

/** The marks of `plan`, a floor plan or a 3D view, as `<ID> <change>`, ` grau` once confirmed. */
function marks(plan: HTMLElement | null): string[] {
  return ((viewportContent(plan!) ?? modelViewportContent(plan!))?.marks ?? []).map(
    ({ entityId, change, confirmed }) => `${entityId} ${change}${confirmed ? " grau" : ""}`,
  );
}

/** The choice of the view at the top left of the view `name`, e.g. „main (Ziel)“ (#379). */
function viewChoice(name: string): HTMLSelectElement {
  return within(view(name)).getByRole("combobox", { name: "Ansicht" });
}

/** Chooses `choice`, a Storey or „3D“, for the view `name`. */
function chooseView(name: string, choice: string): void {
  const select = viewChoice(name);
  const option = within(select).getByRole<HTMLOptionElement>("option", { name: choice });
  fireEvent.change(select, { target: { value: option.value } });
}

/** The 3D view of the view `name`, once it is shown. */
function findModel(name: string): Promise<HTMLElement> {
  return within(view(name)).findByRole("img", { name: `3D ${name}` });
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
  // The others follow with the camera, at the next frame.
  await waitFor(() => expect(view(target)).toEqual(after));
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

test("each view chooses at its top left a Storey or 3D, switching one leaves the others", async () => {
  const backend = musterhausBackend();
  const scene = vi.spyOn(backend, "mergeScene");
  const model = vi.spyOn(backend, "mergeModelScene");
  await mergeOfTwoBranches(backend);
  await waitFor(() => expect(marks(plan("main (Ziel)"))).toEqual(["wall-001 deleted"]));

  // No switcher for all views any more; each view offers the Storeys, the highest first, and 3D.
  expect(within(views()).queryByRole("navigation", { name: "Geschoss der Grundrisse" })).toBeNull();
  expect(
    within(viewChoice("main (Ziel)"))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Obergeschoss", "Erdgeschoss", "3D"]);
  expect(viewChoice("main (Ziel)").selectedOptions[0]?.textContent).toBe("Erdgeschoss");

  chooseView("main (Ziel)", "Obergeschoss");

  await waitFor(() =>
    expect(viewportContent(plan("main (Ziel)")!)?.objectIds).toEqual(["wall-003"]),
  );
  expect(scene).toHaveBeenLastCalledWith("storey-upper");
  expect(marks(plan("main (Ziel)"))).toEqual([]);
  expect(viewportContent(plan("variante (hereinkommend)")!)?.objectIds).toEqual(["wall-001"]);
  expect(viewChoice("variante (hereinkommend)").selectedOptions[0]?.textContent).toBe(
    "Erdgeschoss",
  );
  // Nothing in 3D yet: no 3D scene asked for.
  expect(model).not.toHaveBeenCalled();

  chooseView("variante (hereinkommend)", "3D");

  const incoming = await findModel("variante (hereinkommend)");
  // All Storeys of variante, which deleted wall-002: that is drawn red from the common state.
  await waitFor(() =>
    expect(modelViewportContent(incoming)?.objectIds).toEqual(["wall-001", "wall-003"]),
  );
  expect(marks(incoming)).toEqual(["wall-002 deleted"]);
  expect(modelViewportContent(incoming)?.deletedIds).toEqual(["wall-002"]);
  expect(model).toHaveBeenCalledTimes(1);
  expect(model).toHaveBeenCalledWith("incoming");
  expect(viewportContent(plan("main (Ziel)")!)?.objectIds).toEqual(["wall-003"]);
  expect(plan("variante (hereinkommend)")).toBeNull();

  // Back to a floor plan and to 3D again: the 3D scene comes from memory until the next answer.
  chooseView("variante (hereinkommend)", "Erdgeschoss");
  await waitFor(() =>
    expect(viewportContent(plan("variante (hereinkommend)")!)?.objectIds).toEqual(["wall-001"]),
  );
  chooseView("variante (hereinkommend)", "3D");
  await findModel("variante (hereinkommend)");
  expect(model).toHaveBeenCalledTimes(1);
});

test("a Storey chosen again in a view is drawn with the buffers it had (#665)", async () => {
  await mergeOfTwoBranches(musterhausBackend());
  await waitFor(() => expect(marks(plan("main (Ziel)"))).toEqual(["wall-001 deleted"]));
  viewportDrawCount(plan("main (Ziel)")!)!.reset();

  chooseView("main (Ziel)", "Obergeschoss");
  await waitFor(() =>
    expect(viewportContent(plan("main (Ziel)")!)?.objectIds).toEqual(["wall-003"]),
  );
  chooseView("main (Ziel)", "Erdgeschoss");

  expect(marks(plan("main (Ziel)"))).toEqual(["wall-001 deleted"]);
  const { storey, marks: marked } = viewportDrawCount(plan("main (Ziel)")!)!.read().sources;
  expect(storey).toMatchObject({ built: 0, written: 0 });
  expect(marked).toMatchObject({ built: 0, written: 0 });
});

test("in 3D each view is coloured like its plan and follows the answers, a click on a component marks its row, the cameras move together", async () => {
  const backend = musterhausBackend();
  const model = vi.spyOn(backend, "mergeModelScene");
  const list = await mergeOfTwoBranches(backend);
  await waitFor(() => expect(marks(plan("main (Ziel)"))).toEqual(["wall-001 deleted"]));

  // A click on the row of wall-001 turns the 3D view of variante to it; a click there marks
  // its row in step 1, also while step 2 is shown.
  chooseView("variante (hereinkommend)", "3D");
  const incoming = await findModel("variante (hereinkommend)");
  await waitFor(() => expect(marks(incoming)).toEqual(["wall-002 deleted"]));
  expect(modelViewportContent(incoming)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(
    within(within(list).getByRole("list", { name: "Schritt 1" })).getAllByRole("listitem")[0]!,
  );
  await waitFor(() => {
    const { target } = modelViewportContent(incoming)!.camera;
    expect([target[0], target[1]]).toEqual([2, 0]);
  });
  fireEvent.click(within(list).getByRole("button", { name: /^Schritt 2/ }));
  await waitFor(() => expect(currentRow(list, "Schritt 2")).toBe("Wand wall-002 gelöscht (offen)"));
  expect(modelViewportContent(incoming)?.highlightedIds).toEqual([]);

  fireEvent.click(incoming, { clientX: 400, clientY: 300 });

  await waitFor(() => expect(currentRow(list, "Schritt 1")).toBe("Wand wall-001 gelöscht (offen)"));
  expect(modelViewportContent(incoming)?.highlightedIds).toEqual(["wall-001"]);

  // The 3D view of main takes the camera of the other; turning one turns both.
  chooseView("main (Ziel)", "3D");
  const target = await findModel("main (Ziel)");
  await waitFor(() =>
    expect(modelViewportContent(target)?.objectIds).toEqual(["wall-002", "wall-003"]),
  );
  expect(marks(target)).toEqual(["wall-001 deleted"]);
  const camera = (view: HTMLElement) => modelViewportContent(view)!.camera;
  expect(camera(target)).toEqual(camera(incoming));
  const before = camera(incoming);
  fireEvent.pointerDown(target, { clientX: 400, clientY: 300, button: 0, buttons: 1, pointerId: 1 });
  fireEvent.pointerMove(target, { clientX: 460, clientY: 280, buttons: 1, pointerId: 1 });
  fireEvent.pointerUp(target, { clientX: 460, clientY: 280, button: 0, pointerId: 1 });
  expect(camera(target)).not.toEqual(before);
  expect(camera(incoming)).toEqual(camera(target));
  fireEvent.wheel(incoming, { deltaY: 500, clientX: 400, clientY: 300 });
  expect(camera(target)).toEqual(camera(incoming));

  // Kept, the deletion of main turns grey; the 3D scenes are asked for anew after an answer.
  expect(model).toHaveBeenCalledTimes(2);
  fireEvent.click(within(list).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() => expect(marks(target)).toEqual(["wall-001 deleted grau"]));
  fireEvent.click(within(list).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await waitFor(() => expect(marks(incoming)).toEqual(["wall-002 deleted grau"]));

  // The result appears as a floor plan; in 3D it shows wall-003 alone.
  await waitFor(() => expect(plan("Ergebnis")).not.toBeNull());
  chooseView("Ergebnis", "3D");
  const result = await findModel("Ergebnis");
  await waitFor(() => expect(modelViewportContent(result)?.objectIds).toEqual(["wall-003"]));
  expect(marks(result)).toEqual(["wall-001 deleted", "wall-002 deleted"]);
  expect(model).toHaveBeenLastCalledWith("result");
  expect(camera(result)).toEqual(camera(target));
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
  fireEvent.keyDown(alone, { key: "Escape" });
  expect(viewNames()).toEqual(["Ergebnis", "main (Ziel)", "variante (hereinkommend)"]);
  expect(shown(plans().result)).toEqual(zoomed);
  // The others get the view with the camera of the zoomed one, at the next frame.
  await waitFor(() => expect(shown(plans().target)).toEqual(zoomed));
  expect(shown(plans().incoming)).toEqual(zoomed);
});

test("Escape ends the full screen only from within the tab, and not once something else took it", async () => {
  const list = await mergeOfTwoBranches(musterhausBackend());
  await waitFor(() => expect(marks(plans().target)).toEqual(["wall-001 deleted"]));
  fireEvent.click(within(view("main (Ziel)")).getByRole("button", { name: "Vollbild" }));
  expect(viewNames()).toEqual(["main (Ziel)"]);

  // In the list of the merge on the left, Escape is not for the views.
  const step = within(list).getAllByRole("button")[0];
  step.focus();
  fireEvent.keyDown(step, { key: "Escape" });
  expect(viewNames()).toEqual(["main (Ziel)"]);

  // Nor in the tab once an element in it handled Escape itself.
  const choice = viewChoice("main (Ziel)");
  const handle = (event: KeyboardEvent) => event.preventDefault();
  choice.addEventListener("keydown", handle);
  fireEvent.keyDown(choice, { key: "Escape" });
  choice.removeEventListener("keydown", handle);
  expect(viewNames()).toEqual(["main (Ziel)"]);

  // Within the tab it ends the full screen.
  fireEvent.keyDown(within(view("main (Ziel)")).getByRole("img"), { key: "Escape" });
  expect(viewNames()).toEqual(["main (Ziel)", "variante (hereinkommend)"]);
});

test("each view starts with the Storey of the floor plan shown last, the list keeps the highest first", async () => {
  await mergeOfTwoBranches(musterhausBackend(), "Obergeschoss");

  await waitFor(() =>
    expect(viewportContent(plan("main (Ziel)")!)?.objectIds).toEqual(["wall-003"]),
  );
  for (const name of ["main (Ziel)", "variante (hereinkommend)"]) {
    expect(viewChoice(name).selectedOptions[0]?.textContent).toBe("Obergeschoss");
  }
  expect(
    within(viewChoice("main (Ziel)"))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Obergeschoss", "Erdgeschoss", "3D"]);
});

/**
 * Marks with every change a merge knows, on the walls of {@link musterhaus}: the target has
 * wall-001 deleted and wall-002 new, the incoming branch wall-001 changed and wall-002 deleted
 * and confirmed. Set before the merge starts.
 */
function markEveryChange(backend: MockBackendClient): void {
  const marks = {
    target: [
      { entityId: "wall-001", change: "deleted", confirmed: false },
      { entityId: "wall-002", change: "created", confirmed: false },
    ],
    incoming: [
      { entityId: "wall-001", change: "updated", confirmed: false },
      { entityId: "wall-002", change: "deleted", confirmed: true },
    ],
  } as const;
  const plans = backend.mergeScene.bind(backend);
  vi.spyOn(backend, "mergeScene").mockImplementation(async (storeyId) => {
    const answer = await plans(storeyId);
    if (answer.status !== "ok") {
      return answer;
    }
    const { target, incoming } = answer.data;
    return {
      ...answer,
      data: {
        ...answer.data,
        target: { ...target, marks: [...marks.target] },
        incoming: { ...incoming, marks: [...marks.incoming] },
      },
    };
  });
  const models = backend.mergeModelScene.bind(backend);
  vi.spyOn(backend, "mergeModelScene").mockImplementation(async (side) => {
    const answer = await models(side);
    if (answer.status !== "ok" || answer.data === null || side === "result") {
      return answer;
    }
    return { ...answer, data: { ...answer.data, marks: [...marks[side]] } };
  });
}

/** How `plan`, a floor plan or a 3D view, draws its marks: `<ID> <colour>`, ` gestrichelt`. */
function drawnMarks(plan: HTMLElement | null): string[] {
  return ((viewportContent(plan!) ?? modelViewportContent(plan!))?.marks ?? []).map(
    ({ entityId, colour, dashed }) => `${entityId} ${colour}${dashed ? " gestrichelt" : ""}`,
  );
}

test("the marks have the diff colours of the working environment, in the floor plan and in 3D, and new colours at once", async () => {
  const backend = musterhausBackend();
  markEveryChange(backend);
  await mergeOfTwoBranches(backend);
  const { unchanged, deleted, added, changed } = DEFAULT_COMPARE_COLORS;

  await waitFor(() =>
    expect(drawnMarks(plan("main (Ziel)"))).toEqual([
      `wall-001 ${deleted} gestrichelt`,
      `wall-002 ${added}`,
    ]),
  );
  expect(drawnMarks(plan("variante (hereinkommend)"))).toEqual([
    `wall-001 ${changed}`,
    `wall-002 ${unchanged} gestrichelt`,
  ]);
  chooseView("variante (hereinkommend)", "3D");
  const model = await findModel("variante (hereinkommend)");
  await waitFor(() =>
    expect(drawnMarks(model)).toEqual([`wall-001 ${changed}`, `wall-002 ${unchanged}`]),
  );

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  const group = within(dialog).getByRole("group", { name: "Diff-Farben (Vergleich und Merge)" });
  for (const [label, value] of [
    ["Unverändert", "#111111"],
    ["Gelöscht", "#222222"],
    ["Hinzugefügt", "#333333"],
    ["Geändert", "#444444"],
  ]) {
    fireEvent.change(within(group).getByLabelText(label), { target: { value } });
  }
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(drawnMarks(plan("main (Ziel)"))).toEqual([
      "wall-001 #222222 gestrichelt",
      "wall-002 #333333",
    ]),
  );
  expect(drawnMarks(model)).toEqual(["wall-001 #444444", "wall-002 #111111"]);
});
