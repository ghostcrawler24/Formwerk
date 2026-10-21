import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

/*
 * Eingabefeld am Zeiger (#104): with the first point of a wall set, typing a digit, a minus
 * or a bracket opens a field for the length at the pointer; Tab goes to the angle, Enter
 * creates the wall like a click, Escape closes only the field.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus, empty or with wall-001 from (2, 0) to (2, 4) on the Erdgeschoss. */
function backendOf({ withWall = false }: { withWall?: boolean } = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  if (withWall) {
    project.scenes = [
      mockStoreyScene("storey-ground", [
        { entityId: "wall-001", start: { x: 2, y: 0 }, end: { x: 2, y: 4 } },
      ]),
    ];
  }
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/**
 * Opens Musterhaus and switches the wall tool on; returns the plan of the Erdgeschoss. Empty,
 * its plan shows the point (x, y) at (400 + 50·x, 300 − 50·y) px.
 */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" }));
  await waitFor(() => expect(screen.getByRole("contentinfo")).toHaveTextContent("Dicke"));
  return plan;
}

/** The field for the length at the pointer. */
function lengthField(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "Länge" });
}

/** The field for the angle at the pointer. */
function angleField(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "Winkel" });
}

/** Sets the first point at (0, 0) and moves the pointer to (2, 0), at 0°. */
function startAtOrigin(plan: HTMLElement): void {
  fireEvent.click(plan, { clientX: 400, clientY: 300 });
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 300, pointerId: 1 });
}

test("typing „3,2 + 0,3“ at 0° from (0, 0) and Enter creates the wall to (3.5, 0)", async () => {
  const backend = backendOf();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOrigin(plan);

  fireEvent.keyDown(plan, { key: "3" });
  expect(lengthField()).toHaveValue("3");
  expect(lengthField()).toHaveFocus();
  fireEvent.change(lengthField(), { target: { value: "3,2 + 0,3" } });
  fireEvent.keyDown(lengthField(), { key: "Enter" });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(
    expect.objectContaining({ start: [0, 0], end: [3.5, 0] }),
  );
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
});

/** The axis of the wall being drawn in the preview of `plan`. */
function previewLine(plan: HTMLElement) {
  return viewportContent(plan)?.preview.find((shape) => shape.kind === "line");
}

test("length 2, Tab, angle 90 shows the end point (0, 2) at once and Enter creates the wall there", async () => {
  const backend = backendOf();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOrigin(plan);

  fireEvent.keyDown(plan, { key: "2" });
  // Without an angle, the direction of the pointer: 0°.
  expect(previewLine(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } });
  fireEvent.keyDown(lengthField(), { key: "Tab" });
  expect(angleField()).toHaveFocus();
  fireEvent.change(angleField(), { target: { value: "90" } });

  expect(previewLine(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 0, y: 2 } });
  const status = within(screen.getByRole("contentinfo"));
  expect(status.getByLabelText("Länge und Winkel")).toHaveTextContent("2.00 m · 90.0°");

  fireEvent.keyDown(angleField(), { key: "Enter" });
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(expect.objectContaining({ start: [0, 0], end: [0, 2] }));
});

test("Escape in the field closes it without a wall, and the preview follows the pointer again", async () => {
  const backend = backendOf();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOrigin(plan);

  fireEvent.keyDown(plan, { key: "5" });
  expect(previewLine(plan)?.end).toEqual({ x: 5, y: 0 });
  fireEvent.keyDown(lengthField(), { key: "Escape" });

  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  // The wall hangs on at the pointer, (2, 0), and follows it to (1, 1).
  expect(previewLine(plan)?.end).toEqual({ x: 2, y: 0 });
  fireEvent.pointerMove(plan, { clientX: 450, clientY: 250, pointerId: 1 });
  expect(previewLine(plan)).toEqual({ kind: "line", start: { x: 0, y: 0 }, end: { x: 1, y: 1 } });
  expect(createWall).not.toHaveBeenCalled();
});

test("„3 +“ and Enter marks the field and creates no wall", async () => {
  const backend = backendOf();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOrigin(plan);

  fireEvent.keyDown(plan, { key: "3" });
  fireEvent.change(lengthField(), { target: { value: "3 +" } });
  expect(lengthField()).not.toHaveAttribute("aria-invalid", "true");
  fireEvent.keyDown(lengthField(), { key: "Enter" });

  expect(lengthField()).toHaveAttribute("aria-invalid", "true");
  expect(angleField()).not.toHaveAttribute("aria-invalid", "true");
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(createWall).not.toHaveBeenCalled();

  // Corrected, the mark goes.
  fireEvent.change(lengthField(), { target: { value: "3 + 1" } });
  expect(lengthField()).not.toHaveAttribute("aria-invalid", "true");
});

test("before the first point, typing opens no field for the length, only X and Y (#119)", async () => {
  const plan = await openWallTool(backendOf());
  fireEvent.pointerMove(plan, { clientX: 500, clientY: 300, pointerId: 1 });

  fireEvent.keyDown(plan, { key: "3" });

  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  expect(screen.getByRole("textbox", { name: "X" })).toHaveValue("3");
});

test("an end point typed onto a wall end snaps there like a click and connects to it", async () => {
  // wall-001 from (2, 0) to (2, 4); the plan shows it at s px per metre, (x, y) at
  // (400 + s·(x − 2), 300 − s·(y − 2)) px.
  const backend = backendOf({ withWall: true });
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  const at = (x: number, y: number) => ({
    clientX: 400 + scale * (x - 2),
    clientY: 300 - scale * (y - 2),
  });

  // From (0, 4) towards +x, away from every snap.
  fireEvent.click(plan, at(0, 4));
  fireEvent.pointerMove(plan, { ...at(0.7, 3.2), pointerId: 1 });
  fireEvent.keyDown(plan, { key: "2" });
  fireEvent.keyDown(lengthField(), { key: "Tab" });
  fireEvent.change(angleField(), { target: { value: "0" } });

  expect(viewportContent(plan)?.preview).toContainEqual(
    expect.objectContaining({ kind: "snapMarker", snap: "endpoint", point: { x: 2, y: 4 } }),
  );
  fireEvent.keyDown(angleField(), { key: "Enter" });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(
    expect.objectContaining({
      start: [0, 4],
      end: [2, 4],
      connections: { start: [], end: [{ wallId: "wall-001", end: "end" }] },
    }),
  );
});
