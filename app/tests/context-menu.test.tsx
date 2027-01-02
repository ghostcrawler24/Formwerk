import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { ContextMenu } from "../src/workspace/ContextMenu";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";

/*
 * Rechtsklick-Menü am Bauteil (#84): ein Rechtsklick auf ein Bauteil öffnet am Zeiger
 * *Löschen*, *Bezugsseite*, *Schnittpunkt* (seit #151) und *Eigenschaften* (öffnet seit #96
 * den Einstellungsdialog aus M3), seit #142 auch *Alle gleichen auswählen* (siehe
 * `select-same.test.tsx`), seit #175 die Layer-Einträge (siehe `layer-context-menu.test.tsx`);
 * eine begonnene Aktion
 * bricht er ab wie Escape, ohne Menü.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x and 0.24 m thick, the axis in the middle. When it opens, the plan of the
 * Erdgeschoss shows them in its middle, around (2, 1.5), at about 148 px per metre:
 * wall-001 lies at y ≈ 522 px, wall-002 at y ≈ 78 px.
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

/**
 * Screen positions in the plan of {@link musterhaus}: on the bodies, about 6 px beside the
 * axes, so off the reference lines; and between the walls, beside both.
 */
const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };
const BESIDE: Metres = { x: 2, y: 1.5 };

/** The middle of the view in {@link musterhaus}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** The mock with the project {@link musterhaus} on disk. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** The button of the command `label` in the topbar. */
function command(label: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: label });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** A right click at `position` in the plan, as the browser sends it. */
function rightClick(plan: HTMLElement, position: { clientX: number; clientY: number }) {
  fireEvent.contextMenu(plan, { button: 2, ...position });
}

/** The screen position of the project `point` in `plan`, which shows {@link CENTRE} in its middle. */
function at(plan: HTMLElement, point: Metres): { clientX: number; clientY: number } {
  return clientPoint(plan, point, CENTRE);
}

/** The guide lines (Hilfslinien) of the preview of `plan`. */
function guides(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "guideLine");
}

/** The segments of „Messen“ (lines) in the preview of `plan`. */
function segments(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

test("a right click on a wall not selected selects it and opens the menu at the pointer; „Löschen“ deletes it like Entf, in one Undo Step", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));

  const pointer = at(plan, ON_WALL_001);
  rightClick(plan, pointer);

  const menu = await screen.findByRole("menu");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(menu).toHaveStyle({ left: `${pointer.clientX}px`, top: `${pointer.clientY}px` });
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent)).toEqual([
    "Löschen",
    "Bezugsseite",
    "Schnittpunkt",
    "Eigenschaften",
    // #592
    "Darstellung in dieser View…",
    "Alle gleichen auswählen: gleicher Typ",
    "Alle gleichen auswählen: gleicher Aufbau",
    "Alle gleichen auswählen: gleicher Layer",
    // #325
    "Ausschneiden",
    "Kopieren",
    "Einfügen",
    // #383
    "Kommentar…",
    // #412
    "Issue…",
    "Layer ausblenden",
    "Layer sperren",
    "Alle anderen Layer ausblenden",
  ]);
  expect(within(menu).getByRole("menuitem", { name: "Eigenschaften" })).not.toHaveAttribute(
    "aria-disabled",
  );

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Löschen" }));

  expect(screen.queryByRole("menu")).toBeNull();
  expect(deleteObjects).toHaveBeenCalledOnce();
  expect(deleteObjects).toHaveBeenCalledWith(["wall-001"]);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Löschen (Strg+Z)"),
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

test("a right click on a wall of a multiple selection keeps the selection; „Bezugsseite“ switches all selected walls in one call", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });

  rightClick(plan, at(plan, ON_WALL_002));
  const menu = await screen.findByRole("menu");

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Bezugsseite" }));
  expect(switchReferenceSides).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-002"]);
  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute(
      "title",
      "Rückgängig: Bezugsseite ändern (Strg+Z)",
    ),
  );
});

test("a right click beside every wall opens no menu and keeps the selection", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(plan, at(plan, ON_WALL_001));

  rightClick(plan, at(plan, BESIDE));

  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("a right click cancels a begun move like Escape and opens no menu; the selection stays", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, at(plan, ON_WALL_001));
  // A click on the body of the selected wall starts the move.
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken");

  rightClick(plan, at(plan, ON_WALL_002));

  expect(statusbar).not.toHaveTextContent("Zielpunkt klicken");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(moveObjects).not.toHaveBeenCalled();
});

test("a right click drops the first point of a wall like Escape and opens no menu; „Wand“ stays on", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.click(plan, at(plan, BESIDE));

  rightClick(plan, at(plan, ON_WALL_001));

  expect(screen.queryByRole("menu")).toBeNull();
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true");
  // The next click is a first point again.
  fireEvent.click(plan, at(plan, { x: 2.7, y: 1.5 }));
  expect(createWall).not.toHaveBeenCalled();

  // Without a first point, „Wand“ opens no menu either.
  rightClick(plan, at(plan, ON_WALL_001));
  rightClick(plan, at(plan, ON_WALL_001));
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("a right click ends the measurement like Escape and opens no menu; „Messen“ stays on", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.keyDown(document.body, { key: "m" });
  fireEvent.click(plan, at(plan, { x: 0, y: 1 }));
  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 3, y: 2 }), pointerId: 1 });
  await waitFor(() => expect(segments(plan)).toHaveLength(2));

  rightClick(plan, at(plan, ON_WALL_001));

  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => expect(segments(plan)).toEqual([]));
  expect(document.querySelector(".statusbar-measurement")).toBeNull();
  expect(toolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("a right click cancels „Benutzerursprung setzen“ like Escape and opens no menu: the next click sets no user origin", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(snapButton("Benutzerursprung setzen"));
  expect(snapButton("Benutzerursprung setzen")).toHaveAttribute("aria-pressed", "true");

  rightClick(plan, at(plan, ON_WALL_001));

  expect(screen.queryByRole("menu")).toBeNull();
  expect(snapButton("Benutzerursprung setzen")).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(plan, at(plan, BESIDE));
  expect(snapButton("Benutzerursprung zurücksetzen")).toBeDisabled();
  expect(viewportContent(plan)?.preview.filter((shape) => shape.kind === "userOrigin")).toEqual(
    [],
  );
});

test("a right click clears the kept points of the track, which alone keep no menu shut", async () => {
  const plan = await openPlan(musterhausBackend());
  // Rests 500 ms on the end (4, 3) of wall-002, so the track keeps it.
  const keepEnd = () => {
    fireEvent.pointerMove(plan, { ...at(plan, { x: 4, y: 3 }), pointerId: 1 });
    act(() => {
      vi.advanceTimersByTime(500);
    });
  };
  // 1 m right of the end, 3 px above its height: on its horizontal track line.
  const besideEnd = () => {
    fireEvent.pointerMove(plan, { ...at(plan, { x: 5, y: 3.02 }), pointerId: 1 });
  };
  fireEvent.click(plan, at(plan, ON_WALL_001));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });

  // With a move begun, the kept point gives a track line; the right click cancels the move.
  keepEnd();
  fireEvent.click(plan, at(plan, ON_WALL_001));
  besideEnd();
  expect(guides(plan).length).toBeGreaterThan(0);
  rightClick(plan, at(plan, ON_WALL_001));
  expect(screen.queryByRole("menu")).toBeNull();

  // Kept points alone: the menu opens, and they are gone.
  keepEnd();
  rightClick(plan, at(plan, ON_WALL_001));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.click(plan, at(plan, ON_WALL_001));
  besideEnd();
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Zielpunkt klicken");
  expect(guides(plan)).toEqual([]);
});

test("Escape, a click beside and switching the tab close the menu without a change; the selection stays", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const plan = await openPlan(backend);

  rightClick(plan, at(plan, ON_WALL_001));
  fireEvent.keyDown(await screen.findByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  // Escape went to the menu alone, not on to the tools: the selection stays.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  rightClick(plan, at(plan, ON_WALL_001));
  // The menu lies on a backdrop over the whole window; a click beside the menu hits it.
  const backdrop = (await screen.findByRole("menu")).parentElement as HTMLElement;
  fireEvent.pointerDown(backdrop, { button: 0 });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  rightClick(plan, at(plan, ON_WALL_001));
  // F3, pressed in the menu, switches to the tab 3D.
  fireEvent.keyDown(within(await screen.findByRole("menu")).getAllByRole("menuitem")[0], {
    key: "F3",
  });
  await screen.findByRole("img", { name: "3D" });
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(deleteObjects).not.toHaveBeenCalled();
});

test("the arrow keys move between the entries and go round at the ends, Enter runs one", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  rightClick(plan, at(plan, ON_WALL_001));
  const menu = await screen.findByRole("menu");
  const entry = (name: string) => within(menu).getByRole("menuitem", { name });
  const press = (key: string) => fireEvent.keyDown(document.activeElement as HTMLElement, { key });
  expect(entry("Löschen")).toHaveFocus();

  press("ArrowDown");
  expect(entry("Bezugsseite")).toHaveFocus();
  press("ArrowDown");
  expect(entry("Eigenschaften")).toHaveFocus();
  press("ArrowDown");
  expect(entry("Alle gleichen auswählen: gleicher Typ")).toHaveFocus();
  press("ArrowUp");
  press("ArrowUp");
  press("ArrowUp");
  expect(entry("Löschen")).toHaveFocus();
  press("ArrowUp");
  expect(entry("Alle anderen Layer ausblenden")).toHaveFocus();
  press("ArrowDown");
  expect(entry("Löschen")).toHaveFocus();
  press("ArrowDown");
  expect(entry("Bezugsseite")).toHaveFocus();

  press("Enter");

  expect(switchReferenceSides).toHaveBeenCalledExactlyOnceWith(["wall-001"]);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("„Eigenschaften“ opens the settings dialog of M3 with the values of the wall; OK changes it in one Undo Step", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  rightClick(plan, at(plan, ON_WALL_001));
  const menu = await screen.findByRole("menu");

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Eigenschaften" }));

  expect(screen.queryByRole("menu")).toBeNull();
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const height = await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  expect(height).toHaveValue("2.80");
  expect(within(dialog).getByRole("textbox", { name: "Dicke (m)" })).toHaveValue("0.24");
  expect(within(dialog).getByRole("combobox", { name: "Bezugsseite" })).toHaveValue("center");

  fireEvent.change(height, { target: { value: "3.20" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledExactlyOnceWith(["wall-001"], [{ key: "height", value: 3.2 }]);
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Einstellungen ändern (Strg+Z)"),
  );
});

test("„Eigenschaften“ on a wall of a multiple selection opens the settings of all selected walls", async () => {
  const backend = musterhausBackend();
  const parameters = vi.spyOn(backend, "objectParameters");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  rightClick(plan, at(plan, ON_WALL_002));
  const menu = await screen.findByRole("menu");

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Eigenschaften" }));

  await screen.findByRole("dialog", { name: "Einstellungen" });
  await waitFor(() => expect(parameters).toHaveBeenCalledWith(["wall-001", "wall-002"]));
});

test("a blocked deletion from the menu shows its message as a toast, and the selection stays", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "Die Bauteile wurden nicht gelöscht: wall wall-001 must declare parameters.height.";
  vi.spyOn(backend, "deleteObjects").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data, entries: [] },
  });

  rightClick(plan, at(plan, ON_WALL_001));
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Löschen" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("an error of the backend from the menu shows as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  vi.spyOn(backend, "switchReferenceSides").mockResolvedValueOnce({
    status: "error",
    error: { message: "Die Datei ist gesperrt." },
  });

  rightClick(plan, at(plan, ON_WALL_001));
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Bezugsseite" }));

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Datei ist gesperrt.");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("a menu that would stick out of the window at the right or below moves back into it (#652)", async () => {
  const size = { width: 230, height: 300 };
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(size.width);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(size.height);
  const { innerWidth, innerHeight } = window;

  render(
    <ContextMenu
      x={innerWidth - 100}
      y={innerHeight - 50}
      items={[{ id: "delete", label: "Löschen", run: () => {} }]}
      onClose={() => {}}
    />,
  );

  expect(screen.getByRole("menu")).toHaveStyle({
    left: `${innerWidth - size.width}px`,
    top: `${innerHeight - size.height}px`,
  });
});
