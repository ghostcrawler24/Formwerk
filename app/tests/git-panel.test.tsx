import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, WorkingChanges } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Das Panel Git (#357) links im Tab „Git“, die Ebenen im Tab „Panels“. Sein erster Teil sind
// die Working Changes: die Change Entries seit dem letzten Commit, benannt nach Bauteilen, mit
// den Parametern vorher → nachher und dem Prüfergebnis; ein Klick wählt das Bauteil aus, und
// nach jeder Änderung, Rückgängig und Wiederholen lädt die Liste neu.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x, as last committed (the folder has no Working Changes).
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

/** The list „Working Changes“ of the panel Git, once it is there. */
function workingChangesList(): Promise<HTMLElement> {
  const panel = screen.getByRole("region", { name: "Git" });
  return within(panel).findByRole("list", { name: "Working Changes" });
}

/** The entries of the Working Changes as the texts of their titles. */
async function entryTitles(): Promise<string[]> {
  const list = await workingChangesList();
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.querySelector(".git-change-title")?.textContent ?? "");
}

/** Working Changes as the core gives them: a wall with a new height, a new window, a deletion. */
const WORKING_CHANGES: WorkingChanges = {
  entries: [
    {
      entityId: "wall-001",
      entityKind: "object3d",
      name: "Wand",
      operation: "updated",
      hostId: null,
      deletedSubblocks: [],
      parameters: [
        {
          path: "parameters.height",
          label: "Höhe",
          kind: "length",
          before: { state: "set", value: 2.8 },
          after: { state: "set", value: 3 },
        },
        {
          path: "parameters.assemblyRef",
          label: "Aufbau",
          kind: "cadAttribute",
          before: { state: "missing" },
          after: { state: "set", value: null },
        },
      ],
      validation: "warning",
    },
    {
      entityId: "window-001",
      entityKind: "object3d",
      name: "Fenster",
      operation: "created",
      hostId: "wall-001",
      deletedSubblocks: [],
      parameters: [],
      validation: "error",
    },
    {
      entityId: "wall-003",
      entityKind: "object3d",
      name: "Wand",
      operation: "deleted",
      hostId: null,
      deletedSubblocks: ["window-004"],
      parameters: [],
      validation: "valid",
    },
  ],
};

test("the panel Git stands at the left in its tab „Git“, chosen first, and the Ebenen in the tab „Panels“", async () => {
  await openPlan(musterhausBackend());

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  const tabs = within(left).getAllByRole("tab");
  expect(tabs.map((tab) => tab.textContent)).toEqual(["Git", "Panels"]);
  expect(within(left).getByRole("tab", { name: "Git" })).toHaveAttribute("aria-selected", "true");
  expect(screen.getByRole("region", { name: "Git" })).toBeVisible();
  expect(
    within(screen.getByRole("region", { name: "Git" })).getByRole("button", {
      name: "Working Changes",
    }),
  ).toHaveAttribute("aria-expanded", "true");

  fireEvent.click(within(left).getByRole("tab", { name: "Panels" }));
  expect(screen.getByRole("region", { name: "Ebenen" })).toBeVisible();
});

test("the Working Changes list each component with its parameters before → after and the check, and a click selects it in the view", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "workingChanges").mockResolvedValue({ status: "ok", data: WORKING_CHANGES });
  const plan = await openPlan(backend);

  await waitFor(async () =>
    expect(await entryTitles()).toEqual([
      "Wand wall-001 geändert",
      "Fenster window-001 in wall-001 erstellt",
      "Wand wall-003 mit window-004 gelöscht",
    ]),
  );
  const list = await workingChangesList();
  const [wall, window, deleted] = within(list)
    .getAllByRole("listitem")
    .filter((item) => item.parentElement === list);
  expect(
    within(within(wall).getByRole("list", { name: "Parameter von wall-001" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual(["Höhe: 2.80 → 3.00", "Aufbau: fehlt → null"]);
  expect(within(wall).getByText("Warnung")).toBeInTheDocument();
  expect(within(window).getByText("Fehler")).toBeInTheDocument();
  expect(within(deleted).getByText("Gültig")).toBeInTheDocument();
  // A deleted component is nowhere to be selected.
  expect(within(deleted).queryByRole("button")).toBeNull();

  fireEvent.click(within(wall).getByRole("button", { name: "Wand wall-001 geändert" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
});

test("the Working Changes load anew after a change, Rückgängig and Wiederholen", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const panel = screen.getByRole("region", { name: "Git" });
  await within(panel).findByText("Keine Working Changes seit dem letzten Commit.");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });

  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002 gelöscht"]));

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await within(panel).findByText("Keine Working Changes seit dem letzten Commit.");

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });
  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002 gelöscht"]));
});

test("a CAD Attribute stands in the Working Changes by its name with its field, and a click selects nothing", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "workingChanges").mockResolvedValue({
    status: "ok",
    data: {
      entries: [
        {
          entityId: "layer-001",
          entityKind: "cadAttribute",
          name: "Layer Wand",
          operation: "updated",
          hostId: null,
          deletedSubblocks: [],
          parameters: [
            {
              path: "locked",
              label: "Gesperrt",
              kind: "switch",
              before: { state: "set", value: false },
              after: { state: "set", value: true },
            },
          ],
          validation: "valid",
        },
        {
          entityId: "pen-set-001/pen-3",
          entityKind: "cadAttribute",
          name: "Stift 3 von Stiftset Standard",
          operation: "updated",
          hostId: null,
          deletedSubblocks: [],
          parameters: [
            {
              path: "color",
              before: { state: "set", value: "#222222" },
              after: { state: "set", value: "#ff0000" },
            },
          ],
          validation: "valid",
        },
      ],
    },
  });
  const plan = await openPlan(backend);

  await waitFor(async () =>
    expect(await entryTitles()).toEqual([
      "Layer Wand geändert",
      "Stift 3 von Stiftset Standard geändert",
    ]),
  );
  const list = await workingChangesList();
  expect(
    within(within(list).getByRole("list", { name: "Parameter von layer-001" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual(["Gesperrt: aus → an"]);

  // Nothing to click, and nothing selected in the view.
  expect(within(list).queryByRole("button")).toBeNull();
  fireEvent.click(within(list).getByText("Layer Wand geändert"));
  expect(viewportContent(plan)?.highlightedIds ?? []).toEqual([]);
});
