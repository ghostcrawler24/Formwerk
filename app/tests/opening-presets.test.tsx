import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry, ParameterValue, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Die Voreinstellung der Werkzeuge *Fenster* und *Tür* in der Infobox (#556): ihre Felder gelten
// für das nächste Bauteil; nennt sie einen Typ, stehen dessen Werte nur lesbar da. Vorschau und
// angelegtes Bauteil haben mit und ohne Typ dieselben Maße.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of both walls with their thickness. */
const CENTRE = { x: 2.06, y: 1.44 };

/** What the panel „Bauteile“ lists: the window a test sets. */
const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", name: "Südwand", storeyId: "storey-ground" },
  { id: "window-001", objectType: "window", name: "Fenster Süd", hostId: "wall-001" },
];

/** The note of a field whose value the type gives. */
const FROM_F01 = "Wert aus dem Typ F01 Holz-Metall";
const FROM_T01 = "Wert aus dem Typ T01 Schiebetür";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3),
 * 0.24 m thick and connected, with a Window Type and a Door Type, and the presets `toolPresets`.
 */
function musterhausBackend(
  toolPresets: Record<string, Record<string, ParameterValue | null>> = {},
): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  scene.walls[0].connections = { start: [], end: [{ wallId: "wall-002", end: "start" }] };
  scene.walls[1].connections = { start: [{ wallId: "wall-001", end: "end" }], end: [] };
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-29T09:30:00Z" }],
    attributes: {
      windowType: [
        {
          id: "window-type-001",
          values: { code: "F01", name: "Holz-Metall", "frame.width": 0.1, "frame.depth": 0.09 },
        },
      ],
      doorType: [
        {
          id: "door-type-001",
          values: { code: "T01", name: "Schiebetür", doorKind: "sliding", overlap: 0.15 },
        },
        {
          id: "door-type-002",
          values: {
            code: "T02",
            name: "Innentür",
            "doorFrame.kind": "wraparound",
            "doorFrame.width": 0.07,
          },
        },
      ],
    },
    toolPresets,
    folders: { [FOLDER]: { project, components: COMPONENTS } },
  });
}

/** Holds back the CAD Attributes of `backend`, with the types, until the function it gives. */
function holdAttributes(backend: MockBackendClient): () => void {
  const load = backend.cadAttributes.bind(backend);
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.spyOn(backend, "cadAttributes").mockImplementation(() => held.then(load));
  return () => release();
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with `tool` on. */
async function openTool(backend: MockBackendClient, tool: "Fenster" | "Tür"): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton(tool));
  await infobox().findByRole("group", { name: "Methode" });
  return plan;
}

function infobox() {
  const banner = within(screen.getByRole("banner"));
  return within(banner.getByRole("group", { name: "Infobox" }));
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
}

function click(plan: HTMLElement, x: number, y: number): void {
  move(plan, x, y);
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

/** Types `text` into the length field `name` of the infobox. */
async function typeLength(name: string, text: string): Promise<void> {
  const field = await infobox().findByRole("textbox", { name });
  fireEvent.change(field, { target: { value: text } });
  fireEvent.keyDown(field, { key: "Enter" });
}

/** From where to where along wall-001 the preview shows the opening, to the millimetre. */
function previewSpan(plan: HTMLElement): [number, number] | null {
  const shape = (viewportContent(plan)?.preview ?? []).find(
    (candidate): candidate is Extract<PreviewShape, { kind: "polygon" }> =>
      candidate.kind === "polygon",
  );
  const along = shape?.points.map(({ x }) => Math.round(x * 1000) / 1000) ?? [];
  return along.length === 0 ? null : [Math.min(...along), Math.max(...along)];
}

/** The one opening of the project. */
async function created(backend: MockBackendClient): Promise<SceneOpening> {
  let opening: SceneOpening | undefined;
  await waitFor(async () => {
    const state = await backend.projectState();
    opening = state.status === "ok" ? state.data.scenes[0].openings?.[0] : undefined;
    expect(opening).toBeDefined();
  });
  return opening!;
}

async function valuesOf(backend: MockBackendClient, entityId: string) {
  const values = await backend.objectParameters([entityId]);
  return Object.fromEntries(
    values.status === "ok" ? values.data.map(({ key, value }) => [key, value]) : [],
  );
}

test("with „Fenster“ on the infobox shows the values of its presets; a new width holds for the next window, no Undo Step", async () => {
  const backend = musterhausBackend();
  const save = vi.spyOn(backend, "saveToolPresets");
  const plan = await openTool(backend, "Fenster");

  expect(await infobox().findByRole("textbox", { name: "Breite" })).toHaveValue("1.00");
  expect(infobox().getByRole("textbox", { name: "Höhe" })).toHaveValue("1.25");
  expect(infobox().getByRole("textbox", { name: "Brüstungshöhe" })).toHaveValue("0.90");
  expect(infobox().getByRole("textbox", { name: "Rahmentiefe" })).not.toHaveAttribute("readonly");
  // The second click gives the exterior side, so a field of it would change nothing.
  expect(infobox().queryByRole("combobox", { name: "Außenseite" })).toBeNull();

  await typeLength("Breite", "1.5");
  await waitFor(() => expect(save).toHaveBeenCalledWith("window", [{ key: "width", value: 1.5 }]));
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toBeDisabled();

  move(plan, 1.2, 0);
  await waitFor(() => expect(previewSpan(plan)).toEqual([0.45, 1.95]));
  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  expect(await created(backend)).toMatchObject({ width: 1.5, centerDistance: 1.2 });
});

test("with „Tür“ on the infobox shows the values of its presets; a new width holds for the next door", async () => {
  const backend = musterhausBackend();
  const plan = await openTool(backend, "Tür");

  expect(await infobox().findByRole("textbox", { name: "Breite" })).toHaveValue("1.00");
  expect(infobox().getByRole("textbox", { name: "Höhe" })).toHaveValue("2.10");
  expect(infobox().getByRole("combobox", { name: "Art der Tür" })).toHaveValue("single");
  // The quadrant of the second click gives both sides.
  expect(infobox().queryByRole("combobox", { name: "Bandseite" })).toBeNull();
  expect(infobox().queryByRole("combobox", { name: "Aufschlagseite" })).toBeNull();

  await typeLength("Breite", "0.8");
  move(plan, 1.2, 0);
  await waitFor(() => expect(previewSpan(plan)).toEqual([0.8, 1.6]));
  click(plan, 1.2, 0);
  click(plan, 1, 0.6);
  expect(await created(backend)).toMatchObject({ kind: "door", width: 0.8, centerDistance: 1.2 });
});

test("with a type in the presets its values show read only, naming the type; the size stays that of the presets, in the preview and the window", async () => {
  const backend = musterhausBackend({
    window: { typeRef: "window-type-001", width: 0.8, "frame.depth": 0.05 },
  });
  const plan = await openTool(backend, "Fenster");

  const depth = await infobox().findByRole("textbox", { name: "Rahmentiefe" });
  expect(depth).toHaveValue("0.09");
  expect(depth).toHaveAttribute("readonly");
  expect(depth).toHaveAccessibleDescription(FROM_F01);
  const kind = infobox().getByRole("combobox", { name: "Art" });
  expect(kind).toBeDisabled();
  expect(kind).toHaveAccessibleDescription(FROM_F01);
  // A type holds no size (ADR 0015): the window takes it from the presets.
  expect(infobox().getByRole("textbox", { name: "Breite" })).not.toHaveAttribute("readonly");
  await typeLength("Breite", "0.6");

  move(plan, 1.2, 0);
  await waitFor(() => expect(previewSpan(plan)).toEqual([0.9, 1.5]));
  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  expect(await created(backend)).toMatchObject({ width: 0.6, centerDistance: 1.2 });
  expect(await valuesOf(backend, "window-001")).toMatchObject({
    typeRef: "window-type-001",
    "frame.depth": 0.09,
  });
});

test("the type of the presets is chosen in the infobox; „Kein Typ“ makes the values of the presets changeable again", async () => {
  const backend = musterhausBackend({ window: { "frame.depth": 0.05 } });
  await openTool(backend, "Fenster");
  const depth = () => infobox().getByRole("textbox", { name: "Rahmentiefe" });
  await infobox().findByRole("textbox", { name: "Rahmentiefe" });
  expect(depth()).toHaveValue("0.05");

  const choose = async (name: string) => {
    fireEvent.click(infobox().getByRole("button", { name: "Typ mit Vorschau wählen" }));
    const list = await screen.findByRole("listbox", { name: "Typ" });
    fireEvent.click(within(list).getByRole("option", { name }));
  };
  await choose("F01 Holz-Metall");
  await waitFor(() => expect(depth()).toHaveValue("0.09"));
  expect(depth()).toHaveAttribute("readonly");

  await choose("Kein Typ");
  await waitFor(() => expect(depth()).toHaveValue("0.05"));
  expect(depth()).not.toHaveAttribute("readonly");
});

test("the preview of a door takes the values of the type: a sliding one runs as far as the type overlaps, to the side of the click", async () => {
  const backend = musterhausBackend({ door: { typeRef: "door-type-001" } });
  const plan = await openTool(backend, "Tür");
  const overlap = await infobox().findByRole("textbox", { name: "Überdeckung" });
  expect(overlap).toHaveValue("0.15");
  expect(overlap).toHaveAccessibleDescription(FROM_T01);

  click(plan, 2, 0);
  move(plan, 2.2, 0.6);

  await waitFor(() => {
    const [shaft] = (viewportContent(plan)?.preview ?? []).filter(({ kind }) => kind === "line");
    // The width of 1 m and the overlap of 0.15 m from the middle at 2 m to the end of the wall.
    expect(shaft).toMatchObject({ kind: "line", end: { x: expect.closeTo(3.15, 6) } });
  });
  click(plan, 2.2, 0.6);
  await created(backend);
  expect(await valuesOf(backend, "door-001")).toMatchObject({
    doorKind: "sliding",
    overlap: 0.15,
    slideTo: "right",
  });
});

test("a door clicked before the types are loaded takes the values of its type too: a sliding one runs to the side of the click", async () => {
  const backend = musterhausBackend({ door: { typeRef: "door-type-001" } });
  const release = holdAttributes(backend);
  const create = vi.spyOn(backend, "createDoor");
  const plan = await openTool(backend, "Tür");
  // The presets are there with the first hint that names a size.
  move(plan, 2, 0);
  await screen.findByText(/^Tür 1\.00 × 2\.10 m/);

  click(plan, 2, 0);
  click(plan, 2.2, 0.6);
  release();

  await created(backend);
  expect(create.mock.calls[0][0].parameters).toContainEqual({ key: "doorKind", value: "sliding" });
  expect(await valuesOf(backend, "door-001")).toMatchObject({
    doorKind: "sliding",
    overlap: 0.15,
    slideTo: "right",
  });
});

test("a window clicked before the types are loaded takes the values of its type too", async () => {
  const backend = musterhausBackend({
    window: { typeRef: "window-type-001", "frame.depth": 0.05 },
  });
  const release = holdAttributes(backend);
  const create = vi.spyOn(backend, "createWindow");
  const plan = await openTool(backend, "Fenster");
  move(plan, 1.2, 0);
  await screen.findByText(/^Fenster 1\.00 × 1\.25 m/);

  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  release();

  await created(backend);
  const { parameters } = create.mock.calls[0][0];
  expect(parameters).toContainEqual({ key: "frame.depth", value: 0.09 });
  expect(parameters).toContainEqual({ key: "frame.width", value: 0.1 });
});

test("a corner window clicked before the types are loaded has its mullion as wide as the frame of the type", async () => {
  const backend = musterhausBackend({ window: { typeRef: "window-type-001", width: 0.8 } });
  const release = holdAttributes(backend);
  const plan = await openTool(backend, "Fenster");
  fireEvent.click(infobox().getByRole("button", { name: "Eckfenster" }));
  fireEvent.change(await infobox().findByRole("combobox", { name: "Teilung zweiter Schenkel" }), {
    target: { value: "mullion" },
  });
  move(plan, 3.7, 0);
  await screen.findByText(/^Eckfenster 0\.80 \+ 1\.00/);

  click(plan, 3.7, 0);
  click(plan, 3.5, -0.6);
  release();

  await created(backend);
  expect((await valuesOf(backend, "window-001"))["corner.division.mullions"]).toEqual([
    expect.arrayContaining([{ key: "width", value: 0.1 }]),
  ]);
});

test("„Oberkante fest“ keeps the next window where it is; a new head height moves it, and the tool blocks only what it overlaps then", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createWindow");
  const plan = await openTool(backend, "Fenster");
  await infobox().findByRole("textbox", { name: "Breite" });
  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  expect(await created(backend)).toMatchObject({ bottom: 0.9, top: 2.15 });

  fireEvent.change(infobox().getByRole("combobox", { name: "Anker der Höhe" }), {
    target: { value: "top" },
  });
  expect(await infobox().findByRole("textbox", { name: "Sturzhöhe" })).toHaveValue("2.15");
  move(plan, 1.2, 0);
  expect(await screen.findByText(/Hier nicht: das Fenster würde die Öffnung window-001/)).toBeVisible();

  await typeLength("Höhe", "0.5");
  await typeLength("Sturzhöhe", "0.8");
  move(plan, 1.2, 0);
  await waitFor(() => expect(screen.queryByText(/Hier nicht/)).toBeNull());
  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  await waitFor(() => expect(create).toHaveBeenCalledTimes(2));
  const state = await backend.projectState();
  const openings = state.status === "ok" ? state.data.scenes[0].openings : [];
  expect(openings?.find(({ entityId }) => entityId === "window-002")).toMatchObject({
    bottom: 0.3,
    top: 0.8,
  });
});

test("a corner window shows its width once and keeps its corner with a type, the mullion as wide as the frame of the type", async () => {
  const backend = musterhausBackend({ window: { typeRef: "window-type-001", width: 0.8 } });
  const plan = await openTool(backend, "Fenster");
  fireEvent.click(infobox().getByRole("button", { name: "Eckfenster" }));

  expect(await infobox().findByRole("textbox", { name: "Breite" })).toHaveValue("0.80");
  expect(infobox().queryByRole("textbox", { name: "Breite Schenkel Wand" })).toBeNull();
  fireEvent.change(infobox().getByRole("combobox", { name: "Teilung zweiter Schenkel" }), {
    target: { value: "mullion" },
  });
  move(plan, 3.7, 0);
  await waitFor(() => expect(previewSpan(plan)).toEqual([3.2, 4]));
  click(plan, 3.7, 0);
  click(plan, 3.5, -0.6);

  expect(await created(backend)).toMatchObject({
    width: 0.8,
    centerDistance: 3.6,
    corner: { partnerId: "wall-002", legWidth: 1 },
  });
  expect((await valuesOf(backend, "window-001"))["corner.division.mullions"]).toEqual([
    expect.arrayContaining([
      { key: "position", value: 0.49 },
      { key: "width", value: 0.1 },
    ]),
  ]);
});

test("the method „Fenster“ sets a plain window, also with a corner in the presets, as the preview shows it", async () => {
  const backend = musterhausBackend({ window: { corner: true, "corner.legWidth": 0.7 } });
  const plan = await openTool(backend, "Fenster");
  await infobox().findByRole("textbox", { name: "Breite" });
  expect(infobox().queryByRole("textbox", { name: "Breite Schenkel Partnerwand" })).toBeNull();

  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);

  expect((await created(backend)).corner).toBeUndefined();
});

test("a type of the presets the project lacks leaves the values changeable, and the window carries them with the core's notice", async () => {
  const backend = musterhausBackend({
    window: { typeRef: "window-type-099", "frame.depth": 0.05 },
  });
  const plan = await openTool(backend, "Fenster");
  const depth = await infobox().findByRole("textbox", { name: "Rahmentiefe" });
  expect(depth).toHaveValue("0.05");
  expect(depth).not.toHaveAttribute("readonly");

  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);

  expect(
    await screen.findByText(
      "Den Typ „window-type-099“ der Voreinstellung gibt es im Projekt nicht; das Fenster trägt seine Werte selbst.",
    ),
  ).toBeInTheDocument();
  expect(await valuesOf(backend, "window-001")).toMatchObject({ typeRef: null, "frame.depth": 0.05 });
});

// Like `tool_preset_components.rs` of the core (#551).
test.each([
  ["window", "frame", "window-type-099", "das Fenster", "„Baustoff Rahmen“ des Fensters"],
  ["door", "leaf", "door-type-099", "die Tür", "„Baustoff Türblatt“ der Tür"],
] as const)(
  "a new %s replaces the Building Material of a part, the Layer and the type of the presets the project lacks",
  async (tool, part, typeRef, subject, material) => {
    const backend = musterhausBackend();
    await openTool(backend, "Fenster");
    const place = {
      hostRef: "wall-001",
      distance: 2,
      anchor: "center" as const,
      parameters: [
        { key: "width", value: 1.1 },
        { key: `${part}.materialRef`, value: "material-099" },
        { key: "layerRef", value: "layer-099" },
        { key: "typeRef", value: typeRef },
        { key: "renovationStatus", value: "demolish" },
      ],
    };

    const result =
      tool === "window"
        ? await backend.createWindow({ ...place, exteriorSide: "left" })
        : await backend.createDoor({ ...place, hingeSide: "left", swingSide: "left" });

    expect(result.status === "ok" && result.data.notice).toBe(
      `Den Baustoff „material-099“ der Voreinstellung gibt es im Projekt nicht; ${material} bleibt leer. ` +
        `Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht; ${subject} liegt auf „Wand“. ` +
        `Den Typ „${typeRef}“ der Voreinstellung gibt es im Projekt nicht; ${subject} trägt seine Werte selbst.`,
    );
    expect(await valuesOf(backend, `${tool}-001`)).toMatchObject({
      width: 1.1,
      [`${part}.materialRef`]: null,
      layerRef: "layer-001",
      typeRef: null,
      renovationStatus: "demolish",
    });
  },
);

test("the leaf of a door with the wraparound frame of its type opens from the face of the wall", async () => {
  const backend = musterhausBackend({ door: { typeRef: "door-type-002" } });
  const plan = await openTool(backend, "Tür");
  await infobox().findByRole("textbox", { name: "Breite" });

  click(plan, 1.2, 0);
  move(plan, 1, 0.6);

  await waitFor(() => {
    const [leaf] = (viewportContent(plan)?.preview ?? []).filter(({ kind }) => kind === "line");
    // The hinge 1 cm and the frame of 7 cm from the edge at 0.7 m, on the left face of the wall.
    expect(leaf).toMatchObject({
      start: { x: expect.closeTo(0.78, 6), y: expect.closeTo(0.12, 6) },
    });
  });
});

test("while „Fenster“ is on, the infobox shows only the next window, not a selected one besides", async () => {
  const backend = musterhausBackend();
  const plan = await openTool(backend, "Fenster");
  await infobox().findByRole("textbox", { name: "Breite" });
  click(plan, 1.2, 0);
  click(plan, 1.2, 0.6);
  await created(backend);
  fireEvent.click(await screen.findByRole("button", { name: "Fenster Süd" }));
  expect(await findToolButton("Fenster")).toHaveAttribute("aria-pressed", "true");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toContain("window-001"));

  await waitFor(() => expect(infobox().getAllByRole("textbox", { name: "Breite" })).toHaveLength(1));
  await typeLength("Breite", "1.5");
  await waitFor(async () => {
    const presets = await backend.toolPresets("window");
    expect(presets.status === "ok" ? presets.data : []).toContainEqual({ key: "width", value: 1.5 });
  });
  expect((await created(backend)).width).toBe(1);
});
