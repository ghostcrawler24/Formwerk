import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";

/*
 * Temporäre Hilfslinien (#123): verweilt der Zeiger 500 ms auf einem Fangpunkt, merkt sich
 * die Spur den Punkt (höchstens zwei); von ihm, vom Benutzerursprung und von der überfahrenen
 * Wand gehen Spurlinien aus, die im Fangradius fangen. Escape, Abschluss eines Werkzeugs und
 * Alt räumen sie weg.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/**
 * The mock with the empty project Musterhaus: its plan shows the origin in the middle at
 * 50 px per metre, the point (x, y) at (400 + 50·x, 300 − 50·y) px, so the snap radius of
 * 10 px is 0.2 m. It stays at that scale while walls are drawn.
 */
function emptyBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

/** The client coordinates of the project point (x, y). */
function at(x: number, y: number): { clientX: number; clientY: number } {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y };
}

function topbar() {
  return within(screen.getByRole("banner"));
}

/**
 * Opens Musterhaus and draws wall-001 from (0, 0) to (4, 0) and wall-002 from (−2, 3) to
 * (−2, 5); returns the plan with the wall tool on, without a first point, and the clock
 * faked from then on.
 */
async function openPlan(backend = emptyBackend()): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  fireEvent.click(await findToolButton("Wand"));
  fireEvent.click(plan, at(0, 0));
  fireEvent.click(plan, at(4, 0));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(plan, at(-2, 3));
  fireEvent.click(plan, at(-2, 5));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(2));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  return plan;
}

/** Moves the pointer to `point` and lets it rest there for `ms` milliseconds. */
function dwell(plan: HTMLElement, point: { clientX: number; clientY: number }, ms = 500): void {
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function move(plan: HTMLElement, point: { clientX: number; clientY: number }, alt = false): void {
  fireEvent.pointerMove(plan, { ...point, pointerId: 1, altKey: alt });
}

/** The guide lines (Hilfslinien) of the preview of `plan`. */
function guides(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "guideLine");
}

function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** Near the end (4, 0) of wall-001, beyond the wall: it snaps onto the end. */
const NEAR_END = { clientX: 602, clientY: 298 };
/** Near the start (−2, 3) of wall-002, below the wall. */
const NEAR_TOP = { clientX: 301, clientY: 151 };
/** Near the start (0, 0) of wall-001, beyond the wall. */
const NEAR_START = { clientX: 399, clientY: 301 };

test("after 500 ms on a wall end, the pointer beside it at the same height snaps onto the horizontal track line, shown as a guide line", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(6, -3));

  dwell(plan, NEAR_END);
  // 1 m right of the end and 5 px above its height.
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 5, y: 0 },
      direction: { x: 1, y: 0 },
      text: "0° von Endpunkt",
    },
  ]);

  fireEvent.click(plan, { clientX: 650, clientY: 295 });
  vi.useRealTimers();
  await waitFor(() =>
    expect(createWall).toHaveBeenLastCalledWith(
      expect.objectContaining({
        start: [6, -3],
        end: [5, 0],
        connections: { start: [], end: [] },
      }),
    ),
  );
});

test("under 500 ms on a wall end, no point is kept and no track line snaps", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END, 400);
  move(plan, { clientX: 650, clientY: 250 });
  act(() => {
    vi.advanceTimersByTime(500);
  });
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([]);
  expect(markers(plan)).toEqual([]);
});

test("near the crossing of the track lines of two kept points, the point snaps into the crossing", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  dwell(plan, NEAR_TOP);
  // (4.1, 3.1): near where 90° from (4, 0) and 0° from (−2, 3) cross.
  move(plan, { clientX: 605, clientY: 145 });
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "guideCrossing",
      point: { x: 4, y: 3 },
      text: "Schnitt zweier Spurlinien",
    },
  ]);
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 4, y: 0 },
      direction: { x: 0, y: 1 },
      text: "90° von Endpunkt",
    },
    {
      kind: "guideLine",
      point: { x: -2, y: 3 },
      direction: { x: 1, y: 0 },
      text: "0° von Endpunkt",
    },
  ]);
});

test("a third kept point pushes out the first", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  dwell(plan, NEAR_TOP);
  // (4.1, 2): beside the vertical track line of (4, 0).
  move(plan, { clientX: 605, clientY: 200 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 4, y: 2 },
      direction: { x: 0, y: 1 },
      text: "90° von Endpunkt",
    },
  ]);

  dwell(plan, NEAR_START);
  move(plan, { clientX: 605, clientY: 200 });
  expect(guides(plan)).toEqual([]);
  // The track lines of the other two still snap.
  move(plan, { clientX: 405, clientY: 175 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 0, y: 2.5 },
      direction: { x: 0, y: 1 },
      text: "90° von Endpunkt",
    },
  ]);
  move(plan, { clientX: 500, clientY: 152 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 2, y: 3 },
      direction: { x: 1, y: 0 },
      text: "0° von Endpunkt",
    },
  ]);
});

test("once the pointer went over a straight wall, its extension and the perpendiculars at its ends snap without keeping a point", async () => {
  const plan = await openPlan();

  // Over the body of wall-001, on its reference line.
  move(plan, { clientX: 450, clientY: 297 });
  move(plan, { clientX: 700, clientY: 295 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 6, y: 0 },
      direction: { x: 1, y: 0 },
      text: "Verlängerung",
    },
  ]);
  move(plan, { clientX: 605, clientY: 200 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 4, y: 2 },
      direction: { x: 0, y: 1 },
      text: "Senkrecht",
    },
  ]);
});

test("Escape first clears the kept points, then goes on in its order; „Benutzerursprung setzen“ is cancelled before", async () => {
  const plan = await openPlan();
  fireEvent.click(plan, at(6, -3));

  dwell(plan, NEAR_END);
  fireEvent.click(snapButton("Benutzerursprung setzen"));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(snapButton("Benutzerursprung setzen")).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toHaveLength(1);

  // The kept point goes; the first point of the wall stays.
  fireEvent.keyDown(document.body, { key: "Escape" });
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([]);
  const lines = () =>
    (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");
  expect(lines()).toHaveLength(1);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(lines()).toEqual([]);
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true");
});

test("Escape ends the measurement at once, also after resting on a snap point, and clears the track with it (US 141)", async () => {
  const plan = await openPlan();
  fireEvent.click(toolButton("Messen"));
  fireEvent.click(plan, at(6, -3));
  const lines = () =>
    (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");

  dwell(plan, NEAR_END);
  expect(lines()).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Escape" });

  expect(lines()).toEqual([]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Messen: Anfangspunkt klicken.");
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([]);
  expect(toolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
});

test("with Alt, no track line snaps", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  move(plan, { clientX: 650, clientY: 295 }, true);
  expect(guides(plan)).toEqual([]);
  expect(markers(plan)).toEqual([]);
});

test("a finished wall clears the kept points", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  fireEvent.click(plan, at(6, -3));
  fireEvent.click(plan, at(8, -3));
  vi.useRealTimers();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(3));
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([]);
});

test("switching the tab to 3D and back clears the kept points", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  move(plan, { clientX: 650, clientY: 295 });
  expect(guides(plan)).toEqual([expect.objectContaining({ text: "0° von Endpunkt" })]);

  vi.useRealTimers();
  fireEvent.click(topbar().getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss" }));
  const again = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  move(again, { clientX: 650, clientY: 295 });
  expect(guides(again)).toEqual([]);
  expect(markers(again)).toEqual([]);
});

test("track lines go out from the user origin too", async () => {
  const plan = await openPlan();

  fireEvent.click(snapButton("Benutzerursprung setzen"));
  move(plan, at(6, 2));
  fireEvent.click(plan, at(6, 2));
  // (6.1, 3): beside the vertical line through (6, 2).
  move(plan, { clientX: 705, clientY: 150 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 6, y: 3 },
      direction: { x: 0, y: 1 },
      text: "90° von Benutzerursprung",
    },
  ]);
});
