import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { selectInPanel } from "./branchSupport";
import { findToolButton, showAiTab, showLeftPanels, showOtherPanels } from "./shellButtons";

/*
 * Auswahl eines Bauteils, das keine Ansicht zeichnet (#554): Freiform (`freeform`) und Objekt
 * (`genericObject`) stehen in der Bauteil-Liste, aber in keiner Szene. *Suchen & Auswählen*, die
 * Bauteil-Liste und Verweise wählen sie trotzdem, außer auf einem gesperrten oder ausgeblendeten
 * Layer; Löschen und Auf Geschoss gehen, sonst wird nichts angeboten.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const FREEFORM = "freeform-001";
const OBJECT = "generic-001";
const UPPER_FREEFORM = "freeform-002";

/**
 * Musterhaus with wall-001 on the Layer „Wand“ of the Erdgeschoss, which has a Freiform and an
 * Objekt on the Layer „Garten“, and a Freiform on the Obergeschoss.
 */
function gardenBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    mockStoreyScene("storey-upper", []),
  ];
  const garden = { storeyId: "storey-ground", layerRef: "layer-002" };
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: FREEFORM, objectType: "freeform", ...garden },
          { id: OBJECT, objectType: "genericObject", ...garden },
          { id: UPPER_FREEFORM, objectType: "freeform", ...garden, storeyId: "storey-upper" },
        ],
      },
    },
    attributes: {
      layer: [
        { id: "layer-001", values: { name: "Wand", visible: true } },
        { id: "layer-002", values: { name: "Garten", visible: true } },
      ],
    },
  });
}

/** Opens Musterhaus; the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend = gardenBackend()): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Waits until the hint text of the statusbar is `text`, „Bereit.“ without a selection. */
async function expectHint(text: string): Promise<void> {
  await waitFor(() => expect(document.querySelector(".statusbar-hint")).toHaveTextContent(text));
}

/** The command `name` of the topbar. */
function command(name: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

/** Switches `label` of a Layer, e.g. „Gesperrt: Garten“, in the panel „Ebenen“. */
async function switchLayer(label: string): Promise<void> {
  await showLeftPanels();
  const tree = await screen.findByRole("tree", { name: "Layer" });
  const button = await within(tree).findByRole("button", { name: label });
  const before = button.getAttribute("aria-pressed");
  fireEvent.click(button);
  await waitFor(() =>
    expect(within(tree).getByRole("button", { name: label })).not.toHaveAttribute(
      "aria-pressed",
      before,
    ),
  );
}

/** *Suchen & Auswählen* with „Typ ist Freiform“; the panel. */
async function searchFreeform(): Promise<HTMLElement> {
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.change(within(panel).getByRole("combobox", { name: "Wert" }), {
    target: { value: "freeform" },
  });
  fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));
  return panel;
}

/** A click on the reference `#id` in a note that names both Freiformen, written if there is none. */
async function clickReference(id: string): Promise<void> {
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Notizblock" });
  if (within(panel).queryByRole("button", { name: `#${id}` }) === null) {
    fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
    const field = await within(panel).findByRole("textbox", { name: "Text" });
    fireEvent.change(field, { target: { value: `Siehe #${FREEFORM} und #${UPPER_FREEFORM}` } });
    fireEvent.blur(field);
  }
  fireEvent.click(await within(panel).findByRole("button", { name: `#${id}` }));
}

test("„Suchen & Auswählen“ selects a Freiform no view draws, in the plan and in 3D", async () => {
  const plan = await openPlan();

  const panel = await searchFreeform();

  await expectHint(FREEFORM);
  expect(within(panel).getByRole("status")).toHaveTextContent("1 Treffer");
  // Nothing to highlight: the scene has no mesh of it.
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);

  fireEvent.keyDown(document.body, { key: "F3" });
  const model = await screen.findByRole("img", { name: "3D" });
  await expectHint("Bereit.");
  fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));
  await expectHint("2 Bauteile ausgewählt");
  expect(modelViewportContent(model)?.highlightedIds).toEqual([]);
});

test("a row of the Bauteil-Liste selects the Freiform and the Objekt; only „Löschen“ and „Auf Geschoss“ are offered", async () => {
  await openPlan();

  for (const id of [OBJECT, FREEFORM]) {
    await selectInPanel(id);
    await expectHint(id);
  }

  expect(command("Löschen")).toBeEnabled();
  expect(command("Auf Geschoss")).toBeEnabled();
  for (const name of ["Teilen", "Anpassen", "Schnittpunkt", "Bezugsseite"]) {
    expect(command(name), name).toBeDisabled();
  }
  fireEvent.click(command("Bearbeiten"));
  for (const name of [/^Ausschneiden/, /^Kopieren/]) {
    expect(screen.getByRole("menuitem", { name })).toBeDisabled();
  }
  fireEvent.keyDown(document.body, { key: "Escape" });
  await selectInPanel(FREEFORM);
  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  await expectHint(FREEFORM);

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    `„${FREEFORM}“ hat keine Einstellungen.`,
  );
});

test("a reference selects it, on the floor plan of its Storey", async () => {
  await openPlan();

  await clickReference(FREEFORM);
  await expectHint(FREEFORM);

  await clickReference(UPPER_FREEFORM);
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await expectHint(UPPER_FREEFORM);
});

test("it stays selected over a new scene, and leaves the selection once its Layer is locked; then nothing selects it", async () => {
  await openPlan();
  await selectInPanel(FREEFORM);
  await expectHint(FREEFORM);

  await switchLayer("Gesperrt: Wand");
  await expectHint(FREEFORM);

  await switchLayer("Gesperrt: Garten");
  await expectHint("Bereit.");
  await selectInPanel(FREEFORM);
  await clickReference(FREEFORM);
  await expectHint("Bereit.");

  await switchLayer("Gesperrt: Garten");
  await waitFor(async () => {
    await selectInPanel(FREEFORM);
    expect(document.querySelector(".statusbar-hint")).toHaveTextContent(FREEFORM);
  });
});

test("on a hidden Layer it leaves the selection too", async () => {
  await openPlan();
  await selectInPanel(FREEFORM);
  await expectHint(FREEFORM);

  await switchLayer("Sichtbar: Garten");

  await expectHint("Bereit.");
});

test("„Löschen“ takes it out of the project and of the selection; Rückgängig brings it back unselected", async () => {
  await openPlan();
  await selectInPanel(FREEFORM);
  await expectHint(FREEFORM);

  fireEvent.keyDown(document.body, { key: "Delete" });

  await expectHint("Bereit.");
  const list = screen.getByRole("region", { name: "Bauteile" });
  await waitFor(() => expect(within(list).queryByRole("button", { name: FREEFORM })).toBeNull());

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  expect(await within(list).findByRole("button", { name: FREEFORM })).toBeInTheDocument();
  await expectHint("Bereit.");
});

test("„Auf Geschoss“ moves it to another Storey, whose floor plan then selects it", async () => {
  const backend = gardenBackend();
  await openPlan(backend);
  await selectInPanel(FREEFORM);
  await expectHint(FREEFORM);

  fireEvent.click(command("Auf Geschoss"));
  const dialog = await screen.findByRole("dialog", { name: "Auf Geschoss" });
  fireEvent.click(within(dialog).getByRole("radio", { name: "Obergeschoss" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Verschieben" }));

  await expectHint("Bereit.");
  expect(await backend.componentList()).toMatchObject({
    data: expect.arrayContaining([
      expect.objectContaining({ id: FREEFORM, storeyId: "storey-upper" }),
    ]) as unknown,
  });
  await clickReference(FREEFORM);
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await showAiTab();
  await expectHint(FREEFORM);
});

test("Strg+A in the floor plan takes only what it draws, as before", async () => {
  const plan = await openPlan();

  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await expectHint("wall-001");
});

test("where every component is drawn, the core is not asked what a selection may take; with a Freiform once per state", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const drawn = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const asked = vi.spyOn(drawn, "selectByCriteria");
  const listed = vi.spyOn(drawn, "componentList");
  await openPlan(drawn);
  await selectInPanel("wall-001");
  await expectHint("wall-001");
  listed.mockClear();
  await switchLayer("Gesperrt: Wand");
  await expectHint("Bereit.");
  await waitFor(() => expect(listed).toHaveBeenCalledOnce());
  expect(asked).not.toHaveBeenCalled();
  cleanup();

  const garden = gardenBackend();
  const askedInGarden = vi.spyOn(garden, "selectByCriteria");
  await openPlan(garden);
  await selectInPanel(FREEFORM);
  await expectHint(FREEFORM);
  expect(askedInGarden).toHaveBeenCalledExactlyOnceWith([], null, null);
});

test("the infobox names the ID a Freiform had before as its earlier ID, not as a Branch ID (#553)", async () => {
  const backend = gardenBackend();
  const openProject = backend.openProject.bind(backend);
  vi.spyOn(backend, "openProject").mockImplementation(async (folder) => {
    const opened = await openProject(folder);
    if (opened.status === "ok") {
      opened.data.idAliases = [{ earlier: "generic-007", current: FREEFORM, pending: false }];
    }
    return opened;
  });
  await openPlan(backend);

  await selectInPanel(FREEFORM);

  const row = await screen.findByRole("group", { name: "Früher" });
  expect(within(row).getByText("generic-007")).toHaveAttribute(
    "title",
    `Frühere ID von ${FREEFORM}`,
  );
});
