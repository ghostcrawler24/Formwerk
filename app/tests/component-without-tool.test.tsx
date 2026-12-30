import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { issueTextParts } from "../src/backend/mock/Github";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import {
  contextMenuActions,
  petPaletteActions,
  type OfferedEditAction,
} from "../src/workspace/EditActions";
import { branchMenu, selectInPanel, withVariante } from "./branchSupport";
import { clientPoint } from "./planSupport";

// Ein Bauteil, das kein Werkzeug zeichnet (Freiform, `freeform`), hat keine Einstellungen
// (#557): Der Einstellungsdialog sagt das, statt die Parameterliste der Wand zu laden, im Projekt
// wie auf einem anderen Model Branch. Die Pet Palette bietet ihm, was der Kern an jeder Art ändert:
// Löschen und Auf Geschoss, einer Freiform dazu In Block aufnehmen und Aus Block lösen (#642); für
// Verschieben, Drehen, Spiegeln, Erhöhen und Multiplizieren braucht er eine Achse oder einen Umriss.

const FOLDER = "C:\\Projekte\\Musterhaus";
const FREEFORM = "freeform-001";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0, 4 m long, and a box from (1, 2) to (3, 3) no tool draws, the
 * Freiform.
 */
function freeformBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const box: [number, number][] = [
    [1, 2],
    [3, 2],
    [3, 3],
    [1, 3],
  ];
  project.scenes = [{ ...scene, meshes: [...scene.meshes, mockSlabMesh(FREEFORM, box, 1, 1)] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: FREEFORM, objectType: "freeform", storeyId: "storey-ground" },
        ],
      },
    },
  });
}

/** Strg+T, and the settings dialog once it says that the Freiform has no settings. */
async function refusedSettings(): Promise<HTMLElement> {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    `„${FREEFORM}“ hat keine Einstellungen.`,
  );
  expect(within(dialog).queryByRole("group")).toBeNull();
  expect(within(dialog).queryByRole("textbox")).toBeNull();
  // Nothing to confirm, only to close.
  expect(within(dialog).queryByRole("button", { name: "OK" })).toBeNull();
  expect(within(dialog).getByRole("button", { name: "Schließen" })).toBeEnabled();
  return dialog;
}

test("a component no tool draws gets no settings of the wall, also selected together with a wall", async () => {
  const backend = freeformBackend();
  const lists = vi.spyOn(backend, "parameterList");
  const plan = await withVariante(backend, "Höher", async () => {
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
  });
  await selectInPanel(FREEFORM);
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([FREEFORM]));
  lists.mockClear();

  const dialog = await refusedSettings();
  expect(lists).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Schließen" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  // With the wall first in the selection its list must not stand for both either.
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toHaveLength(2));
  lists.mockClear();

  await refusedSettings();
  expect(lists).not.toHaveBeenCalled();
});

test("nor does it in the view on another Model Branch", async () => {
  const backend = freeformBackend();
  const lists = vi.spyOn(backend, "branchParameterList");
  await withVariante(backend, "Höher", async () => {
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
  });
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toContain(FREEFORM));
  await selectInPanel(FREEFORM);
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual([FREEFORM]));

  const dialog = await refusedSettings();

  expect(within(dialog).getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  expect(lists).not.toHaveBeenCalled();
});

test("the Spritze on it is an error of the core, not the presets of the wall", async () => {
  const backend = freeformBackend();
  await backend.openProject(FOLDER);
  await backend.saveToolPresets("wall", [{ key: "renovationStatus", value: "demolish" }]);

  expect(await backend.sprayToolPresets(FREEFORM)).toEqual({
    status: "error",
    error: { message: "Das Werkzeug „freeform“ hat keine Einstellungen." },
  });
  expect(await backend.sprayToolPresets("wall-001")).toMatchObject({ status: "ok" });
});

test("the Working Changes and an issue name it like the core", async () => {
  const backend = freeformBackend();
  await backend.openProject(FOLDER);
  await backend.deleteObjects([FREEFORM]);

  expect(await backend.workingChanges()).toMatchObject({
    data: { entries: [{ entityId: FREEFORM, name: "Freiform", operation: "deleted" }] },
  });
  expect(issueTextParts(`Zu #${FREEFORM}`, new Set())).toEqual([
    { kind: "text", text: "Zu " },
    { kind: "component", id: FREEFORM, current: null },
  ]);
});

test("the Working Changes and an issue name a stair like the core (#603)", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 });
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  await backend.openProject(FOLDER);
  await backend.createStair({
    baseStorey: "storey-ground",
    topStorey: "storey-001",
    walkingLine: [
      [0, 0],
      [4, 0],
    ],
    parameters: [],
  });

  expect(await backend.workingChanges()).toMatchObject({
    data: { entries: [{ entityId: "stair-001", name: "Treppe", operation: "created" }] },
  });
  expect(issueTextParts("Zu #stair-001", new Set())).toEqual([
    { kind: "text", text: "Zu " },
    { kind: "component", id: "stair-001", current: null },
  ]);
});

const { walls } = mockStoreyScene("storey-ground", [
  { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
]);
const ON_FREEFORM = {
  hotspot: { kind: "body", entityId: FREEFORM },
  slabs: [],
  openings: [],
} as const;

function shown(offered: readonly OfferedEditAction[]): (string | null)[][] {
  return offered.map(({ action, reason }) => [action.name, reason]);
}

test("the Pet Palette and the context menu offer it only what the core changes on every kind", () => {
  const alone = new Set([FREEFORM]);

  expect(shown(petPaletteActions("body", alone, walls, undefined, ON_FREEFORM))).toEqual([
    ["Löschen", null],
    ["Auf Geschoss", null],
  ]);
  expect(shown(contextMenuActions(alone, walls, undefined, ON_FREEFORM))).toEqual([
    ["Löschen", null],
  ]);
});

test("selected with a wall the actions of the wall stay, refused with the reason", () => {
  const both = new Set(["wall-001", FREEFORM]);

  const offered = petPaletteActions("body", both, walls, undefined, ON_FREEFORM);

  expect(offered.map(({ action }) => action.name)).toContain("Verschieben");
  expect(new Set(offered.map(({ reason }) => reason))).toEqual(
    new Set(["Nicht möglich mit einem Bauteil ohne Zeichenwerkzeug in der Auswahl."]),
  );
});

test("a click on it opens the Pet Palette and starts nothing, nor does the key of „Drehen“; its entries work", async () => {
  const backend = freeformBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await selectInPanel(FREEFORM);
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([FREEFORM]));

  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  expect(screen.queryByText(/Drehzentrum/)).toBeNull();

  // The wall and the box fill the view from (0, -0.12) to (4, 3).
  const at = clientPoint(plan, { x: 2, y: 2.5 }, { x: 2, y: 1.44 });
  fireEvent.pointerMove(plan, { ...at, pointerId: 1 });
  fireEvent.click(plan, at);

  const palette = within(await screen.findByRole("toolbar", { name: "Pet Palette" }));
  const entries = palette.getAllByRole("button");
  expect(entries.map((entry) => entry.getAttribute("aria-label"))).toEqual([
    "Löschen",
    "Auf Geschoss",
    "In Block aufnehmen",
    "Aus Block lösen",
  ]);
  expect(entries.map((entry) => entry.getAttribute("aria-pressed"))).toEqual(
    entries.map(() => "false"),
  );
  expect(deleteObjects).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).toBeNull();

  fireEvent.click(palette.getByRole("button", { name: "Auf Geschoss" }));
  const dialog = await screen.findByRole("dialog", { name: "Auf Geschoss" });
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  fireEvent.click(plan, at);
  fireEvent.click(
    within(await screen.findByRole("toolbar", { name: "Pet Palette" })).getByRole("button", {
      name: "Löschen",
    }),
  );
  await waitFor(() => expect(deleteObjects).toHaveBeenCalledWith([FREEFORM]));
});
