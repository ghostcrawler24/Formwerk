import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, toolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x, 0.24 m thick and 2.80 m high. The plan of the Erdgeschoss shows wall-001 at
 * y ≈ 522 px, wall-002 at y ≈ 78 px.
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

const ON_WALL_001: Metres = { x: 2, y: 0 };
const ON_WALL_002: Metres = { x: 2, y: 3 };

/** The middle of the view in {@link musterhaus}: the middle of the walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** Musterhaus with the presets of the wall 0.30 m thick and 3.00 m high. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    toolPresets: { wall: { thickness: 0.3, height: 3 } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

async function field(name: string): Promise<HTMLInputElement> {
  return (await within(infobox()).findByRole("textbox", { name })) as HTMLInputElement;
}

function command(label: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: label });
}

test("Alt+Klick auf eine Wand (Pipette) übernimmt ihre Einstellungen in die Voreinstellung und schaltet „Wand“ ein, ohne Änderung am Projekt", async () => {
  const backend = musterhausBackend();
  const changeObjectParameters = vi.spyOn(backend, "changeObjectParameters");
  const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true });

  await waitFor(() => expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true"));
  await waitFor(async () => expect(await field("Dicke")).toHaveValue("0.24"));
  expect(await field("Höhe")).toHaveValue("2.80");
  expect(changeObjectParameters).not.toHaveBeenCalled();
  expect(sprayToolPresets).not.toHaveBeenCalled();
  expect(command("Rückgängig")).toBeDisabled();

  // The next wall takes them, from (0, 1.5) to (4, 1.5).
  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([
      { key: "thickness", value: 0.24 },
      { key: "height", value: 2.8 },
    ]),
  );
});

test("Alt+Klick auf eine Decke (Pipette) übernimmt Konturstift, Linientyp und Oberflächen in die Voreinstellung, und die nächste Decke bekommt sie (#471, #478)", async () => {
  const project = musterhaus();
  const [scene] = project.scenes;
  const outline: [number, number][] = [
    [0, 0],
    [4, 0],
    [4, 3],
    [0, 3],
  ];
  scene.slabs = [
    {
      entityId: "slab-001",
      outline: outline.map((point) => ({ point, bulge: 0 })),
      thickness: 0.25,
      top: 0,
    },
  ];
  scene.meshes.push(mockSlabMesh("slab-001", outline, 0, 0.25));
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const plan = await openPlan(backend);
  const picked = [
    { key: "cutContourPen", value: 5 },
    { key: "cutContourLineTypeRef", value: "line-type-002" },
    { key: "separateSides", value: true },
    { key: "sideSurfaces.top", value: "surface-001" },
    { key: "sideSurfaces.bottom", value: "surface-002" },
  ];
  await backend.changeObjectParameters(["slab-001"], picked);

  fireEvent.click(plan, { ...at(plan, CENTRE), altKey: true });

  await waitFor(() => expect(toolButton("Decke")).toHaveAttribute("aria-pressed", "true"));
  const presets = await backend.toolPresets("slab");
  const settings = presets.status === "ok" ? presets.data : [];
  expect(settings).toEqual(expect.arrayContaining(picked));
  const created = await backend.createSlab({
    baseStorey: "storey-ground",
    outline: outline.map(([x, y]) => ({ point: [x + 10, y], bulge: 0 })),
    parameters: settings,
  });
  expect(created.status === "ok" ? (created.data.notice ?? null) : "error").toBeNull();
  const values = await backend.objectParameters(["slab-002"]);
  expect(values.status === "ok" ? values.data : []).toEqual(
    expect.arrayContaining(picked.map((setting) => expect.objectContaining(setting))),
  );
});

test("Strg+Alt+Klick auf eine Wand (Spritze) überträgt die gespeicherte Voreinstellung auf sie, als Undo-Schritt „Spritze“", async () => {
  // Presets saved before, e.g. in an earlier session, count as picked up (#199).
  const backend = musterhausBackend();
  const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const plan = await openPlan(backend);

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true, ctrlKey: true });

  await waitFor(() => expect(sprayToolPresets).toHaveBeenCalledOnce());
  expect(sprayToolPresets).toHaveBeenCalledWith("wall-002");
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Spritze (Strg+Z)"),
  );
  expect(saveToolPresets).not.toHaveBeenCalled();
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(await field("Dicke")).toHaveValue("0.30");
  expect(await field("Höhe")).toHaveValue("3.00");
});

test("ohne gespeicherte Voreinstellung tut Strg+Alt+Klick nichts, auch keine Auswahl, bis die Pipette Einstellungen aufnimmt", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const plan = await openPlan(backend);
  // Another thickness and height on wall-002 than on wall-001, the Pipette picks up.
  await backend.changeObjectParameters(
    ["wall-002"],
    [
      { key: "thickness", value: 0.3 },
      { key: "height", value: 3 },
    ],
  );

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true, ctrlKey: true });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(sprayToolPresets).not.toHaveBeenCalled();
  expect(within(infobox()).queryByRole("textbox", { name: "Dicke" })).toBeNull();

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true });
  await waitFor(() => expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true"));
  fireEvent.click(toolButton("Auswahl"));
  const savedByPipette = saveToolPresets.mock.calls.length;

  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true, ctrlKey: true });

  await waitFor(() => expect(sprayToolPresets).toHaveBeenCalledExactlyOnceWith("wall-002"));
  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Spritze (Strg+Z)"),
  );
  expect(saveToolPresets).toHaveBeenCalledTimes(savedByPipette);
  // The presets are those the Pipette picked up from wall-001.
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(await field("Dicke")).toHaveValue("0.24");
  expect(await field("Höhe")).toHaveValue("2.80");
});

test("im Werkzeug „Wand“ nimmt Alt+Klick auf eine Wand vor dem ersten Punkt deren Einstellungen auf, ohne einen Punkt zu setzen (wie Archicad)", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(toolButton("Wand"));
  expect(await field("Dicke")).toHaveValue("0.30");

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true });

  await waitFor(async () => expect(await field("Dicke")).toHaveValue("0.24"));
  expect(await field("Höhe")).toHaveValue("2.80");
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Anfangspunkt klicken.");
  expect(command("Rückgängig")).toBeDisabled();
  // The next wall takes them, from (0, 1.5) to (4, 1.5).
  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 1.5 }));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  // The Alt+Klick on wall-001, at y = 0, set no point.
  expect(createWall.mock.calls[0][0]).toMatchObject({
    start: [expect.closeTo(0, 2), 1.5],
    end: [expect.closeTo(4, 2), 1.5],
  });
  expect(createWall.mock.calls[0][0].parameters).toEqual(
    expect.arrayContaining([{ key: "thickness", value: 0.24 }]),
  );
});

test("in einer laufenden Aktion hebt Alt nur den Punktfang auf: weder Pipette noch Spritze", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const sprayToolPresets = vi.spyOn(backend, "sprayToolPresets");
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);

  // „Verschieben“ of wall-001, its second click with Alt and Strg on wall-002.
  fireEvent.click(plan, at(plan, ON_WALL_001));
  await field("Dicke");
  // On the body, beside the reference line.
  fireEvent.click(plan, at(plan, { x: 1.325, y: -0.052 }));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true, ctrlKey: true });
  await waitFor(() => expect(moveObjects).toHaveBeenCalledOnce());

  // The second point of a wall with Alt on wall-002.
  fireEvent.click(toolButton("Wand"));
  fireEvent.click(plan, at(plan, { x: 0, y: 1.5 }));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());

  expect(saveToolPresets).not.toHaveBeenCalled();
  expect(sprayToolPresets).not.toHaveBeenCalled();
});

test("die Pipette nimmt die Beschreibung einer Wand nicht auf, und die Spritze lässt die der Wand stehen (#283)", async () => {
  const backend = musterhausBackend();
  const saveToolPresets = vi.spyOn(backend, "saveToolPresets");
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(
    ["wall-001"],
    [{ key: "description", value: "Aussenwand Süd" }],
  );
  await backend.changeObjectParameters(
    ["wall-002"],
    [
      { key: "description", value: "Aussenwand Nord" },
      { key: "thickness", value: 0.3 },
    ],
  );

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true });

  await waitFor(() => expect(saveToolPresets).toHaveBeenCalledOnce());
  expect(saveToolPresets.mock.calls[0][1].map(({ key }) => key)).not.toContain("description");
  const presets = await backend.toolPresets("wall");
  expect(presets.status === "ok" && presets.data.map(({ key }) => key)).not.toContain(
    "description",
  );
  fireEvent.click(toolButton("Auswahl"));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), altKey: true, ctrlKey: true });

  await waitFor(() =>
    expect(command("Rückgängig")).toHaveAttribute("title", "Rückgängig: Spritze (Strg+Z)"),
  );
  const values = await backend.objectParameters(["wall-002"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((parameter) => parameter.key === key)?.value : null;
  expect(value("thickness")).toBe(0.24);
  expect(value("description")).toBe("Aussenwand Nord");
});
