import { readFileSync } from "node:fs";

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { chooseFromMenu, findToolButton, showLeftPanels } from "./shellButtons";

// „Ändern heißt speichern“ (#581): Was man an einer offenen Saved View umstellt, gilt, bis man
// ihren Tab schließt; der Tab zeigt es als ungespeichert, *Speichern* schreibt es als einen Undo
// Step, *Zurücksetzen* stellt den gespeicherten Stand her.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the Saved Views „Umbau“ at 1:50 and „Übersicht“ at 1:200 of its floor plan. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.savedViews = [
    mockSavedView("saved-view-001", "Umbau", "view-001", 50),
    mockSavedView("saved-view-002", "Übersicht", "view-001", 200),
  ];
  return project;
}

/** Opens Musterhaus and shows the Saved View „Umbau“. */
async function openUmbau(): Promise<{ backend: MockBackendClient; navigator: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await showLeftPanels();
  const navigator = await screen.findByRole("region", { name: "Navigator" });
  await open(navigator, "Umbau", "50");
  return { backend, navigator };
}

/** Opens the Saved View `name`, saved at 1:`scale`, from the Navigator. */
async function open(navigator: HTMLElement, name: string, scale: string): Promise<void> {
  fireEvent.doubleClick(
    within(navigator).getByRole("button", { name: new RegExp(`^${name} 1:${scale}`) }),
  );
  await screen.findByRole("img", { name });
}

/** The choice „Maßstab“ in the status bar. */
function paperScale(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("combobox", { name: "Maßstab" });
}

/** Chooses 1:`scale` for the plan shown, and waits until it holds. */
async function chooseScale(scale: string): Promise<void> {
  fireEvent.change(paperScale(), { target: { value: scale } });
  await waitFor(() => expect(paperScale()).toHaveDisplayValue(`1:${scale}`));
}

/** The tab of the Saved View `name`; its name says so while something is unsaved. */
function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name: new RegExp(`^${name} · main`) });
}

/** The button `name` of the head of the plan. */
function headButton(name: "Saved View speichern" | "Saved View zurücksetzen"): HTMLElement {
  return within(screen.getByRole("tabpanel", { name: /· main/ })).getByRole("button", { name });
}

async function workingChanges(backend: MockBackendClient): Promise<string[]> {
  const changes = await backend.workingChanges();
  return changes.status === "ok" ? changes.data.entries.map(({ entityId }) => entityId) : [];
}

test("another scale marks the tab as unsaved and changes nothing in the project; „Speichern“ writes it as one Undo Step, and Rückgängig brings the old one back", async () => {
  const { backend, navigator } = await openUmbau();
  await backend.modelCommit("Start", "");
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
  expect(headButton("Saved View speichern")).toHaveAttribute("aria-disabled", "true");

  await chooseScale("20");

  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main ungespeichert");
  expect(screen.getByText("Ungespeichert")).toBeInTheDocument();
  expect(await workingChanges(backend)).toEqual([]);
  // The Navigator shows the saved scale, and that something is unsaved.
  expect(
    within(navigator).getByRole("button", { name: "Umbau 1:50 ungespeichert" }),
  ).toBeInTheDocument();

  fireEvent.click(headButton("Saved View speichern"));

  await waitFor(() => expect(tab("Umbau")).toHaveAccessibleName("Umbau · main"));
  expect(screen.queryByText("Ungespeichert")).toBeNull();
  expect(paperScale()).toHaveDisplayValue("1:20");
  expect(within(navigator).getByRole("button", { name: "Umbau 1:20" })).toBeInTheDocument();
  expect(await workingChanges(backend)).toEqual(["saved-view-001"]);
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  expect(undo.title).toContain("Saved View speichern");

  fireEvent.click(undo);

  await waitFor(() => expect(paperScale()).toHaveDisplayValue("1:50"));
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
});

test("„Zurücksetzen“ shows the saved scale again, and so does choosing it", async () => {
  const { backend } = await openUmbau();
  await chooseScale("20");

  fireEvent.click(headButton("Saved View zurücksetzen"));

  await waitFor(() => expect(paperScale()).toHaveDisplayValue("1:50"));
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
  await chooseScale("10");
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main ungespeichert");
  await chooseScale("50");
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
  expect(await workingChanges(backend)).toEqual([]);
});

test("closing the tab drops what is unsaved, as its × says: opened again, the saved scale holds", async () => {
  const { navigator } = await openUmbau();
  await chooseScale("20");
  const close = screen.getByRole("button", { name: "Umbau · main schließen" });
  expect(close.title).toBe("Umbau · main schließen: Ungespeichertes wird verworfen");

  fireEvent.click(close);

  await within(navigator).findByRole("button", { name: "Umbau 1:50" });
  await open(navigator, "Umbau", "50");
  expect(paperScale()).toHaveDisplayValue("1:50");
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
});

test("Strg+S saves the Saved View shown and no other one, and does nothing in a plan without one", async () => {
  const { backend, navigator } = await openUmbau();
  const save = vi.spyOn(backend, "saveSavedView");
  await chooseScale("20");
  await open(navigator, "Übersicht", "200");
  await chooseScale("500");

  // Without the browser saving the page.
  expect(fireEvent.keyDown(document.body, { key: "s", ctrlKey: true })).toBe(false);

  await waitFor(() => expect(tab("Übersicht")).toHaveAccessibleName("Übersicht · main"));
  expect(save.mock.calls).toEqual([["saved-view-002"]]);
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main ungespeichert");
  // Nothing is unsaved in it any more.
  fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(fireEvent.keyDown(document.body, { key: "s", ctrlKey: true })).toBe(false);
  expect(save).toHaveBeenCalledTimes(1);
});

test("the menu „Projekt“ saves and resets the Saved View shown, and says why it cannot", async () => {
  await openUmbau();
  const menuItem = (name: string) => {
    fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
    return within(screen.getByRole("menu", { name: "Projekt" })).getByRole("menuitem", { name });
  };
  const closeMenu = () =>
    fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  const nothing = menuItem("Saved View speichern");
  expect(nothing).toBeDisabled();
  expect(nothing.title).toBe("Saved View speichern: Nichts ist ungespeichert (Strg+S)");
  closeMenu();
  await chooseScale("20");
  const reset = menuItem("Saved View zurücksetzen");
  expect(reset).toBeEnabled();
  closeMenu();

  fireEvent.click(menuItem("Saved View speichern"));

  await waitFor(() => expect(tab("Umbau")).toHaveAccessibleName("Umbau · main"));
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(menuItem("Saved View speichern").title).toBe(
    "Saved View speichern: Der gezeigte Tab ist keine Saved View (Strg+S)",
  );
});

test("Rückgängig of an earlier „Speichern“ keeps what is unsaved in the tab; „Zurücksetzen“ then shows the scale the file has now", async () => {
  await openUmbau();
  await chooseScale("20");
  fireEvent.click(headButton("Saved View speichern"));
  await waitFor(() => expect(tab("Umbau")).toHaveAccessibleName("Umbau · main"));
  await chooseScale("10");

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }));

  const navigator = screen.getByRole("region", { name: "Navigator" });
  await within(navigator).findByRole("button", { name: "Umbau 1:50 ungespeichert" });
  expect(paperScale()).toHaveDisplayValue("1:10");

  fireEvent.click(headButton("Saved View zurücksetzen"));

  await waitFor(() => expect(paperScale()).toHaveDisplayValue("1:50"));
});

test("when the core refuses to save, its message shows and the tab stays unsaved", async () => {
  const { backend } = await openUmbau();
  await chooseScale("20");
  vi.spyOn(backend, "saveSavedView").mockResolvedValue({
    status: "error",
    error: { message: "Die Datei ist schreibgeschützt." },
  });

  fireEvent.click(headButton("Saved View speichern"));

  await screen.findByText("Die Datei ist schreibgeschützt.");
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main ungespeichert");
});

test("„Saved View anlegen…“ from a changed Saved View keeps the scale it shows", async () => {
  const { navigator } = await openUmbau();
  await chooseScale("20");

  fireEvent.click(within(navigator).getByRole("button", { name: "Saved View anlegen…" }));

  const dialog = await screen.findByRole("dialog", { name: "Saved View anlegen" });
  expect(within(dialog).getByRole("combobox", { name: "Maßstab" })).toHaveDisplayValue("1:20");
});

const ASKED = "Ungespeichertes in Saved Views";

test("„Projekt schließen“ asks while a Saved View has something unsaved; „Abbrechen“ keeps everything, „Verwerfen und schließen“ closes", async () => {
  const { backend } = await openUmbau();
  const closed = vi.spyOn(backend, "closeProject");
  await chooseScale("20");

  await chooseFromMenu("Projekt", "Projekt schließen");
  const asked = await screen.findByRole("dialog", { name: ASKED });
  expect(asked).toHaveTextContent(
    "In der Saved View „Umbau“ ist etwas ungespeichert. Es geht beim Schließen des Projekts verloren.",
  );
  fireEvent.click(within(asked).getByRole("button", { name: "Abbrechen" }));
  expect(closed).not.toHaveBeenCalled();
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main ungespeichert");

  await chooseFromMenu("Projekt", "Projekt schließen");
  const again = await screen.findByRole("dialog", { name: ASKED });
  fireEvent.click(within(again).getByRole("button", { name: "Verwerfen und schließen" }));

  await screen.findByRole("heading", { name: "Zuletzt verwendet" });
  expect(closed).toHaveBeenCalledOnce();
});

test("„Erst speichern“ before „Projekt schließen“ saves every Saved View with something unsaved, then closes", async () => {
  const { backend, navigator } = await openUmbau();
  const save = vi.spyOn(backend, "saveSavedView");
  await chooseScale("20");
  await open(navigator, "Übersicht", "200");
  await chooseScale("500");

  await chooseFromMenu("Projekt", "Projekt schließen");
  const asked = await screen.findByRole("dialog", { name: ASKED });
  expect(asked).toHaveTextContent("In den Saved Views „Umbau“, „Übersicht“ ist etwas ungespeichert.");
  fireEvent.click(within(asked).getByRole("button", { name: "Erst speichern" }));

  await screen.findByRole("heading", { name: "Zuletzt verwendet" });
  expect(save.mock.calls).toEqual([["saved-view-001"], ["saved-view-002"]]);
});

test("„Von GitHub öffnen…“, which replaces the project, asks as well before its dialog opens", async () => {
  await openUmbau();
  await chooseScale("20");

  await chooseFromMenu("Projekt", "Von GitHub öffnen…");
  const asked = await screen.findByRole("dialog", { name: ASKED });
  expect(asked).toHaveTextContent(
    "In der Saved View „Umbau“ ist etwas ungespeichert. Es geht verloren, sobald das andere Projekt geöffnet ist.",
  );
  fireEvent.click(within(asked).getByRole("button", { name: "Abbrechen" }));
  expect(screen.queryByRole("dialog")).toBeNull();

  await chooseFromMenu("Projekt", "Von GitHub öffnen…");
  fireEvent.click(
    within(await screen.findByRole("dialog", { name: ASKED })).getByRole("button", {
      name: "Erst speichern",
    }),
  );
  await screen.findByRole("dialog", { name: "Von GitHub öffnen" });
  expect(screen.queryByRole("dialog", { name: ASKED })).toBeNull();
  expect(tab("Umbau")).toHaveAccessibleName("Umbau · main");
});

test("Strg+S stands in the list of the shortcuts, and no other command there has the same keys", () => {
  const text = readFileSync("../Documentation/ui/ui-README.md", "utf8");
  const start = text.indexOf("| Taste | Aktion | Objekttyp |");
  const list = text.slice(start, text.indexOf("\n## ", start));
  const keys = [...list.matchAll(/^\| ([^|]+) \|/gm)].flatMap((row) =>
    [...row[1].matchAll(/\*\*(Strg\+[^*]+)\*\*/g)].map((key) => key[1]),
  );

  expect(keys).toContain("Strg+S");
  expect(keys).toEqual([...new Set(keys)]);
});
