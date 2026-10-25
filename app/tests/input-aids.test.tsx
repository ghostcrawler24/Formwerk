import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";

/*
 * Der Zustand der Eingabehilfen (#115): der Arbeitsbereich hält ihn gebündelt, und alle
 * Werkzeuge, die Punkte setzen, reichen ihn an die Zeichenhilfe weiter. Hier wirkt der
 * Schalter „Fang“ aus darüber bei Wand und Verschieben.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0). When the plan opens, it shows them in its middle at
 * 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px, so the
 * snap radius of 10 px is 62.5 mm.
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
const ON_WALL_002: Metres = { x: 3, y: -0.031 };
/**
 * (3.95, 0.025) on the body of wall-002, 8.9 px from its end (4, 0) and 4 px beside its
 * reference line: far enough from both for a click to start a move, not „Ecke verschieben“
 * or „Wand teilen“.
 */
const NEAR_END_OF_WALL_002: Metres = { x: 3.95, y: 0.025 };
/** (0.05, −0.025), 8.9 px from the start (0, 0) of wall-001. */
const NEAR_START_OF_WALL_001: Metres = { x: 0.05, y: -0.025 };
/**
 * (1.05, 0.025): 1 m right of {@link NEAR_START_OF_WALL_001} and 2.9° above horizontal,
 * 4 px beside the reference line of wall-001.
 */
const BESIDE_HORIZONTAL: Metres = { x: 1.05, y: 0.025 };

/** The middle of the view in {@link musterhausBackend}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 0 };

/** Where `point` lies on the screen in the plan of {@link musterhausBackend}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

/** Opens Musterhaus, switches „Fang“ off and returns the plan of the Erdgeschoss. */
async function openPlanWithoutSnap(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  fireEvent.click(snapButton("Fang"));
  expect(snapButton("Fang")).toHaveAttribute("aria-pressed", "false");
  return plan;
}

/** The snap markers and guide lines among the preview of `plan`. */
function aids(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "snapMarker" || shape.kind === "guideLine",
  );
}

test("with „Fang“ off, a wall from beside a wall end to 3° beside horizontal lies exactly under the pointer, without snap marker or guide line", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlanWithoutSnap(backend);

  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_START_OF_WALL_001), pointerId: 1 });
  expect(aids(plan)).toEqual([]);
  fireEvent.click(plan, at(plan, NEAR_START_OF_WALL_001));
  fireEvent.pointerMove(plan, { ...at(plan, BESIDE_HORIZONTAL), pointerId: 1 });
  expect(aids(plan)).toEqual([]);
  fireEvent.click(plan, at(plan, BESIDE_HORIZONTAL));

  // Sent once the presets of the wall tool are there.
  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        start: [0.05, -0.025],
        end: [1.05, 0.025],
        connections: { start: [], end: [] },
      }),
    ),
  );
});

test("with „Fang“ off, a move from beside one wall end to beside another goes exactly from pointer to pointer, without snap marker", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlanWithoutSnap(backend);
  fireEvent.click(plan, at(plan, ON_WALL_002));

  fireEvent.click(plan, at(plan, NEAR_END_OF_WALL_002));
  fireEvent.pointerMove(plan, { ...at(plan, NEAR_START_OF_WALL_001), pointerId: 1 });
  expect(aids(plan)).toEqual([]);
  fireEvent.click(plan, at(plan, NEAR_START_OF_WALL_001));

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [-3.9, -0.05]);
});
