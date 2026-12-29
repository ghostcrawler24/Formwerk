import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

/*
 * Temporäre Hilfslinien (#123): verweilt der Zeiger 500 ms auf einem Fangpunkt, merkt sich
 * die Spur den Punkt (höchstens zwei); von ihm, vom Benutzerursprung und von der überfahrenen
 * Wand gehen Spurlinien aus, die im Fangradius fangen. Escape, Abschluss eines Werkzeugs und
 * Alt räumen sie weg.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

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
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(plan, clientPoint(plan, { x: -2, y: 3 }));
  fireEvent.click(plan, clientPoint(plan, { x: -2, y: 5 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(2));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  return plan;
}

/** Moves the pointer to `point` and lets it rest there for `ms` milliseconds. */
function dwell(plan: HTMLElement, point: Metres, ms = 500): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, point), pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function move(plan: HTMLElement, point: Metres, alt = false): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, point), pointerId: 1, altKey: alt });
}

/** The guide lines (Hilfslinien) of the preview of `plan`. */
function guides(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "guideLine");
}

function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** The kept points of `plan`, which each show a ring over it. */
function keptMarks(plan: HTMLElement): readonly Metres[] {
  const points = viewportContent(plan)?.keptPoints ?? [];
  expect(plan.querySelectorAll(".viewport-kept-point")).toHaveLength(points.length);
  return points;
}

/** Near the end (4, 0) of wall-001, beyond the wall: it snaps onto the end. */
const NEAR_END = { x: 4.04, y: 0.04 };
/** Near the start (−2, 3) of wall-002, below the wall. */
const NEAR_TOP = { x: -1.98, y: 2.98 };
/** Near the start (0, 0) of wall-001, beyond the wall. */
const NEAR_START = { x: -0.02, y: -0.02 };

test("after 500 ms on a wall end, the pointer beside it at the same height snaps onto the horizontal track line, shown as a guide line", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, { x: 6, y: -3 }));

  dwell(plan, NEAR_END);
  // 1 m right of the end and 5 px above its height.
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 5, y: 0 },
      direction: { x: 1, y: 0 },
      text: "0° von Endpunkt",
    },
  ]);

  fireEvent.click(plan, clientPoint(plan, { x: 5, y: 0.1 }));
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

test("a kept point shows a mark until Escape clears it, wherever the pointer goes; the third pushes out the mark of the first (#573)", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END, 400);
  expect(keptMarks(plan)).toEqual([]);
  dwell(plan, NEAR_END, 100);
  expect(keptMarks(plan)).toEqual([{ x: 4, y: 0 }]);

  move(plan, { x: 1, y: -3 });
  fireEvent.pointerLeave(plan, { pointerId: 1 });
  expect(keptMarks(plan)).toEqual([{ x: 4, y: 0 }]);

  dwell(plan, NEAR_TOP);
  dwell(plan, NEAR_START);
  expect(keptMarks(plan)).toEqual([
    { x: -2, y: 3 },
    { x: 0, y: 0 },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(keptMarks(plan)).toEqual([]);
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true");
});

test("with „Anpassen“ on, the kept point shows its mark: the first Escape clears it and „Anpassen“ goes on, the second cancels (#573)", async () => {
  const plan = await openPlan();
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(toolButton("Auswahl"));
  // The body of wall-001.
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.05 }));
  fireEvent.click(topbar().getByRole("button", { name: "Anpassen" }));
  expect(statusbar).toHaveTextContent("Ziel-Wand klicken, Escape bricht ab.");

  dwell(plan, NEAR_TOP);
  expect(keptMarks(plan)).toEqual([{ x: -2, y: 3 }]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(keptMarks(plan)).toEqual([]);
  expect(statusbar).toHaveTextContent("Ziel-Wand klicken, Escape bricht ab.");

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Ziel-Wand klicken");
});

test("under 500 ms on a wall end, no point is kept and no track line snaps", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END, 400);
  move(plan, { x: 5, y: 1 });
  act(() => {
    vi.advanceTimersByTime(500);
  });
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([]);
  expect(markers(plan)).toEqual([]);
});

test("the pointer that leaves the plan does not rest on its snap point: away for 500 ms, it keeps no point (#451)", async () => {
  const plan = await openPlan();

  // Under 500 ms on the end, then away from the plan, e.g. over the Pet Palette, for longer.
  dwell(plan, NEAR_END, 400);
  fireEvent.pointerLeave(plan, { pointerId: 1 });
  act(() => {
    vi.advanceTimersByTime(500);
  });
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([]);
  expect(markers(plan)).toEqual([]);
});

test("near the crossing of the track lines of two kept points, the point snaps into the crossing", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  dwell(plan, NEAR_TOP);
  // (4.1, 3.1): near where 90° from (4, 0) and 0° from (−2, 3) cross.
  move(plan, { x: 4.1, y: 3.1 });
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
  move(plan, { x: 4.1, y: 2 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 4, y: 2 },
      direction: { x: 0, y: 1 },
      text: "90° von Endpunkt",
    },
  ]);

  dwell(plan, NEAR_START);
  move(plan, { x: 4.1, y: 2 });
  expect(guides(plan)).toEqual([]);
  // The track lines of the other two still snap.
  move(plan, { x: 0.1, y: 2.5 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 0, y: 2.5 },
      direction: { x: 0, y: 1 },
      text: "90° von Endpunkt",
    },
  ]);
  move(plan, { x: 2, y: 2.96 });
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
  move(plan, { x: 1, y: 0.06 });
  move(plan, { x: 6, y: 0.1 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 6, y: 0 },
      direction: { x: 1, y: 0 },
      text: "Verlängerung",
    },
  ]);
  move(plan, { x: 4.1, y: 2 });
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
  fireEvent.click(plan, clientPoint(plan, { x: 6, y: -3 }));

  dwell(plan, NEAR_END);
  fireEvent.click(snapButton("Benutzerursprung setzen"));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(snapButton("Benutzerursprung setzen")).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toHaveLength(1);

  // The kept point goes; the first point of the wall stays.
  fireEvent.keyDown(document.body, { key: "Escape" });
  move(plan, { x: 5, y: 0.1 });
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
  fireEvent.click(plan, clientPoint(plan, { x: 6, y: -3 }));
  const lines = () =>
    (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "line");

  dwell(plan, NEAR_END);
  expect(lines()).toHaveLength(1);
  fireEvent.keyDown(document.body, { key: "Escape" });

  expect(lines()).toEqual([]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Messen: Anfangspunkt klicken.");
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([]);
  expect(toolButton("Messen")).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
});

test("with Alt, no track line snaps", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  move(plan, { x: 5, y: 0.1 }, true);
  expect(guides(plan)).toEqual([]);
  expect(markers(plan)).toEqual([]);
});

test("a finished wall clears the kept points", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  fireEvent.click(plan, clientPoint(plan, { x: 6, y: -3 }));
  fireEvent.click(plan, clientPoint(plan, { x: 8, y: -3 }));
  vi.useRealTimers();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(3));
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([]);
});

test("switching the tab to 3D and back clears the kept points", async () => {
  const plan = await openPlan();

  dwell(plan, NEAR_END);
  move(plan, { x: 5, y: 0.1 });
  expect(guides(plan)).toEqual([expect.objectContaining({ text: "0° von Endpunkt" })]);

  vi.useRealTimers();
  fireEvent.click(topbar().getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  const again = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  move(again, { x: 5, y: 0.1 });
  expect(guides(again)).toEqual([]);
  expect(markers(again)).toEqual([]);
});

test("track lines go out from the user origin too", async () => {
  const plan = await openPlan();

  fireEvent.click(snapButton("Benutzerursprung setzen"));
  move(plan, { x: 6, y: 2 });
  fireEvent.click(plan, clientPoint(plan, { x: 6, y: 2 }));
  // (6.1, 3): beside the vertical line through (6, 2).
  move(plan, { x: 6.1, y: 3 });
  expect(guides(plan)).toEqual([
    {
      kind: "guideLine",
      point: { x: 6, y: 3 },
      direction: { x: 0, y: 1 },
      text: "90° von Benutzerursprung",
    },
  ]);
});
