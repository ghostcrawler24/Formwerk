import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// „Öffnung verschieben“ (#337): ein ausgewähltes Fenster über die Pet Palette entlang seiner
// Wand ziehen oder den Abstand tippen; mehrere gemeinsam, jedes entlang seiner Wand. Nur der
// Abstand der Mitte ändert sich; ragt es aus der Wand oder überschneidet es eine andere
// Öffnung, lehnt der Kern es ab (#352).

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the holes of window-001 (1 m) and window-002 (4 m), beside the axis of the wall. */
const ON_WINDOW_001: Metres = { x: 1, y: 0.05 };
const ON_WINDOW_002: Metres = { x: 4, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A window of wall-001 1.0 m wide with its centre `centre` metres along it. */
function opening(entityId: string, centre: number): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width: 1,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [centre - 0.5, 0],
      [centre + 0.5, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001 at 1 m and window-002 at 4 m. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [
    { ...scene, openings: [opening("window-001", 1), opening("window-002", 4)] },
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
  await findToolButton("Fenster");
  return plan;
}

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

function moveTo(plan: HTMLElement, point: Metres): void {
  fireEvent.pointerMove(plan, { ...at(plan, point), pointerId: 1 });
}

function click(plan: HTMLElement, point: Metres, keys: { shiftKey?: boolean } = {}): void {
  moveTo(plan, point);
  fireEvent.click(plan, { ...at(plan, point), ...keys });
}

/** The entries of the open Pet Palette by name, `[]` if it is closed. */
function entries(): string[] {
  const open = screen.queryByRole("toolbar", { name: "Pet Palette" });
  return open === null
    ? []
    : within(open)
        .getAllByRole("button")
        .map((entry) => entry.getAttribute("aria-label") ?? "");
}

/** The centres of the openings as the backend has them now. */
async function centres(backend: MockBackendClient): Promise<Record<string, number>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    (state.data.scenes[0].openings ?? []).map(({ entityId, centerDistance }) => [
      entityId,
      centerDistance,
    ]),
  );
}

test("on a selected window the Pet Palette offers only the actions of openings, „Entlang der Wand verschieben“ started by the click; the target click moves the centre along the wall and ignores the way across it", async () => {
  const backend = musterhausBackend();
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001"]);

  click(plan, ON_WINDOW_001);

  expect(entries()).toEqual([
    "Entlang der Wand verschieben",
    "Öffnung multiplizieren",
    "In andere Wand verschieben",
    "Links/rechts spiegeln",
    "In Wand einpassen",
    // #345
    "Als Typ speichern",
    // #647
    "Detail fördern",
  ]);
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  click(plan, { x: 1.5, y: 0.4 });

  expect(moveOpenings).toHaveBeenCalledExactlyOnceWith([
    { entityId: "window-001", centerDistance: 1.5 },
  ]);
  expect(await centres(backend)).toEqual({ "window-001": 1.5, "window-002": 4 });
  expect(entries()).toEqual([]);
});

test("two selected windows move together, each by the way along its wall, in one change", async () => {
  const backend = musterhausBackend();
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  click(plan, ON_WINDOW_002, { shiftKey: true });
  click(plan, ON_WINDOW_002);

  click(plan, { x: 4.5, y: 0.4 });

  expect(moveOpenings).toHaveBeenCalledExactlyOnceWith([
    { entityId: "window-001", centerDistance: 1.5 },
    { entityId: "window-002", centerDistance: 4.5 },
  ]);

});

test("a window moved onto the other is blocked with the kernel's message and stays", async () => {
  const backend = musterhausBackend();
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  click(plan, ON_WINDOW_001);

  click(plan, { x: 3.8, y: 0.4 });

  const answer = await moveOpenings.mock.results[0].value;
  expect(answer.status === "ok" ? answer.data.status : answer.status).toBe("blocked");
  expect(answer.status === "ok" ? answer.data.message : "").toContain(
    "Die Öffnung wurde nicht verschoben",
  );
  expect(await centres(backend)).toEqual({ "window-001": 1, "window-002": 4 });
});

test("typing a distance sets the new centre that far along the wall from the reference point; Enter moves", async () => {
  const backend = musterhausBackend();
  const moveOpenings = vi.spyOn(backend, "moveOpenings");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
  click(plan, ON_WINDOW_001);

  moveTo(plan, { x: 1.8, y: 0 });
  fireEvent.keyDown(plan, { key: "0" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  fireEvent.change(length, { target: { value: "0,5" } });
  fireEvent.keyDown(length, { key: "Enter" });

  expect(moveOpenings).toHaveBeenCalledExactlyOnceWith([
    { entityId: "window-001", centerDistance: 1.5 },
  ]);
});

test("a window moved beyond the end of its wall goes there and reaches beyond it (ADR 0018)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_002);
  click(plan, ON_WINDOW_002);

  click(plan, { x: 5.8, y: 0.3 });

  const state = await backend.projectState();
  const moved =
    state.status === "ok"
      ? state.data.scenes[0].openings?.find(({ entityId }) => entityId === "window-002")
      : undefined;
  expect(moved?.centerDistance).toBe(5.8);
  expect(moved?.protrudes).toEqual(["end"]);
});
