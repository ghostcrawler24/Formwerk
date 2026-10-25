import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { computedColours, contrastRatio } from "./computedColours";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// The palette „Segment“ of the Polywand (#202): from the first point on, the kind of the next
// piece, „Gerade“ or „Bogen: tangential“, which goes on from the last piece without a kink.

const FOLDER = "C:\\Projekte\\Musterhaus";

// Its Storey has no walls, so the plan
// shows the project origin in its middle at 50 px per metre: the point (x, y) lies at
// (400 + 50·x, 300 − 50·y) px.

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the empty project Musterhaus. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the wall tool on. */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  await waitFor(() => expect(hint()).toContain("Dicke"));
  return plan;
}

/**
 * Clicks the point (x, y) of `plan` as the user does: the pointer moves there, presses and
 * releases, and the browser sends the click.
 */
function userClick(plan: HTMLElement, x: number, y: number): void {
  const pointer = { ...clientPoint(plan, { x, y }), pointerId: 1, button: 0 };
  fireEvent.pointerMove(plan, pointer);
  fireEvent.pointerDown(plan, { ...pointer, buttons: 1 });
  fireEvent.pointerUp(plan, pointer);
  fireEvent.click(plan, pointer);
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }), pointerId: 1 });
}

/** Chooses the method `label` in the infobox field „Methode“. */
async function chooseMethod(label: string): Promise<void> {
  const field = await within(
    within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" }),
  ).findByRole("combobox", { name: "Methode" });
  const option = within(field).getByRole("option", { name: label });
  fireEvent.change(field, { target: { value: (option as HTMLOptionElement).value } });
}

/** The palette „Segment“, `null` while it is not there. */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Segment" });
}

/** The entry `name` of the palette „Segment“. */
function entry(name: string): HTMLElement {
  return within(palette() ?? document.body).getByRole("button", { name });
}

/** The hint text and the other fields of the status bar. */
function hint(): string {
  return screen.getByRole("contentinfo").textContent ?? "";
}

/** The lines and arcs of the preview of `plan`. */
function lines(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
}

/** The labels at the pointer among the preview of `plan`. */
function labels(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? []).flatMap((shape) =>
    shape.kind === "label" ? [shape.text] : [],
  );
}

/** The straight line from `start` to `end` of the preview. */
function line(start: [number, number], end: [number, number]) {
  return { kind: "line", start: { x: start[0], y: start[1] }, end: { x: end[0], y: end[1] } };
}

/** The arc from `start` to `end` with the arc angle `arcAngle`, as the preview shows it. */
function arc(start: [number, number], end: [number, number], arcAngle: number) {
  return {
    kind: "line",
    start: { x: start[0], y: start[1] },
    end: { x: end[0], y: end[1] },
    arcAngle: expect.closeTo(arcAngle, 9),
  };
}

/** The new straight wall from `start` to `end` as the wall tool sends it in a chain. */
function sentWall(start: [number, number], end: [number, number]) {
  return {
    baseStorey: "storey-ground",
    start: [expect.closeTo(start[0], 9), expect.closeTo(start[1], 9)],
    end: [expect.closeTo(end[0], 9), expect.closeTo(end[1], 9)],
    parameters: expect.not.arrayContaining([expect.objectContaining({ key: "arcAngle" })]),
    connections: { start: [], end: [] },
  };
}

/** The new arc wall from `start` to `end` with `arcAngle` as the wall tool sends it in a chain. */
function sentArc(start: [number, number], end: [number, number], arcAngle: number) {
  return {
    baseStorey: "storey-ground",
    start: [expect.closeTo(start[0], 9), expect.closeTo(start[1], 9)],
    end: [expect.closeTo(end[0], 9), expect.closeTo(end[1], 9)],
    parameters: expect.arrayContaining([
      { key: "thickness", value: 0.24 },
      { key: "arcAngle", value: expect.closeTo(arcAngle, 9) },
    ]),
    connections: { start: [], end: [] },
  };
}

test("the palette „Segment“ shows with „Polywand“ only, from the first point to the end of the chain, with „Gerade“ pressed", async () => {
  const plan = await openWallTool(musterhausBackend());

  // „Einzeln“, the rectangles and the arc methods: no palette, not even after the first point.
  for (const method of ["Einzeln", "Rechteck", "Gedrehtes Rechteck", "Bogen: drei Punkte"]) {
    await chooseMethod(method);
    userClick(plan, 0, 0);
    expect(palette()).toBeNull();
    fireEvent.keyDown(document.body, { key: "Escape" });
  }

  await chooseMethod("Polywand");
  move(plan, 1, 1);
  expect(palette()).toBeNull();
  userClick(plan, 0, 0);
  expect(
    within(palette() as HTMLElement)
      .getAllByRole("button")
      .map((button) => [button.getAttribute("aria-label"), button.getAttribute("aria-pressed")]),
  ).toEqual([
    ["Gerade", "true"],
    ["Bogen: tangential", "false"],
    ["Bogen: drei Punkte", "false"],
    ["Bogen: Mitte und Radius", "false"],
  ]);
  // It stays where the first point was, as the pointer moves on.
  const { left, top } = (palette() as HTMLElement).style;
  move(plan, 3, -2);
  expect((palette() as HTMLElement).style.left).toBe(left);
  expect((palette() as HTMLElement).style.top).toBe(top);
  // 12 px above and left of the point (400, 300) px; jsdom lays the palette out 0 px wide.
  expect(left).toBe("388px");
  expect(top).toBe("288px");

  userClick(plan, 4, 0);
  expect(palette()).not.toBeNull();
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(palette()).toBeNull();
});

test("the palette „Segment“ stays within the plan: near its left edge it stands right of the first point, near its top below it (US 23)", async () => {
  // A palette wide and high enough to have no room left of points near the edge (jsdom measures
  // nothing; in the app the palette of four symbols is narrower).
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains("segment-palette") ? 490 : 0;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains("segment-palette") ? 30 : 0;
  });
  const plan = await openWallTool(musterhausBackend());
  await chooseMethod("Polywand");
  const place = () => {
    const { left, top } = (palette() as HTMLElement).style;
    return [parseFloat(left), parseFloat(top)];
  };

  // Far from the edges: above and left of the point (600, 300) px, as before.
  userClick(plan, 4, 0);
  expect(place()).toEqual([600 - 12 - 490, 300 - 12 - 30]);
  fireEvent.keyDown(document.body, { key: "Escape" });

  // At (50, 25) px, near the top left corner: right of and below the point, inside the plan,
  // where the next click does not land.
  userClick(plan, -7, 5.5);
  expect(place()).toEqual([50 + 12, 25 + 12]);
  fireEvent.keyDown(document.body, { key: "Escape" });

  // At (300, 300) px: no room left of it, none right of it either: at the left edge.
  userClick(plan, -2, 0);
  expect(place()).toEqual([0, 300 - 12 - 30]);
});

test("Gerade, then „Bogen: tangential“ on from it without a kink, then Gerade again sends one „Wände anlegen“ of three connected walls, the arc angle on the middle one only; one Undo Step", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: tangential"));
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-pressed", "true");
  expect(entry("Gerade")).toHaveAttribute("aria-pressed", "false");
  expect(hint()).toContain("Endpunkt des Bogens klicken;");

  // The arc goes on along +x, the direction of the straight wall, and bends to (6, 2).
  move(plan, 6, 2);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), arc([4, 0], [6, 2], -90)]);
  expect(labels(plan)).toEqual(["2.00 m · -90.0°"]);
  userClick(plan, 6, 2);
  // The Segmentart stays until it is changed.
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(entry("Gerade"));
  expect(hint()).toContain("Nächsten Punkt klicken;");
  move(plan, 6, 5);
  expect(lines(plan)).toEqual([
    line([0, 0], [4, 0]),
    arc([4, 0], [6, 2], -90),
    line([6, 2], [6, 5]),
  ]);
  userClick(plan, 6, 5);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [6, 2], -90), sentWall([6, 2], [6, 5])],
    "open",
  );
  expect(palette()).toBeNull();
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  expect(undo).toHaveAttribute("title", "Rückgängig: Wände anlegen (Strg+Z)");
  fireEvent.click(undo);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("a tangential arc after an arc goes on along the tangent at its end, and each new Polywand starts with Gerade", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: tangential"));
  userClick(plan, 6, 2);
  // At (6, 2) the arc runs along +y: on to (4, 4) another quarter circle bulging right.
  move(plan, 4, 4);
  expect(lines(plan).at(-1)).toEqual(arc([6, 2], [4, 4], -90));
  userClick(plan, 4, 4);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [6, 2], -90), sentArc([6, 2], [4, 4], -90)],
    "open",
  );

  userClick(plan, 0, -3);
  expect(entry("Gerade")).toHaveAttribute("aria-pressed", "true");
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-pressed", "false");
});

test("Backspace takes back the last piece with its Segmentart, the pieces before keep theirs", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: tangential"));
  userClick(plan, 6, 2);
  userClick(plan, 4, 4);
  fireEvent.keyDown(document.body, { key: "Backspace" });

  // The arc to (6, 2) stays an arc; the next piece is as chosen now.
  move(plan, 4, 4);
  expect(lines(plan)).toEqual([
    line([0, 0], [4, 0]),
    arc([4, 0], [6, 2], -90),
    arc([6, 2], [4, 4], -90),
  ]);
  fireEvent.click(entry("Gerade"));
  fireEvent.keyDown(document.body, { key: "Backspace" });
  move(plan, 6, 2);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 0], [6, 2])]);
  userClick(plan, 6, 2);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentWall([4, 0], [6, 2])],
    "open",
  );
});

test("Backspace on the only point empties the chain, and the new Polywand starts with Gerade", async () => {
  const plan = await openWallTool(musterhausBackend());
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  fireEvent.click(entry("Bogen: tangential"));
  fireEvent.keyDown(document.body, { key: "Backspace" });

  userClick(plan, 1, -3);
  expect(entry("Gerade")).toHaveAttribute("aria-pressed", "true");
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-pressed", "false");
});

test("after an arc a double click ends the Polywand, a click on the first point closes it and Escape drops it", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  // Ended with a double click on the end of the arc.
  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: tangential"));
  userClick(plan, 6, 2);
  userClick(plan, 6, 2);
  fireEvent.dblClick(plan, clientPoint(plan, { x: 6, y: 2 }));

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenLastCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [6, 2], -90)],
    "open",
  );
  expect(palette()).toBeNull();

  // Closed on the first point, 4 px beside it, with Gerade back from the end of the arc.
  userClick(plan, 0, -5);
  userClick(plan, 4, -5);
  fireEvent.click(entry("Bogen: tangential"));
  userClick(plan, 6, -3);
  fireEvent.click(entry("Gerade"));
  fireEvent.click(plan, clientPoint(plan, { x: 0.08, y: -4.94 }));

  await waitFor(() => expect(createWalls).toHaveBeenCalledTimes(2));
  expect(createWalls).toHaveBeenLastCalledWith(
    [sentWall([0, -5], [4, -5]), sentArc([4, -5], [6, -3], -90), sentWall([6, -3], [0, -5])],
    "closed",
  );

  // Escape drops the whole chain, arc and all.
  userClick(plan, -6, 0);
  userClick(plan, -4, 0);
  fireEvent.click(entry("Bogen: tangential"));
  userClick(plan, -2, 2);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(lines(plan)).toEqual([]);
  expect(palette()).toBeNull();
  fireEvent.keyDown(document.body, { key: "Enter" });
  expect(createWalls).toHaveBeenCalledTimes(2);
});

test("every entry of the palette „Segment“ is a symbol without visible text; its name is the Segmentart, in the order G, T, D, R (#272)", async () => {
  const plan = await openWallTool(musterhausBackend());
  await chooseMethod("Polywand");
  userClick(plan, 0, 0);

  const buttons = within(palette() as HTMLElement).getAllByRole("button");
  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Gerade",
    "Bogen: tangential",
    "Bogen: drei Punkte",
    "Bogen: Mitte und Radius",
  ]);
  for (const button of buttons) {
    const name = button.getAttribute("aria-label");
    expect(button.textContent, `${name} shows text`).toBe("");
    expect(button.querySelector("svg"), `${name} has no symbol`).not.toBeNull();
  }
});

test("an entry has its shortcut in tooltip and aria-keyshortcuts, which chooses it while the palette is open; the pressed entry stays readable", async () => {
  const plan = await openWallTool(musterhausBackend());
  await chooseMethod("Polywand");
  userClick(plan, 0, 0);

  expect(entry("Gerade")).toHaveAttribute("aria-keyshortcuts", "G");
  expect(entry("Gerade")).toHaveAttribute("title", "Gerade (G)");
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-keyshortcuts", "T");
  expect(entry("Bogen: tangential")).toHaveAttribute("title", "Bogen: tangential (T)");
  expect(entry("Bogen: drei Punkte")).toHaveAttribute("title", "Bogen: drei Punkte (D)");
  expect(entry("Bogen: Mitte und Radius")).toHaveAttribute("title", "Bogen: Mitte und Radius (R)");
  fireEvent.keyDown(document.body, { key: "t" });
  expect(entry("Bogen: tangential")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "d" });
  expect(entry("Bogen: drei Punkte")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "r" });
  expect(entry("Bogen: Mitte und Radius")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "g" });
  expect(entry("Gerade")).toHaveAttribute("aria-pressed", "true");

  // Pressed, it follows the rule of every button: white on the accent colour, at least 3:1
  // (WCAG for large text and controls).
  const { color, background } = computedColours(entry("Gerade"));
  expect(contrastRatio(color, background)).toBeGreaterThanOrEqual(3);
});

// #203: „Bogen: drei Punkte“ and „Bogen: Mitte und Radius“ as Segmentarten.

test("„Bogen: drei Punkte“ in a Polywand goes from its last point through a point on the arc to the end; the preview shows radius and arc angle at the pointer; one „Wände anlegen“", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: drei Punkte"));
  expect(hint()).toContain("Punkt auf dem Bogen klicken;");
  // Up to the point on the arc, a guide line from the start of the piece.
  move(plan, 6, 2);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 0], [6, 2])]);
  userClick(plan, 6, 2);
  expect(hint()).toContain("Endpunkt des Bogens klicken;");

  // Through (6, 2) to (8, 0): half a circle round (6, 0), bulging left.
  move(plan, 8, 0);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), arc([4, 0], [8, 0], 180)]);
  expect(labels(plan)).toEqual(["2.00 m · 180.0°"]);
  userClick(plan, 8, 0);
  fireEvent.click(entry("Gerade"));
  userClick(plan, 8, -3);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [8, 0], 180), sentWall([8, 0], [8, -3])],
    "open",
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
});

test("„Bogen: Mitte und Radius“ in a Polywand takes its radius from the last point, its end in the direction of the pointer round the centre", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.keyDown(document.body, { key: "r" });
  expect(entry("Bogen: Mitte und Radius")).toHaveAttribute("aria-pressed", "true");
  expect(hint()).toContain("Mittelpunkt klicken;");
  // Up to the centre, the radius from the start of the piece.
  move(plan, 4, 2);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 2], [4, 0])]);
  userClick(plan, 4, 2);
  expect(hint()).toContain("Endpunkt des Bogens klicken;");

  // Towards (9, 2) the arc ends on its circle at (6, 2): a quarter round (4, 2), bulging right.
  move(plan, 9, 2);
  expect(lines(plan)).toEqual([
    line([0, 0], [4, 0]),
    arc([4, 0], [6, 2], -90),
    line([4, 2], [4, 0]),
    line([4, 2], [6, 2]),
  ]);
  expect(labels(plan)).toEqual(["2.00 m · -90.0°"]);
  userClick(plan, 9, 2);

  // The next piece goes on from the end of the arc; the arc before shows no radius any more.
  fireEvent.keyDown(document.body, { key: "d" });
  expect(entry("Bogen: drei Punkte")).toHaveAttribute("aria-pressed", "true");
  move(plan, 7, 4);
  expect(lines(plan)).toEqual([
    line([0, 0], [4, 0]),
    arc([4, 0], [6, 2], -90),
    line([6, 2], [7, 4]),
  ]);
  expect(labels(plan)).not.toContain("2.00 m · -90.0°");
  fireEvent.keyDown(document.body, { key: "g" });
  userClick(plan, 6, 5);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [6, 2], -90), sentWall([6, 2], [6, 5])],
    "open",
  );
});

test("„Bogen: drei Punkte“ with its point on the arc on the line through its ends makes a straight piece", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: drei Punkte"));
  userClick(plan, 6, 0);
  move(plan, 8, 0);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 0], [8, 0])]);
  userClick(plan, 8, 0);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentWall([4, 0], [8, 0])],
    "open",
  );
});

test("Backspace takes back the points set of an arc half set, and into an arc set its end with its Segmentart", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: Mitte und Radius"));
  userClick(plan, 4, 2);
  fireEvent.keyDown(document.body, { key: "Backspace" });
  expect(hint()).toContain("Mittelpunkt klicken;");
  move(plan, 4, 3);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 3], [4, 0])]);

  // Back into the arc after its end: the centre stays, and so does its Segmentart.
  userClick(plan, 4, 2);
  userClick(plan, 6, 2);
  fireEvent.click(entry("Gerade"));
  fireEvent.keyDown(document.body, { key: "Backspace" });
  expect(entry("Bogen: Mitte und Radius")).toHaveAttribute("aria-pressed", "true");
  expect(hint()).toContain("Endpunkt des Bogens klicken;");
  // Three quarters round the other way: the arc follows the pointer, ending at (2, 2).
  move(plan, 2, 2);
  expect(lines(plan)).toEqual([
    line([0, 0], [4, 0]),
    arc([4, 0], [2, 2], 90),
    line([4, 2], [4, 0]),
    line([4, 2], [2, 2]),
  ]);
  userClick(plan, 2, 2);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [2, 2], 90)],
    "open",
  );
});

test("another Segmentart chosen in the middle of an arc drops its points set and draws the piece anew from the last point of the chain", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const plan = await openWallTool(backend);
  await chooseMethod("Polywand");

  userClick(plan, 0, 0);
  userClick(plan, 4, 0);
  fireEvent.click(entry("Bogen: Mitte und Radius"));
  userClick(plan, 4, 2);
  fireEvent.click(entry("Bogen: drei Punkte"));
  expect(hint()).toContain("Punkt auf dem Bogen klicken;");
  move(plan, 6, 2);
  expect(lines(plan)).toEqual([line([0, 0], [4, 0]), line([4, 0], [6, 2])]);
  userClick(plan, 6, 2);
  userClick(plan, 8, 0);
  fireEvent.keyDown(document.body, { key: "Enter" });

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls).toHaveBeenCalledWith(
    [sentWall([0, 0], [4, 0]), sentArc([4, 0], [8, 0], 180)],
    "open",
  );
});
