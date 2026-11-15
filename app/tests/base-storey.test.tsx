import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { findToolButton, showAiTab } from "./shellButtons";

// Bezugsgeschoss von Wand und Decke (#324): das Feld steht im Einstellungsdialog und in der
// Infobox von Wand und Decke, auch für mehrere Bauteile gemeinsam, und nicht in den
// Werkzeug-Voreinstellungen. Ändern setzt das Bauteil auf das neue Geschoss.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

const OUTLINE: [number, number][] = [
  [0, 0],
  [4, 0],
  [4, 3],
  [0, 3],
];

/** Musterhaus with two Storeys, wall-001 and the slab slab-001 on the ground one. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  const ground = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const slab = {
    entityId: "slab-001",
    outline: OUTLINE.map((point) => ({ point, bulge: 0 })),
    thickness: 0.25,
    top: 0,
  };
  project.scenes = [
    { ...ground, slabs: [slab], meshes: [...ground.meshes, mockSlabMesh("slab-001", OUTLINE, 0, 0.25)] },
    { ...mockStoreyScene("storey-upper", []), slabs: [] },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Selects the component `id` in the panel *Bauteile*. */
async function selectInPanel(id: string): Promise<void> {
  await showAiTab();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  fireEvent.click(await within(region).findByRole("button", { name: id }));
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

async function settingsDialog(): Promise<HTMLElement> {
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("combobox", { name: "Bezugsgeschoss" });
  return dialog;
}

test("the settings of a slab offer the Base Storey and a new one is sent alone", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);
  await selectInPanel("slab-001");

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });

  const dialog = await settingsDialog();
  const storey = within(dialog).getByRole("combobox", { name: "Bezugsgeschoss" });
  expect(storey).toHaveValue("storey-ground");
  expect(
    within(storey)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Erdgeschoss", "Obergeschoss"]);
  fireEvent.change(storey, { target: { value: "storey-upper" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "baseStorey", value: "storey-upper" }]);
});

test("the infobox of a slab and of a wall choose the Base Storey", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  await openPlan(backend);

  await selectInPanel("slab-001");
  const slabStorey = await within(infobox()).findByRole("combobox", { name: "Bezugsgeschoss" });
  expect(slabStorey).toHaveValue("storey-ground");
  fireEvent.change(slabStorey, { target: { value: "storey-upper" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["slab-001"], [{ key: "baseStorey", value: "storey-upper" }]),
  );

  await selectInPanel("wall-001");
  const wallStorey = await within(infobox()).findByRole("combobox", { name: "Bezugsgeschoss" });
  expect(wallStorey).toHaveValue("storey-ground");
  fireEvent.change(wallStorey, { target: { value: "storey-upper" } });
  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["wall-001"], [{ key: "baseStorey", value: "storey-upper" }]),
  );
});

test("wall and slab selected together change their Base Storey in one step", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const changed = await backend.changeObjectParameters(
    ["wall-001", "slab-001"],
    [{ key: "baseStorey", value: "storey-upper" }],
  );

  expect(changed.status).toBe("ok");
  if (changed.status === "ok") {
    const upper = changed.data.state.scenes.find((scene) => scene.storeyId === "storey-upper");
    expect(upper?.walls.map((wall) => wall.entityId)).toEqual(["wall-001"]);
    expect(upper?.slabs?.map((slab) => slab.entityId)).toEqual(["slab-001"]);
    expect(upper?.slabs?.[0].top).toBe(3);
    expect(changed.data.state.undo).toBe("Einstellungen ändern");
  }
});

test("the Base Storey is no field of the Werkzeug-Voreinstellungen", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  for (const tool of ["wall", "slab"]) {
    const presets = await backend.toolPresets(tool);
    expect(presets.status).toBe("ok");
    if (presets.status === "ok") {
      expect(presets.data.map(({ key }) => key)).not.toContain("baseStorey");
    }
  }
});
