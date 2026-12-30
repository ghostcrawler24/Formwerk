import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// Das Werkzeug *Tür* (#335): der Ankerpunkt wie beim Fenster, zwei Klicks über eine Wand (Lage,
// dann einer der vier Quadranten um die Tür für Bandseite und Aufschlag) legen über den Mock
// eine Tür an („Tür anlegen“) mit den Werkzeug-Voreinstellungen der Tür; die Vorschau zeigt das
// Aufschlag-Symbol des Quadranten unter dem Zeiger und der Hinweis die Drehrichtung nach DIN.
// Eine ausgewählte Tür zeigt die Drehrichtung in der Infobox, ihr Dialog das lichte Maß.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0), 0.24 m thick. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the tool *Tür* on. */
async function openDoorTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Tür"));
  return plan;
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
}

function click(plan: HTMLElement, x: number, y: number): void {
  move(plan, x, y);
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

/** The group „Ankerpunkt“ of the infobox. */
async function findAnchorGroup(): Promise<HTMLElement> {
  return within(infobox()).findByRole("group", { name: "Ankerpunkt" });
}

/** The lines of the preview of `plan`: the leaf and the arc of the swing symbol. */
function previewLines(plan: HTMLElement): Extract<PreviewShape, { kind: "line" }>[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape): shape is Extract<PreviewShape, { kind: "line" }> => shape.kind === "line",
  );
}

/** `point` rounded to the millimetre. */
function rounded({ x, y }: { x: number; y: number }) {
  return { x: Math.round(x * 1000) / 1000 + 0, y: Math.round(y * 1000) / 1000 + 0 };
}

test("the tool „Tür“ is a symbol in the toolbar with the key D, its anchor points as the window's", async () => {
  await openDoorTool(musterhausBackend());

  const tool = await findToolButton("Tür");
  expect(tool).toHaveTextContent("");
  expect(tool.querySelector("svg")).not.toBeNull();
  expect(tool).toHaveAttribute("title", "Tür (D)");
  expect(tool).toHaveAttribute("aria-pressed", "true");
  const anchors = within(await findAnchorGroup()).getAllByRole("button");
  expect(anchors.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Linke Kante",
    "Mitte",
    "Rechte Kante",
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "false"));
  fireEvent.keyDown(document.body, { key: "d" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "true"));
});

test("after the place the quadrant under the pointer shows its swing symbol and its direction after DIN", async () => {
  const plan = await openDoorTool(musterhausBackend());
  await findAnchorGroup();

  click(plan, 2, 0);
  // Towards the start of the wall on its left face: hinge at the left edge, opening to the left.
  move(plan, 1.8, 0.6);

  expect(await screen.findByText(/DIN rechts: in den Quadranten des Aufschlags klicken/)).toBeInTheDocument();
  const [leaf, arc] = previewLines(plan);
  // The standard door 1.00 m wide: its leaf 0.88 m from the inner edge of the frame at 1.56.
  expect(rounded(leaf.start)).toEqual({ x: 1.56, y: 0.05 });
  expect(rounded(leaf.end)).toEqual({ x: 1.56, y: 0.93 });
  expect(rounded(arc.start)).toEqual({ x: 1.56, y: 0.93 });
  expect(rounded(arc.end)).toEqual({ x: 2.44, y: 0.05 });
  expect(Math.abs(arc.arcAngle ?? 0)).toBe(90);

  // Towards the end of the wall on its right face: hinge at the right edge, opening right.
  move(plan, 2.3, -0.6);

  expect(await screen.findByText(/DIN rechts: in den Quadranten/)).toBeInTheDocument();
  expect(rounded(previewLines(plan)[0].end)).toEqual({ x: 2.44, y: -0.93 });

  move(plan, 2.3, 0.6);
  expect(await screen.findByText(/DIN links: in den Quadranten/)).toBeInTheDocument();
});

test("two clicks set a door: its place in the wall, then its quadrant; one Undo Step „Tür anlegen“", async () => {
  const backend = musterhausBackend();
  const createDoor = vi.spyOn(backend, "createDoor");
  const plan = await openDoorTool(backend);
  await findAnchorGroup();

  click(plan, 1.5, 0);
  expect(createDoor).not.toHaveBeenCalled();
  click(plan, 1.2, -0.6);

  await waitFor(() => expect(createDoor).toHaveBeenCalledOnce());
  expect(createDoor).toHaveBeenCalledWith({
    hostRef: "wall-001",
    distance: 1.5,
    anchor: "center",
    hingeSide: "left",
    swingSide: "right",
    parameters: expect.arrayContaining([
      { key: "width", value: 1 },
      { key: "thresholdHeight", value: 0 },
    ]),
  });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Tür anlegen (Strg+Z)"),
  );
});

test("a selected door shows its direction after DIN in the infobox and its clear size in its dialog", async () => {
  const backend = musterhausBackend();
  const plan = await openDoorTool(backend);
  await findAnchorGroup();
  click(plan, 2, 0);
  click(plan, 2.3, 0.6);
  await waitFor(async () => {
    const state = await backend.projectState();
    expect(state.status === "ok" && state.data.scenes[0].openings?.length).toBe(1);
  });
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(async () =>
    expect(await findToolButton("Tür")).toHaveAttribute("aria-pressed", "false"),
  );

  click(plan, 2, 0.05);

  const direction = await within(infobox()).findByRole("combobox", { name: "Drehrichtung" });
  expect(direction).toHaveDisplayValue("DIN links");
  expect(direction).toBeDisabled();
  fireEvent.doubleClick(plan, clientPoint(plan, { x: 2, y: 0.05 }, CENTRE));
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  const clear = await within(dialog).findByRole("textbox", { name: "Lichte Breite (m)" });
  expect(clear).toHaveValue("0.88");
  expect(clear).toHaveAttribute("readonly");
  expect(within(dialog).getByRole("combobox", { name: "Drehrichtung" })).toBeDisabled();
});

test("the door snaps to the middle of the wall like the window (#340)", async () => {
  const backend = musterhausBackend();
  const createDoor = vi.spyOn(backend, "createDoor");
  const plan = await openDoorTool(backend);
  await findAnchorGroup();

  click(plan, 2.06, 0);
  click(plan, 1.8, 0.6);

  await waitFor(() => expect(createDoor).toHaveBeenCalledOnce());
  expect(createDoor.mock.calls[0][0]).toMatchObject({ distance: 2, anchor: "center" });
});

test("with the kind Schiebetür in its presets the tool shows an arrow instead of the swing symbol and the door runs to the side of the click (#442)", async () => {
  const backend = musterhausBackend();
  await backend.saveToolPresets("door", [{ key: "doorKind", value: "sliding" }]);
  const createDoor = vi.spyOn(backend, "createDoor");
  const plan = await openDoorTool(backend);
  await findAnchorGroup();

  click(plan, 2, 0);
  // Towards the start of the wall: the leaf runs there, 1.05 m from the middle of the door.
  move(plan, 1.8, 0.6);

  await waitFor(() => expect(previewLines(plan).length).toBe(3));
  const [shaft] = previewLines(plan);
  expect(rounded(shaft.start)).toEqual({ x: 2, y: 0.22 });
  expect(rounded(shaft.end)).toEqual({ x: 0.95, y: 0.22 });
  fireEvent.click(plan, clientPoint(plan, { x: 1.8, y: 0.6 }, CENTRE));

  await waitFor(() => expect(createDoor).toHaveBeenCalledOnce());
  expect(createDoor).toHaveBeenCalledWith(
    expect.objectContaining({
      hingeSide: "left",
      swingSide: "left",
      parameters: expect.arrayContaining([{ key: "doorKind", value: "sliding" }]),
    }),
  );
  await waitFor(async () => {
    const values = await backend.objectParameters(["door-001"]);
    const value = (key: string) =>
      values.status === "ok" ? values.data.find((setting) => setting.key === key)?.value : undefined;
    expect(value("slideTo")).toBe("left");
    expect(value("doorKind")).toBe("sliding");
  });
});

test("a double door shows both leaves with their swing arcs: the active one at the hinge side, the standing one at the other jamb", async () => {
  const backend = musterhausBackend();
  await backend.saveToolPresets("door", [
    { key: "doorKind", value: "double" },
    { key: "activeLeafShare", value: 0.75 },
  ]);
  const plan = await openDoorTool(backend);
  await findAnchorGroup();

  click(plan, 2, 0);
  move(plan, 1.8, 0.6);

  // Between the jambs from 1.56 to 2.44 m: 0.66 m for the active leaf, 0.22 m for the other.
  await waitFor(() => expect(previewLines(plan)).toHaveLength(4));
  const shown = () => previewLines(plan).map(({ start, end }) => [rounded(start), rounded(end)]);
  expect(shown()).toEqual([
    [{ x: 1.56, y: 0.05 }, { x: 1.56, y: 0.71 }],
    [{ x: 1.56, y: 0.71 }, { x: 2.22, y: 0.05 }],
    [{ x: 2.44, y: 0.05 }, { x: 2.44, y: 0.27 }],
    [{ x: 2.44, y: 0.27 }, { x: 2.22, y: 0.05 }],
  ]);
  const [, active, , standing] = previewLines(plan);
  // Both open to the same side, so their arcs turn against each other.
  expect(active.arcAngle).toBe(-(standing.arcAngle ?? 0));

  // From the other quadrant the active leaf hangs at the right jamb and opens to the right.
  move(plan, 2.3, -0.6);
  await waitFor(() =>
    expect(shown().filter((_, index) => index % 2 === 0)).toEqual([
      [{ x: 2.44, y: -0.05 }, { x: 2.44, y: -0.71 }],
      [{ x: 1.56, y: -0.05 }, { x: 1.56, y: -0.27 }],
    ]),
  );
});
