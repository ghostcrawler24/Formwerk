import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// „In andere Wand verschieben“ (#338): ein ausgewähltes Fenster über die Pet Palette in eine
// andere Wand ziehen; es behält ID und Werte, die neue Wand und die neue Mitte kommen aus dem
// Zielpunkt. Eine Überschneidung in der neuen Wand lehnt der Kern ab.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: between wall-001 and wall-002. */
const CENTRE: Metres = { x: 3, y: 0.75 };

const ON_WINDOW_001: Metres = { x: 1, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A window of wall-001 1.0 m wide with its centre `centre` metres along it. */
function opening(entityId: string, centre: number, hostId = "wall-001"): SceneOpening {
  const y = hostId === "wall-001" ? 0 : 1.5;
  return {
    entityId,
    hostId,
    kind: "window",
    centerDistance: centre,
    width: 1,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [centre - 0.5, y],
      [centre + 0.5, y],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/** The mock with wall-001 (0, 0) to (6, 0) with window-001 at 1 m, and wall-002 at y = 1.5 m. */
function musterhausBackend(openings = [opening("window-001", 1)]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
    { entityId: "wall-002", start: { x: 0, y: 1.5 }, end: { x: 6, y: 1.5 } },
  ]);
  project.scenes = [{ ...scene, openings }];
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

function click(plan: HTMLElement, point: Metres): void {
  const at = clientPoint(plan, point, CENTRE);
  fireEvent.pointerMove(plan, { ...at, pointerId: 1 });
  fireEvent.click(plan, at);
}

/** The open Pet Palette, `null` if it is closed. */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** The entries of the open Pet Palette by name, `[]` if it is closed. */
function entries(): string[] {
  const open = palette();
  return open === null
    ? []
    : within(open)
        .getAllByRole("button")
        .map((entry) => entry.getAttribute("aria-label") ?? "");
}

/** Selects window-001, starts „Entlang der Wand verschieben“ and chooses „In andere Wand verschieben“. */
function startRehost(plan: HTMLElement): void {
  click(plan, ON_WINDOW_001);
  click(plan, ON_WINDOW_001);
  fireEvent.click(within(palette()!).getByRole("button", { name: "In andere Wand verschieben" }));
}

/** The host and the centre of each opening as the backend has them now. */
async function placed(backend: MockBackendClient): Promise<Record<string, [string, number]>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    (state.data.scenes[0].openings ?? []).map(({ entityId, hostId, centerDistance }) => [
      entityId,
      [hostId, centerDistance],
    ]),
  );
}

test("the Pet Palette of a selected window offers „In andere Wand verschieben“ after the move along the wall; the click in another wall puts the window there at the clicked place", async () => {
  const backend = musterhausBackend();
  const rehostOpening = vi.spyOn(backend, "rehostOpening");
  const plan = await openPlan(backend);
  click(plan, ON_WINDOW_001);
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

  fireEvent.click(within(palette()!).getByRole("button", { name: "In andere Wand verschieben" }));
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "In die andere Wand klicken, Escape bricht ab.",
  );
  click(plan, { x: 3.0004, y: 1.5 });

  expect(rehostOpening).toHaveBeenCalledExactlyOnceWith({
    entityId: "window-001",
    hostRef: "wall-002",
    centerDistance: 3,
  });
  expect(await placed(backend)).toEqual({ "window-001": ["wall-002", 3] });
  expect(entries()).toEqual([]);
});

test("a click in the wall the window stands in, or beside every wall, changes nothing and the action stays on", async () => {
  const backend = musterhausBackend();
  const rehostOpening = vi.spyOn(backend, "rehostOpening");
  const plan = await openPlan(backend);
  startRehost(plan);

  click(plan, { x: 4, y: 0 });
  click(plan, { x: 3, y: 0.8 });

  expect(rehostOpening).not.toHaveBeenCalled();
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "In die andere Wand klicken, Escape bricht ab.",
  );
});

test("Escape cancels the move into another wall", async () => {
  const backend = musterhausBackend();
  const rehostOpening = vi.spyOn(backend, "rehostOpening");
  const plan = await openPlan(backend);
  startRehost(plan);

  fireEvent.keyDown(plan, { key: "Escape" });
  click(plan, { x: 3, y: 1.5 });

  expect(rehostOpening).not.toHaveBeenCalled();
  expect(await placed(backend)).toEqual({ "window-001": ["wall-001", 1] });
});

test("a window put onto another opening of the new wall is blocked with the kernel's message and stays", async () => {
  const backend = musterhausBackend([opening("window-001", 1), opening("window-002", 3, "wall-002")]);
  const rehostOpening = vi.spyOn(backend, "rehostOpening");
  const plan = await openPlan(backend);
  startRehost(plan);

  click(plan, { x: 3.4, y: 1.5 });

  const answer = await rehostOpening.mock.results[0].value;
  expect(answer.status === "ok" ? answer.data.status : answer.status).toBe("blocked");
  expect(answer.status === "ok" ? answer.data.message : "").toContain(
    "Die Öffnung wurde nicht in die andere Wand verschoben",
  );
  expect(await placed(backend)).toEqual({
    "window-001": ["wall-001", 1],
    "window-002": ["wall-002", 3],
  });
});
