import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// Das Werkzeug *Fenster* (#331): der Ankerpunkt als Symbol-Knöpfe der Infobox, zwei Klicks
// über eine Wand (Lage, dann Außenseite) legen über den Mock ein Fenster an („Fenster
// anlegen“) mit den Werkzeug-Voreinstellungen des Fensters; über keiner Wand setzt es nichts.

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

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the tool *Fenster* on. */
async function openWindowTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Fenster"));
  return plan;
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
}

function click(plan: HTMLElement, x: number, y: number): void {
  move(plan, x, y);
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

/** The group „Ankerpunkt“ of the infobox. */
async function findAnchorGroup(): Promise<HTMLElement> {
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  return within(infobox).findByRole("group", { name: "Ankerpunkt" });
}

function undoCommand(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

test("the tool „Fenster“ is a symbol in the toolbar with the key N, its anchor points symbol buttons without text", async () => {
  await openWindowTool(musterhausBackend());

  const tool = await findToolButton("Fenster");
  expect(tool).toHaveTextContent("");
  expect(tool.querySelector("svg")).not.toBeNull();
  expect(tool).toHaveAttribute("title", "Fenster (N)");
  expect(tool).toHaveAttribute("aria-pressed", "true");
  const anchors = within(await findAnchorGroup()).getAllByRole("button");
  expect(anchors.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Linke Kante",
    "Mitte",
    "Rechte Kante",
  ]);
  for (const anchor of anchors) {
    expect(anchor).toHaveTextContent("");
    expect(anchor.querySelector("svg")).not.toBeNull();
  }

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "false"));
  fireEvent.keyDown(document.body, { key: "n" });
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "true"));
});

test("two clicks set a window: its place in the wall, then its exterior side; one Undo Step „Fenster anlegen“", async () => {
  const backend = musterhausBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await findAnchorGroup();

  click(plan, 1.5, 0);
  expect(createWindow).not.toHaveBeenCalled();
  expect(await screen.findByText(/auf die Außenseite der Wand klicken/)).toBeInTheDocument();
  click(plan, 1.5, -0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow).toHaveBeenCalledWith({
    hostRef: "wall-001",
    distance: 1.5,
    anchor: "center",
    exteriorSide: "right",
    parameters: expect.arrayContaining([
      { key: "width", value: 1 },
      { key: "sillHeight", value: 0.9 },
    ]),
  });
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Fenster anlegen (Strg+Z)"),
  );
});

test("after the first click on a wall without an opening the preview shows the window across the wall (#401)", async () => {
  const plan = await openWindowTool(musterhausBackend());
  await findAnchorGroup();

  click(plan, 1.5, 0);
  move(plan, 1.5, -0.6);

  // The window of 1 m with its centre at 1.5 m, across the wall of 0.24 m.
  await waitFor(() =>
    expect(viewportContent(plan)?.preview).toContainEqual({
      kind: "polygon",
      points: [
        { x: 1, y: -0.12 },
        { x: 2, y: -0.12 },
        { x: 2, y: 0.12 },
        { x: 1, y: 0.12 },
      ],
    }),
  );
});

test("with the anchor point „Linke Kante“ the window starts at the pointer", async () => {
  const backend = musterhausBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  fireEvent.click(within(await findAnchorGroup()).getByRole("button", { name: "Linke Kante" }));

  click(plan, 0.5, 0);
  click(plan, 0.5, 0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({
    distance: 0.5,
    anchor: "left",
    exteriorSide: "left",
  });
});

test("over no wall the tool sets nothing and says so", async () => {
  const backend = musterhausBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await findAnchorGroup();

  move(plan, 1.5, 2);
  expect(await screen.findByText("Fenster nur in eine Wand setzen")).toBeInTheDocument();
  click(plan, 1.5, 2);
  click(plan, 1.5, 2.5);

  expect(createWindow).not.toHaveBeenCalled();
});

test("over another window of the wall the tool sets nothing and names it", async () => {
  const backend = musterhausBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await findAnchorGroup();
  click(plan, 1.5, 0);
  click(plan, 1.5, 0.6);
  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());

  move(plan, 1.8, 0);
  expect(
    await screen.findByText("Hier nicht: das Fenster würde die Öffnung window-001 überschneiden."),
  ).toBeInTheDocument();
  click(plan, 1.8, 0);
  click(plan, 1.8, 0.6);

  expect(createWindow).toHaveBeenCalledOnce();
});

// Die Methode *Eckfenster* (#441): Klick nahe einer verknüpften Ecke wählt Ecke und Wand, der
// zweite Klick die Außenseite; an einer unverknüpften Ecke geht kein Eckfenster.

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3),
 * 0.24 m thick, their corner connected (an L) or, with `connected` false, not.
 */
function cornerBackend(connected = true): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    { entityId: "wall-002", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
  ]);
  if (connected) {
    scene.walls[0].connections = { start: [], end: [{ wallId: "wall-002", end: "start" }] };
    scene.walls[1].connections = { start: [{ wallId: "wall-001", end: "end" }], end: [] };
  }
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** The middle of the view of the L: the middle of both walls. */
const CORNER_CENTRE = { x: 2, y: 1.5 };

function cornerMove(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CORNER_CENTRE), pointerId: 1 });
}

function cornerClick(plan: HTMLElement, x: number, y: number): void {
  cornerMove(plan, x, y);
  fireEvent.click(plan, clientPoint(plan, { x, y }, CORNER_CENTRE));
}

/** The group „Methode“ of the infobox. */
async function findMethodGroup(): Promise<HTMLElement> {
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  return within(infobox).findByRole("group", { name: "Methode" });
}

/** Chooses the method `label` in the infobox. */
async function chooseMethod(label: "Fenster" | "Eckfenster"): Promise<void> {
  fireEvent.click(within(await findMethodGroup()).getByRole("button", { name: label }));
}

test("the infobox has the field „Methode“ with Fenster and Eckfenster; with Eckfenster the anchor points give way to both leg widths and the corner post", async () => {
  await openWindowTool(cornerBackend());
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });

  const method = await findMethodGroup();
  expect(
    within(method)
      .getAllByRole("button")
      .map((button) => button.getAttribute("aria-label")),
  ).toEqual(["Fenster", "Eckfenster"]);
  expect(within(method).getByRole("button", { name: "Fenster" })).toHaveAttribute("aria-pressed", "true");
  await findAnchorGroup();

  await chooseMethod("Eckfenster");

  await waitFor(() => expect(within(infobox).queryByRole("group", { name: "Ankerpunkt" })).toBeNull());
  // The own leg is as wide as the window: „Breite“ of the presets, once (#556).
  expect(await within(infobox).findByRole("textbox", { name: "Breite" })).toHaveValue("1.00");
  expect(within(infobox).getByRole("textbox", { name: "Breite Schenkel Partnerwand" })).toHaveValue("1.00");
  expect(within(infobox).getByRole("combobox", { name: "Eckpfosten" })).toHaveValue("post");
  expect(within(infobox).getByRole("combobox", { name: "Teilung zweiter Schenkel" })).toHaveValue("none");
});

test("with Eckfenster two clicks near a connected corner set a corner window: the corner and its wall, then the exterior side; one Undo Step „Fenster anlegen“", async () => {
  const backend = cornerBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await chooseMethod("Eckfenster");
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const leg = await within(infobox).findByRole("textbox", { name: "Breite Schenkel Partnerwand" });
  fireEvent.change(leg, { target: { value: "0.8" } });
  fireEvent.keyDown(leg, { key: "Enter" });
  await waitFor(() => expect(leg).toHaveValue("0.80"));

  cornerMove(plan, 3.7, 0);
  expect(await screen.findByText(/Eckfenster.*: an die Ecke klicken\./)).toBeInTheDocument();
  cornerClick(plan, 3.7, 0);
  expect(createWindow).not.toHaveBeenCalled();
  expect(await screen.findByText(/auf die Außenseite der Wand klicken/)).toBeInTheDocument();
  cornerClick(plan, 3.5, -0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow).toHaveBeenCalledWith({
    hostRef: "wall-001",
    distance: 3.5,
    anchor: "center",
    exteriorSide: "right",
    parameters: expect.arrayContaining([
      { key: "width", value: 1 },
      { key: "corner", value: true },
      { key: "corner.end", value: "end" },
      { key: "corner.legWidth", value: 0.8 },
      { key: "corner.post", value: true },
    ]),
  });
  await waitFor(() =>
    expect(undoCommand()).toHaveAttribute("title", "Rückgängig: Fenster anlegen (Strg+Z)"),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].openings?.[0].corner).toMatchObject({
    partnerId: "wall-002",
    end: "end",
    legWidth: 0.8,
    legEnds: [
      [4, 0],
      [4, 0.8],
    ],
    postWidth: 0.1,
  });
});

test("the corner of the second wall is chosen by the wall nearer the pointer; the preview shows both legs", async () => {
  const backend = cornerBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await chooseMethod("Eckfenster");

  cornerMove(plan, 4.05, 0.4);

  await waitFor(() =>
    expect(viewportContent(plan)?.preview).toContainEqual({
      kind: "polygon",
      points: [
        { x: 4.12, y: 0 },
        { x: 4.12, y: 1 },
        { x: 3.88, y: 1 },
        { x: 3.88, y: 0 },
      ],
    }),
  );
  expect(viewportContent(plan)?.preview).toContainEqual({
    kind: "polygon",
    points: [
      { x: 3, y: -0.12 },
      { x: 4, y: -0.12 },
      { x: 4, y: 0.12 },
      { x: 3, y: 0.12 },
    ],
  });
  cornerClick(plan, 4.05, 0.4);
  cornerClick(plan, 4.6, 0.4);
  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  expect(createWindow.mock.calls[0][0]).toMatchObject({
    hostRef: "wall-002",
    distance: 0.5,
    exteriorSide: "right",
    parameters: expect.arrayContaining([{ key: "corner.end", value: "start" }]),
  });
});

test("at a corner that is not connected the tool sets no corner window and says so", async () => {
  const backend = cornerBackend(false);
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await chooseMethod("Eckfenster");

  cornerMove(plan, 3.7, 0);
  expect(await screen.findByText("Eckfenster nur an eine verknüpfte Ecke setzen")).toBeInTheDocument();
  cornerClick(plan, 3.7, 0);
  cornerClick(plan, 3.5, -0.6);

  expect(createWindow).not.toHaveBeenCalled();
});

test("the corner post, all glass and the division of the second leg go into the corner window", async () => {
  const backend = cornerBackend();
  const createWindow = vi.spyOn(backend, "createWindow");
  const plan = await openWindowTool(backend);
  await chooseMethod("Eckfenster");
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  fireEvent.change(await within(infobox).findByRole("combobox", { name: "Eckpfosten" }), {
    target: { value: "glass" },
  });
  fireEvent.change(within(infobox).getByRole("combobox", { name: "Teilung zweiter Schenkel" }), {
    target: { value: "mullion" },
  });

  cornerClick(plan, 3.7, 0);
  cornerClick(plan, 3.5, -0.6);

  await waitFor(() => expect(createWindow).toHaveBeenCalledOnce());
  const parameters = createWindow.mock.calls[0][0].parameters;
  expect(parameters).toContainEqual({ key: "corner.post", value: false });
  expect(parameters).toContainEqual({ key: "corner.division", value: true });
  expect(parameters).toContainEqual({
    key: "corner.division.mullions",
    value: [
      [
        { key: "position", value: 0.49 },
        { key: "width", value: 0.07 },
      ],
    ],
  });
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.scenes[0].openings?.[0].corner?.postWidth).toBeUndefined();
});
