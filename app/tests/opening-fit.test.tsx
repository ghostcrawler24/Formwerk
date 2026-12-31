import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { chooseFromMenu, findToolButton, showOtherPanels } from "./shellButtons";

// „In Wand einpassen“, Hinweis schmale Tür und Sprung aus dem Panel „Prüfung“ (#347), mit
// ADR 0018: Eine Öffnung, die aus ihrer Wand ragt, hat keine Zeile im Panel, keinen Zähler und
// kein Warnsymbol, nur eine Benachrichtigung im Einstellungsdialog mit „In Wand einpassen“
// (auch im Rechtsklick-Menü). Eine Zeile „berührt die Wand nicht“ wählt die Öffnung aus, zeigt
// sie und passt sie mit einem Knopf ein; eine schmale Tür ist ein Hinweis, den die
// Arbeitsumgebung ausblenden kann.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the holes of window-001 (5.8 m, reaching beyond the wall) and window-002 (2 m, in it). */
const ON_WINDOW_001: Metres = { x: 5.8, y: 0.05 };
const ON_WINDOW_002: Metres = { x: 2, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** An opening of wall-001 of `kind`, 1.0 m wide unless said, with its centre `centre` metres along it. */
function opening(
  entityId: string,
  centre: number,
  more: Partial<SceneOpening> = {},
): SceneOpening {
  const width = more.width ?? 1;
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [centre - width / 2, 0],
      [centre + width / 2, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
    ...more,
  };
}

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with `openings`. */
function musterhausBackend(openings: SceneOpening[]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  await showOtherPanels();
  return plan;
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** The panel „Prüfung“. */
function panel(): HTMLElement {
  return screen.getByRole("region", { name: "Prüfung" });
}

/** The row of the panel that names `entityId`. */
function rowOf(entityId: string): HTMLElement {
  const row = within(panel())
    .getAllByRole("row")
    .find((candidate) => within(candidate).queryByText(entityId) !== null);
  if (row === undefined) {
    throw new Error(`no row of ${entityId}`);
  }
  return row;
}

/** The levels of the rows of the panel with the IDs they name, the column heads left out. */
function levels(): string[][] {
  return within(panel())
    .queryAllByRole("row")
    .slice(1)
    .map((row) => within(row).getAllByRole("cell"))
    .map(([level, id]) => [level.textContent ?? "", id.textContent ?? ""]);
}

/** The counters in the status bar. */
function counters(): string | null {
  return within(screen.getByRole("contentinfo")).getByText(/^\d+ Fehler · \d+ Warnung(en)?$/)
    .textContent;
}

/** The centres of the openings as the backend has them now. */
async function centres(backend: MockBackendClient): Promise<Record<string, number>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    (state.data.scenes[0].openings ?? []).map(({ entityId, centerDistance }) => [
      entityId,
      centerDistance,
    ]),
  );
}

test("a window that reaches beyond its wall has no row in the panel „Prüfung“, no count in the status bar and no sign in the plan", async () => {
  const backend = musterhausBackend([opening("window-001", 5.8), opening("window-002", 2)]);
  const plan = await openPlan(backend);

  expect(levels()).toEqual([]);
  expect(counters()).toBe("0 Fehler · 0 Warnungen");
  expect(viewportContent(plan)?.preview.filter((shape) => shape.kind !== "outlines")).toEqual([]);
});

test("a window that does not touch its wall has a row in the panel „Prüfung“ with the button „In Wand einpassen“, which shifts it into the wall and takes the row away", async () => {
  const backend = musterhausBackend([opening("window-001", 7)]);
  const fit = vi.spyOn(backend, "fitOpenings");
  await openPlan(backend);
  expect(levels()).toEqual([["Fehler", "window-001"]]);

  fireEvent.click(within(rowOf("window-001")).getByRole("button", { name: "In Wand einpassen" }));

  await waitFor(() => expect(levels()).toEqual([]));
  expect(fit).toHaveBeenCalledExactlyOnceWith(["window-001"]);
  expect(await centres(backend)).toEqual({ "window-001": 5.5 });
  expect(counters()).toBe("0 Fehler · 0 Warnungen");
});

test("a click on a row of the panel selects the component and moves the plan to it", async () => {
  const backend = musterhausBackend([opening("window-001", 7)]);
  const plan = await openPlan(backend);
  expect(viewportContent(plan)?.centre).not.toEqual({ x: 7, y: 0 });

  fireEvent.click(within(rowOf("window-001")).getByText("window-001"));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001"]));
  expect(viewportContent(plan)?.centre).toEqual({ x: 7, y: 0 });
});

/** Opens the settings dialog of the opening at `point` with a double click. */
async function settingsOf(plan: HTMLElement, point: Metres): Promise<HTMLElement> {
  fireEvent.pointerMove(plan, { ...at(plan, point), pointerId: 1 });
  fireEvent.click(plan, at(plan, point));
  fireEvent.dblClick(plan, at(plan, point));
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

test("the settings dialog of a window that reaches beyond its wall notes it with the direction, and „In Wand einpassen“ there fits it", async () => {
  const backend = musterhausBackend([opening("window-001", 5.8, { top: 3.1 })]);
  const fit = vi.spyOn(backend, "fitOpenings");
  const plan = await openPlan(backend);

  const dialog = await settingsOf(plan, ON_WINDOW_001);

  const note = await within(dialog).findByRole("status");
  expect(note).toHaveTextContent("ragt aus der Wand heraus (oben, Ende)");
  fireEvent.click(within(note).getByRole("button", { name: "In Wand einpassen" }));

  await waitFor(() => expect(within(dialog).queryByRole("status")).toBeNull());
  expect(fit).toHaveBeenCalledExactlyOnceWith(["window-001"]);
  expect(await centres(backend)).toEqual({ "window-001": 5.5 });
});

test("the settings dialog of a window that lies whole in its wall has no note", async () => {
  const backend = musterhausBackend([opening("window-001", 5.8), opening("window-002", 2)]);
  const plan = await openPlan(backend);

  const dialog = await settingsOf(plan, ON_WINDOW_002);

  expect(within(dialog).queryByRole("status")).toBeNull();
});

test("„In Wand einpassen“ stands in the context menu of an opening, greyed out where it fits, and fits the selected window", async () => {
  const backend = musterhausBackend([opening("window-001", 5.8), opening("window-002", 2)]);
  const fit = vi.spyOn(backend, "fitOpenings");
  const plan = await openPlan(backend);

  fireEvent.contextMenu(plan, { button: 2, ...at(plan, ON_WINDOW_002) });
  const fitting = await screen.findByRole("menuitem", { name: "In Wand einpassen" });
  expect(fitting).toHaveAttribute("aria-disabled", "true");
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });

  fireEvent.contextMenu(plan, { button: 2, ...at(plan, ON_WINDOW_001) });
  fireEvent.click(await screen.findByRole("menuitem", { name: "In Wand einpassen" }));

  await waitFor(() => expect(fit).toHaveBeenCalledExactlyOnceWith(["window-001"]));
  expect(await centres(backend)).toEqual({ "window-001": 5.5, "window-002": 2 });
});

test("the Pet Palette of a window offers „In Wand einpassen“ after the actions of openings", async () => {
  const backend = musterhausBackend([opening("window-001", 5.8)]);
  const plan = await openPlan(backend);
  fireEvent.pointerMove(plan, { ...at(plan, ON_WINDOW_001), pointerId: 1 });
  fireEvent.click(plan, at(plan, ON_WINDOW_001));
  fireEvent.click(plan, at(plan, ON_WINDOW_001));

  const palette = await screen.findByRole("toolbar", { name: "Pet Palette" });

  expect(
    within(palette)
      .getAllByRole("button")
      .map((entry) => entry.getAttribute("aria-label")),
  ).toEqual([
    "Entlang der Wand verschieben",
    "Öffnung multiplizieren",
    "In andere Wand verschieben",
    "Links/rechts spiegeln",
    "In Wand einpassen",
    // #345
    "Als Typ speichern",
    // #647
    "Detail fördern",
  ]);
});

test("a door whose clear width is below the minimum is a hint of its own level, which the working environment hides in the panel and the counters", async () => {
  // 0.9 m rough opening, 5 cm frame and 1 cm gap on either side: 0.78 m clear, below 0.80 m.
  const backend = musterhausBackend([
    opening("door-001", 2, { kind: "door", width: 0.9, bottom: 0, top: 2.1 }),
  ]);
  await openPlan(backend);

  expect(levels()).toEqual([["Hinweis", "door-001"]]);
  expect(counters()).toBe("0 Fehler · 1 Warnung");
  expect(within(rowOf("door-001")).queryByRole("button", { name: "In Wand einpassen" })).toBeNull();

  await chooseFromMenu("Einstellungen", "Arbeitsumgebung");
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  const hint = within(dialog).getByRole("checkbox", { name: "Hinweis bei schmaler Tür" });
  expect(hint).toBeChecked();
  fireEvent.click(hint);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(counters()).toBe("0 Fehler · 0 Warnungen"));
  expect(levels()).toEqual([]);
});

test("one switch of the working environment hides every hint, and the errors stay", async () => {
  const backend = musterhausBackend([
    opening("window-001", 7),
    opening("door-001", 2, { kind: "door", width: 0.9, bottom: 0, top: 2.1 }),
  ]);
  await openPlan(backend);
  expect(levels()).toEqual([
    ["Fehler", "window-001"],
    ["Hinweis", "door-001"],
  ]);

  await chooseFromMenu("Einstellungen", "Arbeitsumgebung");
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  const hints = within(dialog).getByRole("checkbox", { name: "Hinweise anzeigen" });
  expect(hints).toBeChecked();
  fireEvent.click(hints);
  // The single switches stay as they are, but they no longer count.
  expect(within(dialog).getByRole("checkbox", { name: "Hinweis bei schmaler Tür" })).toBeDisabled();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(counters()).toBe("1 Fehler · 0 Warnungen"));
  expect(levels()).toEqual([["Fehler", "window-001"]]);
});
