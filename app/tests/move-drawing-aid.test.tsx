import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

/*
 * Zeichenhilfe beim Verschieben und Ecke verschieben (#107): Fang, Winkel-Einrasten,
 * Live-Anzeige und Eingabefeld am Zeiger wirken auch in den Modi von „Auswahl“.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. When the plan opens, it shows them in
 * its middle at 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y)
 * px, so one pixel is 6.25 mm and the snap radius of 10 px 62.5 mm.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** On the body of wall-002, far from its ends and 5 px beside its reference line. */
const ON_WALL_002 = { x: 3, y: -0.03125 };
/** (3, 0.1) on the body of wall-002, 16 px from its middle and its reference line: no snap. */
const REFERENCE = { x: 3, y: 0.1 };
/** (4, 0.15): 1 m to the right of {@link REFERENCE} and 2.9° above horizontal. */
const BESIDE_HORIZONTAL = { x: 4, y: 0.15 };
/** (3.9625, 0.04375) on the body of wall-002, 9.2 px from its end (4, 0). */
const NEAR_END_OF_WALL_002 = { x: 3.9625, y: 0.04375 };
/** (0.01875, −0.0125), 3.6 px from the start (0, 0) of wall-001. */
const NEAR_START_OF_WALL_001 = { x: 0.01875, y: -0.0125 };
/** (3.99375, 0), 1 px from the end (4, 0) of wall-002. */
const AT_END_OF_WALL_002 = { x: 3.99375, y: 0 };
/** (2.05, 1): 1 m above the start (2, 0) of wall-002 and 2.9° right of vertical. */
const BESIDE_VERTICAL = { x: 2.05, y: 1 };

/** Opens Musterhaus and selects wall-002; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  return plan;
}

/** The shapes of the kind `kind` among the preview of `plan`. */
function shapes(plan: HTMLElement, kind: PreviewShape["kind"]): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === kind);
}

/** The field „Länge und Winkel“ of the status bar. */
function live(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByLabelText("Länge und Winkel");
}

test("with Shift, moving 3° beside horizontal moves the wall exactly horizontally, with the guide line „0°“ and length and angle of the way", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);

  fireEvent.click(plan, clientPoint(plan, REFERENCE, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BESIDE_HORIZONTAL, PLAN_CENTRE), pointerId: 1, shiftKey: true });
  expect(shapes(plan, "line")).toEqual([
    { kind: "line", start: { x: 3, y: 0.1 }, end: { x: 4, y: 0.1 } },
  ]);
  // The click went over wall-002, whose perpendicular at its end (4, 0) the direction crosses
  // there: a track line (#123).
  expect(shapes(plan, "guideLine")).toEqual([
    { kind: "guideLine", point: { x: 4, y: 0.1 }, direction: { x: 0, y: 1 }, text: "Senkrecht" },
    { kind: "guideLine", point: { x: 4, y: 0.1 }, direction: { x: 1, y: 0 }, text: "0°" },
  ]);
  expect(shapes(plan, "label")).toEqual([
    { kind: "label", point: { x: 4, y: 0.1 }, text: "1.00 m · 0.0°" },
  ]);
  expect(live()).toHaveTextContent("1.00 m · 0.0°");

  fireEvent.click(plan, { ...clientPoint(plan, BESIDE_HORIZONTAL, PLAN_CENTRE), shiftKey: true });
  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [1, 0]);
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(live()).toHaveTextContent("");
});

test("without Shift, a move 3° beside horizontal follows the pointer freely", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);

  fireEvent.click(plan, clientPoint(plan, REFERENCE, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BESIDE_HORIZONTAL, PLAN_CENTRE), pointerId: 1 });
  // No angle snap; the pointer lies on the perpendicular at the end (4, 0) of wall-002, which
  // it went over: a track line (#123), which leaves it where it is.
  expect(shapes(plan, "guideLine")).toEqual([
    { kind: "guideLine", point: { x: 4, y: 0.15 }, direction: { x: 0, y: 1 }, text: "Senkrecht" },
  ]);
  fireEvent.click(plan, clientPoint(plan, BESIDE_HORIZONTAL, PLAN_CENTRE));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [1, 0.05]);
});

test("typing „0,3“ and Enter while moving with Shift moves the wall by 0.30 m in the snapped direction", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, clientPoint(plan, REFERENCE, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BESIDE_HORIZONTAL, PLAN_CENTRE), pointerId: 1, shiftKey: true });
  fireEvent.keyDown(plan, { key: "0" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  expect(length).toHaveValue("0");
  expect(statusbar).toHaveTextContent(
    "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld.",
  );
  fireEvent.change(length, { target: { value: "0,3" } });
  expect(shapes(plan, "line")).toEqual([
    { kind: "line", start: { x: 3, y: 0.1 }, end: { x: 3.3, y: 0.1 } },
  ]);
  expect(live()).toHaveTextContent("0.30 m · 0.0°");
  fireEvent.keyDown(length, { key: "Enter" });

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [0.3, 0]);
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
});

test("a move from a wall end to another wall end puts the end exactly there", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, clientPoint(plan, NEAR_END_OF_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, NEAR_START_OF_WALL_001, PLAN_CENTRE), pointerId: 1 });
  expect(shapes(plan, "snapMarker")).toEqual([
    { kind: "snapMarker", snap: "endpoint", point: { x: 0, y: 0 }, text: "Endpunkt" },
  ]);
  expect(shapes(plan, "line")).toEqual([
    { kind: "line", start: { x: 4, y: 0 }, end: { x: 0, y: 0 } },
  ]);
  fireEvent.click(plan, clientPoint(plan, NEAR_START_OF_WALL_001, PLAN_CENTRE));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [-4, 0]);
});

test("with Shift, „Ecke verschieben“ 3° beside vertical from the end that stays leaves the wall exactly vertical, with length and angle; without Shift the corner follows the pointer", async () => {
  const backend = musterhausBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);

  fireEvent.click(plan, clientPoint(plan, AT_END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BESIDE_VERTICAL, PLAN_CENTRE), pointerId: 1, shiftKey: true });
  expect(shapes(plan, "guideLine")).toEqual([
    { kind: "guideLine", point: { x: 2, y: 1 }, direction: { x: 0, y: 1 }, text: "90°" },
  ]);
  expect(shapes(plan, "label")).toEqual([
    { kind: "label", point: { x: 2, y: 1 }, text: "1.00 m · 90.0°" },
  ]);
  expect(live()).toHaveTextContent("1.00 m · 90.0°");
  fireEvent.click(plan, { ...clientPoint(plan, BESIDE_VERTICAL, PLAN_CENTRE), shiftKey: true });
  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-002", end: "end" },
    target: [2, 1],
    connections: [],
  });
  expect(live()).toHaveTextContent("");

  // The mock moved the end to (2, 1); its end is now at (400, 140) px.
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Ecke verschieben (Strg+Z)"),
  );
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0.99375 }, PLAN_CENTRE));
  // Beyond the snap radius of the extension of wall-002, which the click went over (#123).
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2.075, y: 1.5 }, PLAN_CENTRE), pointerId: 1 });
  expect(shapes(plan, "guideLine")).toEqual([]);
  fireEvent.click(plan, clientPoint(plan, { x: 2.075, y: 1.5 }, PLAN_CENTRE));
  expect(moveCorner).toHaveBeenLastCalledWith({
    corner: { wallId: "wall-002", end: "end" },
    target: [2.075, 1.5],
    connections: [],
  });
});

test("typing „1,5“ and Enter while moving a corner with Shift sets the new end 1.50 m from the end that stays, in the snapped direction", async () => {
  const backend = musterhausBackend();
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  fireEvent.click(plan, clientPoint(plan, AT_END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BESIDE_VERTICAL, PLAN_CENTRE), pointerId: 1, shiftKey: true });
  fireEvent.keyDown(plan, { key: "1" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  expect(statusbar).toHaveTextContent(
    "Enter setzt das neue Ende, Tab wechselt das Feld, Escape schließt das Feld.",
  );
  fireEvent.change(length, { target: { value: "1,5" } });
  expect(live()).toHaveTextContent("1.50 m · 90.0°");
  fireEvent.keyDown(length, { key: "Enter" });

  expect(moveCorner).toHaveBeenCalledExactlyOnceWith({
    corner: { wallId: "wall-002", end: "end" },
    target: [2, 1.5],
    connections: [],
  });
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
});
