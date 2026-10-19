import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001, 12.8 m long along x,
 * 0.24 m thick, with the reference side `referenceSide`, its body from y = −0.12 to 0.12; so
 * its axis lies on y = 0 with `center`, on y = 0.12 with `left`. When the plan opens, it
 * shows the wall in its middle at 50 px per metre (80 % of 800 px for 12.8 m), the scale
 * before anyone zooms: the point (x, y) lies at (400 + 50·(x − 6.4), 300 − 50·y) px. So the
 * wall is 12 px wide on the screen.
 */
function musterhausBackend(referenceSide: "center" | "left"): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const axisY = referenceSide === "left" ? 0.12 : 0;
  project.scenes = [
    mockStoreyScene("storey-ground", [
      {
        entityId: "wall-001",
        start: { x: 0, y: axisY },
        end: { x: 12.8, y: axisY },
        measures: { referenceSide },
      },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once it listens. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** The screen position in the plan of the point (6.4, y), across the middle of the wall. */
function across(y: number): { clientX: number; clientY: number } {
  return { clientX: 400, clientY: 300 - 50 * y };
}

/** The entries of the Pet Palette a click at `at` opens; none without a palette. */
function paletteAt(plan: HTMLElement, at: { clientX: number; clientY: number }): HTMLElement[] {
  fireEvent.click(plan, at);
  const palette = screen.queryByRole("menu", { name: "Pet Palette" });
  return palette === null ? [] : within(palette).getAllByRole("menuitem");
}

/** Opens the Pet Palette with a click at `at` on the selected wall, chooses „Kante versetzen“. */
function startEdgeOffset(plan: HTMLElement, at: { clientX: number; clientY: number }): void {
  const entry = paletteAt(plan, at).find((item) => item.textContent === "Kante versetzen");
  if (entry === undefined) {
    throw new Error("the click offered no „Kante versetzen“");
  }
  fireEvent.click(entry);
}

/** The title of the action „Rückgängig“, which names the next Undo Step. */
function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

/** The plan of wall-001 with its left long edge on y = `left`, its right one on y = `right`. */
function outline(left: number, right: number) {
  const at = (x: number, y: number) => ({ x: expect.closeTo(x, 9), y: expect.closeTo(y, 9) });
  return {
    kind: "polygon",
    points: [at(0, right), at(12.8, right), at(12.8, left), at(0, left)],
  };
}

test("on a wall 12 px wide on the screen a click in the middle offers „Verschieben“ first, a click right at a long edge „Kante versetzen“", async () => {
  const plan = await openPlan(musterhausBackend("center"));
  fireEvent.click(plan, across(0));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  const labels = (entries: HTMLElement[]) => entries.map((entry) => entry.textContent);
  expect(labels(paletteAt(plan, across(0)))).toEqual(["Verschieben"]);
  fireEvent.keyDown(document.body, { key: "Escape" });
  // 4 px inside the left long edge.
  expect(labels(paletteAt(plan, across(0.04)))).toEqual(["Verschieben"]);
  fireEvent.keyDown(document.body, { key: "Escape" });

  // 1 px inside the left long edge: both, „Kante versetzen“ preselected.
  const entries = paletteAt(plan, across(0.1));
  expect(labels(entries)).toEqual(["Kante versetzen", "Verschieben"]);
  expect(entries[0]).toHaveFocus();
});

test("with the reference side `center` a click 0.2 m beside the axis sets the thickness 0.40, with the offset edge as the preview", async () => {
  const backend = musterhausBackend("center");
  const changeThickness = vi.spyOn(backend, "changeThickness");
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, across(0));

  // Escape cancels a begun „Kante versetzen“; the selection stays.
  startEdgeOffset(plan, across(0.1));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  startEdgeOffset(plan, across(0.1));
  expect(statusbar).toHaveTextContent("Neue Lage der Kante klicken, Escape bricht ab.");
  // Along the axis the pointer counts for nothing.
  fireEvent.pointerMove(plan, { ...across(0.2), clientX: 700, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([outline(0.2, -0.2)]);
  fireEvent.click(plan, across(0.2));

  expect(changeThickness).toHaveBeenCalledExactlyOnceWith("wall-001", 0.4);
  expect(moveObjects).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.preview).toEqual([]);
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Dicke ändern (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("with the reference side `left` the right long edge changes the thickness, and the left one, on the reference line, moves the wall across its axis through „Verschieben“", async () => {
  const backend = musterhausBackend("left");
  const changeThickness = vi.spyOn(backend, "changeThickness");
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  // The body lies right of the axis on y = 0.12.
  fireEvent.click(plan, across(0));

  // 1 px inside the right long edge, to 0.4 m right of the axis.
  startEdgeOffset(plan, across(-0.1));
  fireEvent.click(plan, across(-0.28));
  expect(changeThickness).toHaveBeenCalledExactlyOnceWith("wall-001", 0.4);
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Dicke ändern (Strg+Z)"));

  // 1 px inside the left long edge, which is the axis, to 1 m left of it and 2 m along it.
  startEdgeOffset(plan, across(0.1));
  fireEvent.pointerMove(plan, { ...across(1.12), clientX: 500, pointerId: 1 });
  expect(viewportContent(plan)?.preview).toEqual([outline(1.12, 0.72)]);
  fireEvent.click(plan, { ...across(1.12), clientX: 500 });

  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-001"], [0, 1]);
  expect(changeThickness).toHaveBeenCalledOnce();
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Verschieben (Strg+Z)"));
});

test("a thickness the kernel blocks shows its message as a toast", async () => {
  const backend = musterhausBackend("center");
  const plan = await openPlan(backend);
  fireEvent.click(plan, across(0));

  // The left long edge to 0.1 m right of the axis.
  startEdgeOffset(plan, across(0.1));
  fireEvent.click(plan, across(-0.1));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Dicke wurde nicht geändert: " +
      "wall wall-001 parameters.thickness must be greater than zero.",
  );
});
