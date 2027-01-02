import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  ComponentEntry,
  ProjectState,
} from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import type { Registration } from "../src/layout/contract";
import { viewportContent } from "../src/viewport";
import {
  AI_CHAT_PANEL,
  COMPONENT_LIST_PANEL,
  placedNextToChat,
} from "../src/workspace/ComponentListPanel";
import { findToolButton, showAiTab, showOtherPanels } from "./shellButtons";

/*
 * Panel *Bauteile* (#224): die Bauteil-Liste im rechten Panel. Ohne Auswahl nach Geschoss
 * geordnet, Subblöcke eingerückt unter ihrem Host; mit Auswahl stehen die gewählten Bauteile
 * mit ihren Subblöcken ganz oben. Ein Klick auf eine Zeile wählt das Bauteil in der aktiven
 * View. Die Daten kommen aus `componentList` des Backends. Das Schloss jeder Zeile schaltet
 * AI Access (#225).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 to wall-003 in the Erdgeschoss and wall-004 in the Obergeschoss. */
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
      { entityId: "wall-003", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-004", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** What the core lists for Musterhaus: wall-002 and wall-004 have no name. */
const COMPONENTS: ComponentEntry[] = [
  {
    id: "wall-001",
    objectType: "wall",
    name: "Südwand",
    storeyId: "storey-ground",
  },
  {
    id: "window-001",
    objectType: "window",
    name: "Fenster Süd",
    hostId: "wall-001",
  },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
  {
    id: "wall-003",
    objectType: "wall",
    name: "Ostwand",
    storeyId: "storey-ground",
  },
  { id: "door-001", objectType: "door", name: "Tür Ost", hostId: "wall-003" },
  { id: "wall-004", objectType: "wall", storeyId: "storey-upper" },
];

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: musterhaus(), components: COMPONENTS } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await findToolButton("Wand");
  return plan;
}

/** The panel „Bauteile“, once the list is loaded. */
async function panel(): Promise<HTMLElement> {
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  await within(region).findByRole("button", { name: "Südwand" });
  return region;
}

/**
 * The names of the buttons of the rows in `list`, each with those of its Subblocks after it,
 * without their Schloss.
 */
function rowNames(list: HTMLElement): string[] {
  return within(list)
    .getAllByRole("button", {
      name: (name) => !name.startsWith("Für KI gesperrt"),
    })
    .map((button) => button.textContent ?? "");
}

/** The group `title` of the list: its heading and the rows under it. */
function group(region: HTMLElement, title: string): HTMLElement {
  const heading = within(region).getByRole("heading", { name: title });
  const section = heading.closest("section");
  if (section === null) {
    throw new Error(`The heading ${title} is in no group.`);
  }
  return section;
}

test("without a selection the components stand by Storey, with the Subblocks indented under their host", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const region = await panel();

  expect(
    within(region)
      .getAllByRole("heading", { level: 3 })
      .map((h) => h.textContent),
  ).toEqual(["Erdgeschoss", "Obergeschoss"]);
  // The name, else the ID.
  expect(rowNames(group(region, "Erdgeschoss"))).toEqual([
    "Südwand",
    "Fenster Süd",
    "wall-002",
    "Ostwand",
    "Tür Ost",
  ]);
  expect(rowNames(group(region, "Obergeschoss"))).toEqual(["wall-004"]);
  // A Subblock is in the list of its host.
  const south = within(group(region, "Erdgeschoss")).getByRole("button", {
    name: "Südwand",
  });
  const southItem = south.closest("li");
  expect(southItem).not.toBeNull();
  expect(
    within(southItem as HTMLElement).getByRole("button", {
      name: "Fenster Süd",
    }),
  ).toBeInTheDocument();
  expect(
    within(region).queryAllByRole("button", { pressed: true }),
  ).toHaveLength(0);
});

test("the Schloss of a row locks the component for the AI as an Undo Step, and frees it again (#225)", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const region = await panel();
  const undo = () =>
    within(screen.getByRole("banner")).getByRole("button", {
      name: "Rückgängig",
    });

  const lock = within(region).getByRole("button", {
    name: "Für KI gesperrt: Fenster Süd (window-001)",
  });
  expect(lock).toHaveAttribute("aria-pressed", "false");
  // Without a name, the row names the ID.
  expect(
    within(region).getByRole("button", { name: "Für KI gesperrt: wall-002" }),
  ).toBeInTheDocument();

  fireEvent.click(lock);

  await waitFor(() =>
    expect(
      within(region).getByRole("button", {
        name: "Für KI gesperrt: Fenster Süd (window-001)",
      }),
    ).toHaveAttribute("aria-pressed", "true"),
  );
  expect(undo()).toHaveAttribute(
    "title",
    expect.stringContaining("Für KI sperren"),
  );
  const listed = await backend.componentList();
  expect(
    listed.status === "ok" &&
      listed.data.find(({ id }) => id === "window-001")?.aiAccess,
  ).toBe("locked");

  fireEvent.click(
    within(region).getByRole("button", {
      name: "Für KI gesperrt: Fenster Süd (window-001)",
    }),
  );

  await waitFor(() =>
    expect(
      within(region).getByRole("button", {
        name: "Für KI gesperrt: Fenster Süd (window-001)",
      }),
    ).toHaveAttribute("aria-pressed", "false"),
  );
  expect(undo()).toHaveAttribute(
    "title",
    expect.stringContaining("Für KI freigeben"),
  );

  // Rückgängig locks it again.
  fireEvent.click(undo());
  await waitFor(() =>
    expect(
      within(region).getByRole("button", {
        name: "Für KI gesperrt: Fenster Süd (window-001)",
      }),
    ).toHaveAttribute("aria-pressed", "true"),
  );
});

test("a component the core lists as locked has its Schloss pressed, and the scene carries it (#225)", async () => {
  const backend = new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        components: COMPONENTS.map((entry) =>
          entry.id === "wall-001" ? { ...entry, aiAccess: "locked" } : entry,
        ),
      },
    },
  });
  await openPlan(backend);
  const region = await panel();

  expect(
    within(region).getByRole("button", {
      name: "Für KI gesperrt: Südwand (wall-001)",
    }),
  ).toHaveAttribute("aria-pressed", "true");
  const state = await backend.projectState();
  const walls = state.status === "ok" ? state.data.scenes[0].walls : [];
  expect(walls.map((wall) => [wall.entityId, wall.aiAccess ?? "free"])).toEqual(
    [
      ["wall-001", "locked"],
      ["wall-002", "free"],
      ["wall-003", "free"],
    ],
  );
});

test("a click on a row selects the component in the view shown, and the selected ones move to the top with their Subblocks", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const region = await panel();

  fireEvent.click(within(region).getByRole("button", { name: "Ostwand" }));

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]),
  );
  expect(
    within(region)
      .getAllByRole("heading", { level: 3 })
      .map((h) => h.textContent),
  ).toEqual(["Auswahl", "Erdgeschoss", "Obergeschoss"]);
  expect(rowNames(group(region, "Auswahl"))).toEqual(["Ostwand", "Tür Ost"]);
  expect(rowNames(group(region, "Erdgeschoss"))).toEqual([
    "Südwand",
    "Fenster Süd",
    "wall-002",
  ]);
  expect(
    within(region).getByRole("button", { name: "Ostwand", pressed: true }),
  ).toBeInTheDocument();

  // Another click selects the other one instead.
  fireEvent.click(within(region).getByRole("button", { name: "wall-004" }));
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual([]),
  );
});

test("a selection in the view moves its components to the top, and without it the list is by Storey again", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const region = await panel();

  // The panel „Suchen & Auswählen“ (tab „Panels“) selects every wall of the floor plan.
  await showOtherPanels();
  fireEvent.click(
    within(
      screen.getByRole("region", { name: "Suchen & Auswählen" }),
    ).getByRole("button", {
      name: "Auswählen",
    }),
  );
  await showAiTab();

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual([
      "wall-001",
      "wall-002",
      "wall-003",
    ]),
  );
  await waitFor(() =>
    expect(rowNames(group(region, "Auswahl"))).toEqual([
      "Südwand",
      "Fenster Süd",
      "wall-002",
      "Ostwand",
      "Tür Ost",
    ]),
  );
  expect(rowNames(group(region, "Obergeschoss"))).toEqual(["wall-004"]);
  expect(
    within(region).queryByRole("heading", { name: "Erdgeschoss" }),
  ).toBeNull();
});

test("the panel is switched on and off in the topbar, without a key, and keeps its place above or below the chat as a setting of the session", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const region = await panel();
  const banner = screen.getByRole("banner");

  const switchButton = within(banner).getByRole("button", { name: "Bauteile" });
  expect(switchButton).toHaveAttribute("aria-pressed", "true");
  expect(switchButton).not.toHaveAttribute("aria-keyshortcuts");
  fireEvent.click(switchButton);
  expect(switchButton).toHaveAttribute("aria-pressed", "false");
  expect(region).not.toBeVisible();
  fireEvent.click(switchButton);
  expect(region).toBeVisible();

  const below = within(region).getByRole("button", { name: "Unter dem Chat" });
  expect(below).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(below);
  expect(below).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(below);
  expect(below).toHaveAttribute("aria-pressed", "false");
});

test("the list stands directly above or below the panel of the KI-Chat, and keeps its place without one", () => {
  const panel = (id: string): Registration => ({
    id,
    title: id,
    place: "right",
    component: <span />,
  });
  const ids = (registrations: readonly Registration[]) =>
    registrations.map(({ id }) => id);
  const withChat = [
    panel("validation"),
    panel(AI_CHAT_PANEL),
    panel("find-select"),
    panel(COMPONENT_LIST_PANEL),
  ];

  expect(ids(placedNextToChat(withChat, false))).toEqual([
    "validation",
    COMPONENT_LIST_PANEL,
    AI_CHAT_PANEL,
    "find-select",
  ]);
  expect(ids(placedNextToChat(withChat, true))).toEqual([
    "validation",
    AI_CHAT_PANEL,
    COMPONENT_LIST_PANEL,
    "find-select",
  ]);
  const withoutChat = [panel("validation"), panel(COMPONENT_LIST_PANEL)];
  expect(ids(placedNextToChat(withoutChat, true))).toEqual(ids(withoutChat));
});

test("components of the same name have a Schloss each, told apart by their IDs", async () => {
  const backend = new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        components: [
          {
            id: "wall-001",
            objectType: "wall",
            name: "Wand",
            storeyId: "storey-ground",
          },
          {
            id: "wall-002",
            objectType: "wall",
            name: "Wand",
            storeyId: "storey-ground",
          },
          { id: "wall-003", objectType: "wall", storeyId: "storey-ground" },
        ],
      },
    },
  });
  await openPlan(backend);
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });

  expect(
    await within(region).findByRole("button", {
      name: "Für KI gesperrt: Wand (wall-001)",
    }),
  ).toHaveAttribute("title", "Für KI gesperrt: Wand (wall-001)");
  within(region).getByRole("button", {
    name: "Für KI gesperrt: Wand (wall-002)",
  });
  // Without a name, the ID alone says it.
  within(region).getByRole("button", { name: "Für KI gesperrt: wall-003" });
});

test("a slab shows its net area and its volume under its row, a wall nothing (#318)", async () => {
  const slab = {
    id: "slab-001",
    objectType: "slab",
    name: "Decke EG",
    storeyId: "storey-ground",
    quantities: { areaGross: 12.5, areaNet: 11.25, volumeNet: 2.8125 },
  };
  const backend = new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: {
      [FOLDER]: { project: musterhaus(), components: [...COMPONENTS, slab] },
    },
  });
  await openPlan(backend);
  const region = await panel();

  expect(
    await within(region).findByText("Fläche netto 11,25 m² · Volumen 2,81 m³"),
  ).toBeTruthy();
  expect(within(region).getAllByText(/Fläche netto/)).toHaveLength(1);
});

test("the line of quantities of a slab opens all its quantities, layer by layer (US 68/69)", async () => {
  const slab = {
    id: "slab-001",
    objectType: "slab",
    name: "Decke EG",
    storeyId: "storey-ground",
    quantities: {
      areaGross: 12.5,
      areaNet: 11.25,
      perimeter: 14,
      edgeArea: 3.5,
      volumeNet: 2.8125,
      layer1Area: 11.25,
      layer1Volume: 2.25,
      layer2Area: 11.25,
      layer2Volume: 0.5625,
    },
  };
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project: musterhaus(), components: [...COMPONENTS, slab] },
    },
  });
  await openPlan(backend);
  const region = await panel();
  const line = await within(region).findByRole("button", {
    name: "Fläche netto 11,25 m² · Volumen 2,81 m³",
  });
  expect(line).toHaveAttribute("aria-expanded", "false");
  expect(within(region).queryByRole("term")).toBeNull();

  fireEvent.click(line);

  expect(line).toHaveAttribute("aria-expanded", "true");
  expect(
    within(region)
      .getAllByRole("term")
      .map((term) => [term.textContent, term.nextElementSibling?.textContent]),
  ).toEqual([
    ["Fläche brutto", "12,50 m²"],
    ["Fläche netto", "11,25 m²"],
    ["Umfang", "14,00 m"],
    ["Kantenfläche", "3,50 m²"],
    ["Volumen netto", "2,81 m³"],
    ["Schicht 1", "Fläche 11,25 m² · Volumen 2,25 m³"],
    ["Schicht 2", "Fläche 11,25 m² · Volumen 0,56 m³"],
  ]);
});

test("a stair shows its risers and its volume under its row and opens all its quantities (#613)", async () => {
  const stair = {
    id: "stair-001",
    objectType: "stair",
    name: "Treppe",
    storeyId: "storey-ground",
    quantities: {
      count: 1,
      riserCount: 16,
      runLength: 4.2,
      treadArea: 4.8,
      landingArea: 1.44,
      height: 2.8,
      volume: 1.444931,
    },
  };
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project: musterhaus(), components: [...COMPONENTS, stair] },
    },
  });
  await openPlan(backend);
  const region = await panel();
  const line = await within(region).findByRole("button", {
    name: "Steigungen 16 · Volumen 1,44 m³",
  });
  expect(line).toHaveAttribute("title", "stair-001: Steigungen, Volumen");

  fireEvent.click(line);

  expect(
    within(region)
      .getAllByRole("term")
      .map((term) => [term.textContent, term.nextElementSibling?.textContent]),
  ).toEqual([
    ["Steigungen", "16"],
    ["Lauflänge", "4,20 m"],
    ["Trittfläche", "4,80 m²"],
    ["Podestfläche", "1,44 m²"],
    ["Höhe", "2,80 m"],
    ["Volumen", "1,44 m³"],
  ]);
});

test("the line of quantities of a window opens its rough size, frame size, glass, frame share and reveal (#349)", async () => {
  const window = {
    id: "window-001",
    objectType: "window",
    storeyId: "storey-ground",
    hostId: "wall-001",
    quantities: {
      roughWidth: 1.2,
      roughHeight: 1.4,
      roughArea: 1.68,
      frameWidth: 1.18,
      frameHeight: 1.38,
      glassArea: 1.0522,
      frameShare: 0.373691,
      revealAreaInterior: 0.832,
      revealAreaExterior: 0.416,
    },
  };
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project: musterhaus(), components: [...COMPONENTS, window] },
    },
  });
  await openPlan(backend);
  const region = await panel();
  const line = await within(region).findByRole("button", {
    name: "Rohbaufläche 1,68 m² · Glasfläche 1,05 m²",
  });
  expect(line).toHaveAttribute("aria-expanded", "false");

  fireEvent.click(line);

  expect(
    within(region)
      .getAllByRole("term")
      .map((term) => [term.textContent, term.nextElementSibling?.textContent]),
  ).toEqual([
    ["Rohbaumaß", "1,20 × 1,40 m"],
    ["Rohbaufläche", "1,68 m²"],
    ["Rahmenmaß", "1,18 × 1,38 m"],
    ["Glasfläche", "1,05 m²"],
    ["Rahmenanteil", "37,4 %"],
    ["Laibung innen", "0,83 m²"],
    ["Laibung außen", "0,42 m²"],
  ]);
});

test("the quantities of a door add its clear size (#349)", async () => {
  const door = {
    id: "door-001",
    objectType: "door",
    storeyId: "storey-ground",
    hostId: "wall-001",
    quantities: {
      roughWidth: 0.9,
      roughHeight: 2.1,
      roughArea: 1.89,
      frameWidth: 0.88,
      frameHeight: 2.08,
      glassArea: 0,
      frameShare: 1,
      clearWidth: 0.78,
      clearHeight: 2.04,
      revealAreaInterior: 0.612,
      revealAreaExterior: 0.612,
    },
  };
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project: musterhaus(), components: [...COMPONENTS, door] },
    },
  });
  await openPlan(backend);
  const region = await panel();

  fireEvent.click(
    await within(region).findByRole("button", {
      name: "Rohbaufläche 1,89 m² · Glasfläche 0,00 m²",
    }),
  );

  expect(within(region).getByText("Lichtes Maß").nextElementSibling?.textContent).toBe(
    "0,78 × 2,04 m",
  );
});

/** Lets every request that is under way be answered, and what follows it be asked for. */
async function settled(): Promise<void> {
  await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
}

test("the list is loaded once per project state for all who need it, and anew after a change (#497)", async () => {
  const backend = musterhausBackend();
  const asked = vi.spyOn(backend, "componentList");
  const plan = await openPlan(backend);
  const region = await panel();
  await settled();

  // The panels „Bauteile“, „KI-Chat“, „Kommentare“ and „Notizen“ share one answer.
  expect(asked).toHaveBeenCalledTimes(1);

  const pressed = (value: string) =>
    waitFor(() =>
      expect(
        within(region).getByRole("button", {
          name: "Für KI gesperrt: Ostwand (wall-003)",
        }),
      ).toHaveAttribute("aria-pressed", value),
    );
  const lock = "Für KI gesperrt: Ostwand (wall-003)";
  fireEvent.click(within(region).getByRole("button", { name: lock }));
  // The list of the state after the change, not the one kept for the state before it.
  await pressed("true");
  await settled();
  expect(asked).toHaveBeenCalledTimes(2);

  fireEvent.click(within(region).getByRole("button", { name: lock }));
  await pressed("false");
  await settled();
  expect(asked).toHaveBeenCalledTimes(3);

  // The settings dialog reads the kind of the selected component from the same list.
  fireEvent.click(within(region).getByRole("button", { name: "Ostwand" }));
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]),
  );
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  await within(
    await screen.findByRole("dialog", { name: "Einstellungen" }),
  ).findAllByRole("textbox");
  await settled();
  expect(asked).toHaveBeenCalledTimes(3);
});

test("a list the core could not give is asked for again, not kept for the project state (#497)", async () => {
  const backend = musterhausBackend();
  const asked = vi.spyOn(backend, "componentList").mockResolvedValueOnce({
    status: "error",
    error: { message: "Die Liste fehlt." },
  });
  const plan = await openPlan(backend);
  await settled();
  expect(asked).toHaveBeenCalledTimes(1);

  // „Alles auswählen“, then the settings: the dialog needs the kind of the first component.
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toContain("wall-001"),
  );
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  await within(
    await screen.findByRole("dialog", { name: "Einstellungen" }),
  ).findAllByRole("textbox");
  expect(asked).toHaveBeenCalledTimes(2);
});

/** `count` walls of the Erdgeschoss, named wall-0001 and so on, as the core would list them. */
function manyWalls(count: number): ComponentEntry[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `wall-${String(index + 1).padStart(4, "0")}`,
    objectType: "wall",
    storeyId: "storey-ground",
  }));
}

/** The panel „Bauteile“ of a project with `components`, once the first of them stands there. */
async function openList(components: ComponentEntry[]): Promise<{
  plan: HTMLElement;
  region: HTMLElement;
  scroller: HTMLElement;
}> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), components } },
  });
  const plan = await openPlan(backend);
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  await within(region).findByRole("button", { name: components[0].id });
  const scroller = region.querySelector<HTMLElement>(".component-list");
  if (scroller === null) {
    throw new Error("The panel has no list.");
  }
  return { plan, region, scroller };
}

/** Scrolls `scroller` to `top` px; jsdom lays nothing out, so it keeps the offset only here. */
function scrollTo(scroller: HTMLElement, top: number): void {
  Object.defineProperty(scroller, "scrollTop", { configurable: true, writable: true, value: top });
  fireEvent.scroll(scroller);
}

/** The IDs of the rows of the list that are in the DOM. */
function shownWalls(region: HTMLElement): string[] {
  return within(region)
    .queryAllByRole("button", { name: /^wall-/ })
    .map((button) => button.textContent ?? "");
}

test("of 5000 components only the visible rows are in the DOM, each with its position, and after scrolling the ones there (#626)", async () => {
  const { region, scroller } = await openList(manyWalls(5000));

  const first = shownWalls(region);
  expect(first.length).toBeLessThan(60);
  expect(first[0]).toBe("wall-0001");
  const item = within(region).getByRole("button", { name: "wall-0001" }).closest("li");
  expect(item).toHaveAttribute("aria-posinset", "1");
  expect(item).toHaveAttribute("aria-setsize", "5000");

  // Far down: the heading of the group stays with its rows.
  scrollTo(scroller, 60_000);

  await waitFor(() => expect(shownWalls(region)).not.toContain("wall-0001"));
  const later = shownWalls(region);
  expect(later.length).toBeGreaterThan(5);
  expect(later.length).toBeLessThan(60);
  expect(Number(later[0].slice(5))).toBeGreaterThan(1000);
  expect(
    within(region).getByRole("button", { name: later[0] }).closest("li"),
  ).toHaveAttribute("aria-posinset", String(Number(later[0].slice(5))));
  expect(within(region).getByRole("heading", { name: "Erdgeschoss" })).toBeInTheDocument();
});

test("the row with the focus stays in the DOM when it is scrolled away, with its neighbours (#626)", async () => {
  const { region, scroller } = await openList(manyWalls(5000));
  const focused = within(region).getByRole("button", { name: "wall-0003" });
  act(() => focused.focus());

  scrollTo(scroller, 60_000);

  await waitFor(() => expect(shownWalls(region)).not.toContain("wall-0001"));
  expect(focused).toBeInTheDocument();
  expect(focused).toHaveFocus();
  // Tab and Shift+Tab find the rows beside it.
  expect(shownWalls(region).slice(0, 3)).toEqual(["wall-0002", "wall-0003", "wall-0004"]);
});

test("a Subblock keeps its host and its place in the list of the host, and its quantities stay open over scrolling (#626)", async () => {
  const components: ComponentEntry[] = [
    {
      id: "slab-001",
      objectType: "slab",
      name: "Decke EG",
      storeyId: "storey-ground",
      quantities: { areaNet: 11.25, volumeNet: 2.8125 },
    },
    ...manyWalls(500),
    { id: "window-001", objectType: "window", hostId: "wall-0500" },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), components } },
  });
  await openPlan(backend);
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  const scroller = region.querySelector<HTMLElement>(".component-list") as HTMLElement;
  const line = () =>
    within(region).getByRole("button", { name: "Fläche netto 11,25 m² · Volumen 2,81 m³" });
  fireEvent.click(await within(region).findByRole("button", { name: /Fläche netto/ }));

  scrollTo(scroller, 1_000_000);

  const window = await within(region).findByRole("button", { name: "window-001" });
  const host = within(region).getByRole("button", { name: "wall-0500" }).closest("li");
  expect(host).toContainElement(window);
  expect(window.closest("li")).toHaveAttribute("aria-setsize", "1");

  scrollTo(scroller, 0);

  await waitFor(() => expect(line()).toHaveAttribute("aria-expanded", "true"));
});

test("a selection made in the model scrolls the group „Auswahl“ into view, one by a click in the list does not (#626)", async () => {
  const components = [
    ...["wall-001", "wall-002", "wall-003"].map((id) => ({
      id,
      objectType: "wall",
      storeyId: "storey-ground",
    })),
    ...manyWalls(500),
  ];
  const { plan, region, scroller } = await openList(components);
  const scrolled = vi.fn();
  scroller.scrollTo = scrolled;
  scrollTo(scroller, 6_000);
  await waitFor(() => expect(shownWalls(region)).not.toContain("wall-001"));

  fireEvent.click(within(region).getByRole("button", { name: shownWalls(region)[3] }));
  await waitFor(() => expect(within(region).queryByRole("heading", { name: "Erdgeschoss" })).toBeInTheDocument());
  expect(scrolled).not.toHaveBeenCalled();

  await showOtherPanels();
  fireEvent.click(
    within(screen.getByRole("region", { name: "Suchen & Auswählen" })).getByRole("button", {
      name: "Auswählen",
    }),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );

  await waitFor(() =>
    expect(scrolled).toHaveBeenCalledWith(expect.objectContaining({ top: 0 })),
  );
});

/** wall-001 with `windows` windows, in the last of them freeform-001, in that freeform-002. */
function nestedComponents(windows: number): ComponentEntry[] {
  const storeyId = "storey-ground";
  const last = `window-${String(windows).padStart(3, "0")}`;
  return [
    { id: "wall-001", objectType: "wall", storeyId },
    ...Array.from({ length: windows }, (_, index) => ({
      id: `window-${String(index + 1).padStart(3, "0")}`,
      objectType: "window",
      hostId: "wall-001",
      storeyId,
    })),
    { id: "freeform-001", objectType: "freeform", hostId: last, storeyId },
    { id: "freeform-002", objectType: "freeform", hostId: "freeform-001", storeyId },
  ];
}

test("each level of a chain is indented in the list of its host and says its level and position (#641)", async () => {
  const { region } = await openList(nestedComponents(2));

  const lines = ["wall-001", "window-002", "freeform-001", "freeform-002"].map(
    (name) => within(region).getByRole("button", { name }).closest("li") as HTMLElement,
  );

  expect(
    lines.map((line) =>
      ["aria-level", "aria-posinset", "aria-setsize"].map((name) => line.getAttribute(name)),
    ),
  ).toEqual([
    ["1", "1", "1"],
    ["2", "2", "2"],
    ["3", "1", "1"],
    ["4", "1", "1"],
  ]);
  lines.slice(1).forEach((line, index) => {
    expect(line.parentElement).toHaveClass("component-list-subblocks");
    expect(line.parentElement?.closest("li")).toBe(lines[index]);
  });
});

test("a component deep in a long Block, selected in the model, rolls into view itself (#641)", async () => {
  const { region, scroller } = await openList(nestedComponents(300));
  // jsdom lays nothing out: as high as the 303 rows and the heading.
  Object.defineProperty(scroller, "scrollHeight", { configurable: true, value: 7_900 });
  const scrolled = vi.fn();
  scroller.scrollTo = scrolled;

  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.change(within(search).getByRole("combobox", { name: "Wert" }), {
    target: { value: "freeform" },
  });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  // freeform-001 is the 302nd row of the group „Auswahl“, of about 26 px each.
  await waitFor(() => expect(scrolled).toHaveBeenCalled());
  const { top } = scrolled.mock.calls[0][0] as { top: number };
  expect(top).toBeGreaterThan(6_000);
  await showAiTab();
  scrollTo(scroller, top);
  expect(
    await within(region).findByRole("button", { name: "freeform-001", pressed: true }),
  ).toBeInTheDocument();
});

test("the focus stays on a row deep in a chain when it is scrolled away, under all its hosts (#641)", async () => {
  const [wall, ...inside] = nestedComponents(1);
  const { region, scroller } = await openList([wall, ...inside, ...manyWalls(500)]);
  const focused = within(region).getByRole("button", { name: "freeform-002" });
  act(() => focused.focus());

  scrollTo(scroller, 6_000);

  await waitFor(() => expect(shownWalls(region)).not.toContain("wall-0002"));
  expect(focused).toHaveFocus();
  // Tab and Shift+Tab find the row above, its host, and the one below.
  expect(rowNames(region).slice(0, 6)).toEqual([
    "Unter dem Chat",
    "wall-001",
    "window-001",
    "freeform-001",
    "freeform-002",
    "wall-0001",
  ]);
});

test("a selection made while the list is hidden rolls into view once it is shown again (#641)", async () => {
  const observers: { notify: () => void; element: Element }[] = [];
  vi.stubGlobal(
    "ResizeObserver",
    class {
      readonly #notify: ResizeObserverCallback;
      constructor(notify: ResizeObserverCallback) {
        this.#notify = notify;
      }
      observe(element: Element) {
        observers.push({ element, notify: () => this.#notify([], this as never) });
      }
      unobserve() {}
      disconnect() {}
    },
  );
  try {
    const { scroller } = await openList(nestedComponents(3));
    const scrolled = vi.fn();
    scroller.scrollTo = scrolled;
    const resize = (height: number) =>
      act(async () => {
        Object.defineProperty(scroller, "clientHeight", { configurable: true, value: height });
        observers.filter(({ element }) => element === scroller).forEach(({ notify }) => notify());
      });
    await resize(0);

    await showOtherPanels();
    const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
    fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));
    await waitFor(() => expect(within(search).getByRole("status")).toHaveTextContent("Treffer"));
    await settled();
    expect(scrolled).not.toHaveBeenCalled();

    await showAiTab();
    await resize(600);
    await waitFor(() => expect(scrolled).toHaveBeenCalled());
  } finally {
    vi.unstubAllGlobals();
  }
});
