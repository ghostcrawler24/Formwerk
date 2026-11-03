import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { findToolButton, showAiTab } from "./shellButtons";

// Kantenwinkel im Einstellungsdialog der Decke (#322): der Abschnitt *Kanten* mit einer Zeile je
// Kante des Umrisses und jeder Aussparung (leer = senkrecht, -80° bis 80°), ein Bogen ohne Feld;
// OK schreibt die geänderten Winkel als „Kantenwinkel setzen“ in einem Undo-Schritt. Nur bei
// genau einer ausgewählten Decke.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * A slab 4 × 3 m: its edge 2 leans 20°, its edge 3 is an arc; the cut-out has an edge of 15°.
 * Beside it a plain slab-002.
 */
const SLABS: SceneSlab[] = [
  {
    entityId: "slab-001",
    outline: [
      { point: [0, 0], bulge: 0 },
      { point: [4, 0], bulge: 0, edgeAngle: 20 },
      { point: [4, 3], bulge: 0.25 },
      { point: [0, 3], bulge: 0 },
    ],
    cutouts: [
      [
        { point: [1, 1], bulge: 0 },
        { point: [2, 1], bulge: 0 },
        { point: [2, 2], bulge: 0, edgeAngle: 15 },
        { point: [1, 2], bulge: 0 },
      ],
    ],
    thickness: 0.25,
    top: 0,
  },
  {
    entityId: "slab-002",
    outline: [
      { point: [10, 0], bulge: 0 },
      { point: [14, 0], bulge: 0 },
      { point: [14, 3], bulge: 0 },
      { point: [10, 3], bulge: 0 },
    ],
    thickness: 0.25,
    top: 0,
  },
];

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", []);
  project.scenes = [
    {
      ...scene,
      slabs: SLABS,
      meshes: SLABS.map((slab) =>
        mockSlabMesh(
          slab.entityId,
          slab.outline.map(({ point }) => point),
          0,
          0.25,
        ),
      ),
    },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Decke");
}

/** Selects the slab `id` in the panel *Bauteile*. */
async function selectInPanel(id: string): Promise<void> {
  await showAiTab();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  fireEvent.click(await within(region).findByRole("button", { name: id }));
}

async function settingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("combobox", { name: "Bezugsseite" });
  return dialog;
}

function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

test("the section Kanten has a row per edge of the outline and of the cut-out, empty for upright, and no field at an arc", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await selectInPanel("slab-001");

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const section = await within(dialog).findByRole("group", { name: "Kanten" });
  expect(within(section).getByRole("textbox", { name: "Kante 1 (°)" })).toHaveValue("");
  expect(within(section).getByRole("textbox", { name: "Kante 2 (°)" })).toHaveValue("20");
  expect(within(section).queryByRole("textbox", { name: "Kante 3 (°)" })).toBeNull();
  expect(within(section).getByText("Kante 3")).toBeInTheDocument();
  expect(within(section).getByText("Bogen, senkrecht")).toBeInTheDocument();
  expect(within(section).getByRole("textbox", { name: "Kante 4 (°)" })).toHaveValue("");
  expect(within(section).getByRole("textbox", { name: "Aussparung 1, Kante 1 (°)" })).toHaveValue("");
  expect(within(section).getByRole("textbox", { name: "Aussparung 1, Kante 3 (°)" })).toHaveValue("15");
  expect(within(section).getAllByRole("textbox")).toHaveLength(7);
});

test("OK sets the changed angles in one Undo Step „Kantenwinkel setzen“, an emptied field makes the edge upright", async () => {
  const backend = musterhausBackend();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();

  fireEvent.change(await within(dialog).findByRole("textbox", { name: "Kante 1 (°)" }), {
    target: { value: "30" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Kante 2 (°)" }), {
    target: { value: "" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Aussparung 1, Kante 3 (°)" }), {
    target: { value: "-10" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).not.toHaveBeenCalled();
  expect(editSlabOutline).toHaveBeenCalledOnce();
  expect(editSlabOutline).toHaveBeenCalledWith({
    slabId: "slab-001",
    ring: { kind: "outline" },
    operation: {
      kind: "setEdgeAngles",
      angles: [
        { ring: { kind: "outline" }, edge: 0, angle: 30 },
        { ring: { kind: "outline" }, edge: 1, angle: null },
        { ring: { kind: "cutout", index: 0 }, edge: 2, angle: -10 },
      ],
    },
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Kantenwinkel setzen (Strg+Z)"));

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const again = await settingsDialog();
  expect(await within(again).findByRole("textbox", { name: "Kante 1 (°)" })).toHaveValue("30");
  expect(within(again).getByRole("textbox", { name: "Kante 2 (°)" })).toHaveValue("");
  expect(within(again).getByRole("textbox", { name: "Aussparung 1, Kante 3 (°)" })).toHaveValue("-10");
});

test("an angle beyond 80° or no number greys out OK and sends nothing", async () => {
  const backend = musterhausBackend();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  await openPlan(backend);
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();
  const field = await within(dialog).findByRole("textbox", { name: "Kante 1 (°)" });

  fireEvent.change(field, { target: { value: "81" } });
  expect(field).toHaveAttribute("aria-invalid", "true");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();

  fireEvent.change(field, { target: { value: "abc" } });
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();

  fireEvent.change(field, { target: { value: "80" } });
  expect(field).toHaveAttribute("aria-invalid", "false");
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeEnabled();
  expect(editSlabOutline).not.toHaveBeenCalled();
});

test("OK without a change to the angles sends no Kantenwinkel", async () => {
  const backend = musterhausBackend();
  const editSlabOutline = vi.spyOn(backend, "editSlabOutline");
  await openPlan(backend);
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await settingsDialog();
  await within(dialog).findByRole("group", { name: "Kanten" });

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(editSlabOutline).not.toHaveBeenCalled();
});

test("with two slabs selected the dialog has no section Kanten", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await selectInPanel("slab-001");
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();

  expect(within(dialog).queryByRole("group", { name: "Kanten" })).toBeNull();
  expect(within(dialog).queryByRole("textbox", { name: "Kante 1 (°)" })).toBeNull();
});

test("the Werkzeug-Voreinstellungen of the slab have no section Kanten", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  fireEvent.click(await findToolButton("Decke"));

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" });
  await within(dialog).findByRole("combobox", { name: "Funktion" });
  expect(within(dialog).queryByRole("group", { name: "Kanten" })).toBeNull();
});
