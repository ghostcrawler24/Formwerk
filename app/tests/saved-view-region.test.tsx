import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, ViewRegion } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { viewportContent } from "../src/viewport";
import { findToolButton, showLeftPanels } from "./shellButtons";
import { VIEWPORT_SIZE } from "./viewportSize";

// Der Ausschnitt der Saved View (#584): Beim Öffnen zeigt der Grundriss genau ihn, in jeder
// Fenstergröße. Zoomen und Verschieben bleiben frei; erst „Ausschnitt übernehmen“ stellt ihn um,
// *Speichern* behält ihn.

const FOLDER = "C:\\Projekte\\Musterhaus";
const BATHROOM: ViewRegion = { center: [3, 1], width: 4 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the Saved Views „Bad“ with a region and „Übersicht“ without. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    {
      id: "view-001",
      viewType: "floorPlan",
      name: "Erdgeschoss",
      storeyId: "storey-ground",
    },
  ];
  project.savedViews = [
    mockSavedView("saved-view-001", "Bad", "view-001", 50, [], { region: BATHROOM }),
    mockSavedView("saved-view-002", "Übersicht", "view-001", 50),
  ];
  return project;
}

/** Opens Musterhaus and gives the Navigator. */
async function openMusterhaus(): Promise<{
  backend: MockBackendClient;
  navigator: HTMLElement;
}> {
  const backend = new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  return {
    backend,
    navigator: await screen.findByRole("region", { name: "Navigator" }),
  };
}

/** The entry of the Saved View `name` in the Navigator. */
function entry(navigator: HTMLElement, name: string): HTMLElement {
  return within(navigator).getByRole("button", {
    name: new RegExp(`^${name} 1:`),
  });
}

/** Opens the Saved View `name` from the Navigator, which selects it too, and gives its plan. */
async function open(navigator: HTMLElement, name: string): Promise<HTMLElement> {
  fireEvent.click(entry(navigator, name));
  fireEvent.doubleClick(entry(navigator, name));
  return screen.findByRole("img", { name });
}

/** The part of the project the plan `name` shows. */
function shown(name: string, width: number = VIEWPORT_SIZE.width): ViewRegion {
  const content = viewportContent(screen.getByRole("img", { name }));
  if (content === undefined) {
    throw new Error(`There is no plan ${name}.`);
  }
  return {
    center: [content.centre.x, content.centre.y],
    width: width / content.pixelsPerMetre,
  };
}

/** Zooms the plan `name` in about its top left quarter, so that its centre moves too. */
function zoom(name: string): void {
  fireEvent.wheel(screen.getByRole("img", { name }), {
    deltaY: -300,
    clientX: 200,
    clientY: 150,
  });
}

/** The settings of the Saved View selected in the Navigator. */
function settings(navigator: HTMLElement) {
  return within(within(navigator).getByRole("region", { name: "Einstellungen" }));
}

function expectSame(actual: ViewRegion, expected: ViewRegion): void {
  expect(actual.center[0]).toBeCloseTo(expected.center[0], 6);
  expect(actual.center[1]).toBeCloseTo(expected.center[1], 6);
  expect(actual.width).toBeCloseTo(expected.width, 6);
}

async function workingChanges(backend: MockBackendClient): Promise<string[]> {
  const changes = await backend.workingChanges();
  return changes.status === "ok" ? changes.data.entries.map(({ entityId }) => entityId) : [];
}

test.each([800, 500])(
  "opened in a window %i px wide, the plan shows exactly the region; one without shows the whole plan",
  async (width) => {
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(width);
    const { navigator } = await openMusterhaus();

    await open(navigator, "Bad");
    expectSame(shown("Bad", width), BATHROOM);
    expect(settings(navigator).getByText("4.00 m breit")).toBeInTheDocument();

    await open(navigator, "Übersicht");
    expect(shown("Übersicht", width).center[0]).toBeCloseTo(2, 6);
    expect(shown("Übersicht", width).width).toBeGreaterThan(4);
    expect(settings(navigator).getByText("Ganzer Grundriss")).toBeInTheDocument();
  },
);

test("zooming and moving are free: nothing is unsaved and the backend hears nothing; „Ausschnitt zeigen“ goes back", async () => {
  const { backend, navigator } = await openMusterhaus();
  const plan = await open(navigator, "Bad");
  const changed = vi.spyOn(backend, "changeSavedView");
  const state = vi.spyOn(backend, "projectState");

  zoom("Bad");
  fireEvent.pointerDown(plan, { button: 1, clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 300 });
  fireEvent.pointerUp(plan, { button: 1, clientX: 500, clientY: 300 });

  const moved = shown("Bad");
  expect(moved.width).toBeLessThan(4);
  expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50");
  expect(screen.getByRole("tab", { name: /^Bad/ })).toHaveAccessibleName("Bad · main");
  expect(changed).not.toHaveBeenCalled();
  expect(state).not.toHaveBeenCalled();

  // Another setting redraws the plan and leaves the view where it is.
  fireEvent.change(settings(navigator).getByRole("combobox", { name: "Maßstab" }), {
    target: { value: "20" },
  });
  await waitFor(() =>
    expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50 ungespeichert"),
  );
  expect(shown("Bad")).toEqual(moved);

  fireEvent.click(screen.getByRole("button", { name: "Ausschnitt zeigen" }));
  expectSame(shown("Bad"), BATHROOM);
});

test("„Ausschnitt übernehmen“ takes the part shown, unsaved until „Speichern“; closed and opened again, the plan shows it", async () => {
  const { backend, navigator } = await openMusterhaus();
  await backend.modelCommit("Start", "");
  await open(navigator, "Bad");
  zoom("Bad");
  const taken = shown("Bad");

  fireEvent.click(settings(navigator).getByRole("button", { name: "Ausschnitt übernehmen" }));

  await waitFor(() =>
    expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50 ungespeichert"),
  );
  expectSame(shown("Bad"), taken);
  expect(await workingChanges(backend)).toEqual([]);

  fireEvent.click(settings(navigator).getByRole("button", { name: "Saved View speichern" }));

  await waitFor(() => expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50"));
  expect(await workingChanges(backend)).toEqual(["saved-view-001"]);
  zoom("Bad");
  fireEvent.click(screen.getByRole("button", { name: "Bad · main schließen" }));
  await waitFor(() => expect(screen.queryByRole("img", { name: "Bad" })).toBeNull());
  await open(navigator, "Bad");
  expectSame(shown("Bad"), taken);

  // Rückgängig brings the old one back, also into the plan shown.
  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", {
      name: "Rückgängig",
    }),
  );
  await waitFor(() => expectSame(shown("Bad"), BATHROOM));
});

test("taken without having moved, nothing is unsaved", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Bad");
  const changed = vi.spyOn(backend, "changeSavedView");

  fireEvent.click(settings(navigator).getByRole("button", { name: "Ausschnitt übernehmen" }));

  expect(changed).toHaveBeenCalledWith("saved-view-001", [{ setting: "region", value: BATHROOM }]);
  await changed.mock.results[0].value;
  expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50");
});

test("„Zurücksetzen“ and closing the tab go back to the saved region", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Bad");
  const take = async () => {
    zoom("Bad");
    fireEvent.click(
      settings(navigator).getByRole("button", {
        name: "Ausschnitt übernehmen",
      }),
    );
    await waitFor(() =>
      expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50 ungespeichert"),
    );
  };

  await take();
  fireEvent.click(
    settings(navigator).getByRole("button", {
      name: "Saved View zurücksetzen",
    }),
  );
  await waitFor(() => expectSame(shown("Bad"), BATHROOM));

  await take();
  fireEvent.click(screen.getByRole("button", { name: /^Bad · main.* schließen/ }));
  await waitFor(() => expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50"));
  await open(navigator, "Bad");
  expectSame(shown("Bad"), BATHROOM);
});

test("„Ganzen Grundriss zeigen“ takes the region away, and the plan shows everything", async () => {
  const { navigator } = await openMusterhaus();
  await open(navigator, "Übersicht");
  const all = shown("Übersicht");
  const whole = () =>
    settings(navigator).getByRole("button", {
      name: "Ganzen Grundriss zeigen",
    });
  expect(whole()).toHaveAttribute("aria-disabled", "true");
  expect(screen.queryByRole("button", { name: "Ausschnitt zeigen" })).toBeNull();
  await open(navigator, "Bad");

  fireEvent.click(whole());

  await waitFor(() => expectSame(shown("Bad"), all));
  expect(settings(navigator).getByText("Ganzer Grundriss")).toBeInTheDocument();
  expect(entry(navigator, "Bad")).toHaveAccessibleName("Bad 1:50 ungespeichert");
});

test("the region is taken only from the tab of the Saved View itself; otherwise the button says so", async () => {
  const { backend, navigator } = await openMusterhaus();
  const changed = vi.spyOn(backend, "changeSavedView");

  fireEvent.click(entry(navigator, "Bad"));

  const take = settings(navigator).getByRole("button", {
    name: "Ausschnitt übernehmen",
  });
  expect(take).toHaveAttribute("aria-disabled", "true");
  expect(take.title).toContain("erst ihren Tab zeigen");
  fireEvent.click(take);
  expect(changed).not.toHaveBeenCalled();
});

test("„Saved View anlegen…“ keeps the part of the plan shown, and the new one opens with it", async () => {
  const { backend, navigator } = await openMusterhaus();
  const name = "Grundriss Erdgeschoss";
  zoom(name);
  const part = shown(name);
  const created = vi.spyOn(backend, "createSavedView");
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", {
    name: "Saved View anlegen",
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Detail" },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expectSame(created.mock.calls[0][0].region as ViewRegion, part);
  await open(navigator, "Detail");
  expectSame(shown("Detail"), part);
});

test("with 3D in front „Saved View anlegen…“ keeps the region of the Saved View shown last", async () => {
  const { backend, navigator } = await openMusterhaus();
  await open(navigator, "Bad");
  fireEvent.click(screen.getByRole("tab", { name: "3D · main" }));
  await screen.findByRole("img", { name: "3D" });
  const created = vi.spyOn(backend, "createSavedView");
  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));
  const dialog = await screen.findByRole("dialog", {
    name: "Saved View anlegen",
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  await waitFor(() => expect(created).toHaveBeenCalled());
  expect(created.mock.calls[0][0].region).toEqual(BATHROOM);
});

test("a width that is not above 0 is refused, for a new Saved View and an old one", async () => {
  const { backend } = await openMusterhaus();
  const refused = {
    status: "error",
    error: {
      message: "invalid change: the region of a Saved View must have a center and a width above 0",
    },
  };
  const region: ViewRegion = { center: [0, 0], width: 0 };

  expect(
    await backend.changeSavedView("saved-view-001", [{ setting: "region", value: region }]),
  ).toMatchObject(refused);
  expect(
    await backend.createSavedView({
      viewId: "view-001",
      name: "Leer",
      scale: 50,
      region,
    }),
  ).toMatchObject(refused);
  // A floor plan View has no region of its own.
  expect(
    await backend.changeSavedView("view-001", [{ setting: "region", value: BATHROOM }]),
  ).toMatchObject({
    status: "error",
    error: { message: "invalid change: view-001 is no Saved View" },
  });
});
