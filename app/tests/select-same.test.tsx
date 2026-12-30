import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

/*
 * Alle gleichen auswählen (#142): das Rechtsklick-Menü an einem Bauteil wählt mit
 * *gleicher Typ*, *gleicher Aufbau* oder *gleicher Layer* alle gleichen Bauteile des
 * aktuellen Geschosses aus, über „nach Kriterien auswählen“ (`selectByCriteria`), ohne
 * Undo-Schritt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x and
 * 0.24 m thick, and wall-003 between them on y = 1.5, 3 m long and 0.3 m thick, all in the
 * Erdgeschoss; and wall-004, 0.24 m thick, in the Obergeschoss. The plan of the Erdgeschoss
 * shows wall-001 at y ≈ 528 px, beside its axis.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      {
        entityId: "wall-003",
        start: { x: 0.5, y: 1.5 },
        end: { x: 3.5, y: 1.5 },
        measures: { thickness: 0.3 },
      },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-004", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

const ON_WALL_001 = { x: 2, y: -0.039 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Right-clicks `position` in `plan` and chooses the entry `label` of the menu. */
async function choose(plan: HTMLElement, position: Metres, label: string) {
  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, position, PLAN_CENTRE) });
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: label }));
}

test("the context menu of a component offers „Alle gleichen auswählen“ with the same type, Assembly and Layer", async () => {
  const plan = await openPlan(musterhausBackend());

  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, ON_WALL_001, PLAN_CENTRE) });

  const menu = await screen.findByRole("menu");
  expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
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
});

test("„gleicher Typ“ selects every wall of the current Storey, as a normal selection and without an Undo Step", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);

  await choose(plan, ON_WALL_001, "Alle gleichen auswählen: gleicher Typ");

  expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
    [{ field: "type", operator: "is", value: "wall" }],
    "storey-ground",
    null,
  );
  // wall-004 lies in the Obergeschoss.
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  expect(screen.getByRole("contentinfo")).toHaveTextContent("3 Bauteile ausgewählt");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.undoSteps).toEqual([]);
  // A normal selection: Escape clears it.
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("„gleicher Aufbau“ of a wall with direct thickness selects the walls of the same thickness without an Assembly", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);

  await choose(plan, ON_WALL_001, "Alle gleichen auswählen: gleicher Aufbau");

  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
      [
        { field: "type", operator: "is", value: "wall" },
        { field: "assembly", operator: "is", value: null },
        { field: "thickness", operator: "is", value: 0.24 },
      ],
      "storey-ground",
      null,
    ),
  );
  // wall-003 is 0.3 m thick.
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]),
  );
});

test("„gleicher Aufbau“ of a wall with an Assembly selects the components with that Assembly", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(
    ["wall-001", "wall-003"],
    [
      { key: "structure", value: "assembly" },
      { key: "assemblyRef", value: "assembly-001" },
    ],
  );

  await choose(plan, ON_WALL_001, "Alle gleichen auswählen: gleicher Aufbau");

  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
      [{ field: "assembly", operator: "is", value: "assembly-001" }],
      "storey-ground",
      null,
    ),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-003"]),
  );
});

test("„gleicher Layer“ selects the components of the current Storey on the wall's Layer", async () => {
  const backend = musterhausBackend();
  const selectByCriteria = vi.spyOn(backend, "selectByCriteria");
  const plan = await openPlan(backend);

  await choose(plan, ON_WALL_001, "Alle gleichen auswählen: gleicher Layer");

  await waitFor(() =>
    expect(selectByCriteria).toHaveBeenCalledExactlyOnceWith(
      [{ field: "layer", operator: "is", value: "layer-001" }],
      "storey-ground",
      null,
    ),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
});

test("an error of the backend shows as a short message and keeps the selection", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "selectByCriteria").mockResolvedValue({
    status: "error",
    error: { message: "Kein Projekt geöffnet." },
  });
  const plan = await openPlan(backend);

  await choose(plan, ON_WALL_001, "Alle gleichen auswählen: gleicher Typ");

  expect(await screen.findByText("Kein Projekt geöffnet.")).toBeInTheDocument();
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});
