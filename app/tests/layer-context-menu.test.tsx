import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockAttributeEntry,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

/*
 * Layer-Einträge im Rechtsklick-Menü (#175) at Seam C: the context menu of a wall ends with
 * „Layer ausblenden“, „Layer sperren“ and „Alle anderen Layer ausblenden“, each one change
 * „Attribute ändern“ of the Layer of the wall right-clicked, under the Undo Step of its name;
 * on a wall of a locked Layer the menu has only these, with „Layer entsperren“.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x, both on the
 * Layer „Wand“ (layer-001) at first. The plan of the Erdgeschoss shows wall-001 at
 * y ≈ 522 px, wall-002 at y ≈ 78 px, about 148 px per metre around (2, 1.5).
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

/** „Wand“, „Stützen“, the hidden „Möbel“ and „Decken“. */
const LAYERS: MockAttributeEntry[] = [
  { id: "layer-001", values: { name: "Wand", visible: true } },
  { id: "layer-002", values: { name: "Stützen", visible: true } },
  { id: "layer-003", values: { name: "Möbel", visible: false } },
  { id: "layer-004", values: { name: "Decken", visible: true } },
];

function musterhausBackend(layers: MockAttributeEntry[] = LAYERS): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    attributes: { layer: layers },
  });
}

/** On the bodies, about 6 px beside the axes, so off the reference lines. */
const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  // The Ebenen stand in the tab „Panels“ of the left side, behind „Git“ (#357).
  await showLeftPanels();
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** A right click at `position` in the plan; the menu it opens. */
async function rightClick(
  plan: HTMLElement,
  position: { clientX: number; clientY: number },
): Promise<HTMLElement> {
  fireEvent.contextMenu(plan, { button: 2, ...position });
  return screen.findByRole("menu");
}

function labels(menu: HTMLElement): (string | null)[] {
  return within(menu)
    .getAllByRole("menuitem")
    .map((item) => item.textContent);
}

function undoButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

test("the menu of a wall ends with the layer entries; „Layer ausblenden“ hides its layer as the Undo Step of that name, and the wall leaves selection and plan", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const plan = await openPlan(backend);

  const menu = await rightClick(plan, at(plan, ON_WALL_001));

  expect(labels(menu)).toEqual([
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
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Layer ausblenden" }));

  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    [{ action: "change", id: "layer-001", settings: [{ key: "visible", value: false }] }],
    "Layer ausblenden",
  );
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Layer ausblenden (Strg+Z)"),
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

test("a right click on a wall of a locked layer keeps the selection and shows only the layer entries; „Layer entsperren“ unlocks it as the Undo Step of that name", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const plan = await openPlan(backend);
  // wall-002 on „Stützen“, locked in the panel „Ebenen“.
  await backend.changeObjectParameters(["wall-002"], [{ key: "layerRef", value: "layer-002" }]);
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  const tree = within(left).getByRole("tree", { name: "Layer" });
  fireEvent.click(await within(tree).findByRole("button", { name: "Gesperrt: Stützen" }));
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Layer ändern (Strg+Z)"),
  );
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  change.mockClear();

  const menu = await rightClick(plan, at(plan, ON_WALL_002));

  expect(labels(menu)).toEqual([
    "Layer ausblenden",
    "Layer entsperren",
    "Alle anderen Layer ausblenden",
  ]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.click(within(menu).getByRole("menuitem", { name: "Layer entsperren" }));

  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Layer entsperren (Strg+Z)"),
  );
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    [{ action: "change", id: "layer-002", settings: [{ key: "locked", value: false }] }],
    "Layer entsperren",
  );
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
});

test("„Layer sperren“ locks the layer of the wall as the Undo Step of that name: the wall stays in the plan but leaves the selection", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const plan = await openPlan(backend);

  const menu = await rightClick(plan, at(plan, ON_WALL_002));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Layer sperren" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([]));
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    [{ action: "change", id: "layer-001", settings: [{ key: "locked", value: true }] }],
    "Layer sperren",
  );
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Layer sperren (Strg+Z)"),
  );
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("„Alle anderen Layer ausblenden“ hides every other layer shown in one change of that name, so only the layer of the wall stays", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const plan = await openPlan(backend);
  // wall-002 on „Stützen“.
  await backend.changeObjectParameters(["wall-002"], [{ key: "layerRef", value: "layer-002" }]);

  const menu = await rightClick(plan, at(plan, ON_WALL_001));
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Alle anderen Layer ausblenden" }));

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(change).toHaveBeenCalledOnce();
  expect(change).toHaveBeenCalledWith(
    [
      { action: "change", id: "layer-002", settings: [{ key: "visible", value: false }] },
      { action: "change", id: "layer-004", settings: [{ key: "visible", value: false }] },
    ],
    "Alle anderen Layer ausblenden",
  );
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute(
      "title",
      "Rückgängig: Alle anderen Layer ausblenden (Strg+Z)",
    ),
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
});
