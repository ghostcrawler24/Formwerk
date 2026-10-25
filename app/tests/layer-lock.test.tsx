import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, toolButton } from "./shellButtons";

/**
 * Gesperrter Layer (#171) at Seam C: the walls on a locked Layer stay in the plan, but
 * neither a click, a rectangle, Tab nor Strg+A selects them, and locking takes them out of
 * the selection; snapping at them still works, and the Spritze shows the core's message.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x, both on the
 * mock's Layer „Wand“. The plan of the Erdgeschoss shows wall-001 at y ≈ 522 px, wall-002
 * at y ≈ 78 px, about 148 px per metre around (2, 1.5).
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** Musterhaus with the presets of the wall 0.30 m thick and 3.00 m high. */
function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    toolPresets: { wall: { thickness: 0.3, height: 3 } },
  });
}

const ON_WALL_001: Metres = { x: 2, y: 0 };
const ON_WALL_002: Metres = { x: 2, y: 3 };

/** The middle of the view in {@link musterhaus}: the middle of the two walls. */
const CENTRE: Metres = { x: 2, y: 1.5 };

/** Where `point` lies on the screen in the plan of {@link musterhaus}. */
function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** *Attribute › Layer*, the switch `name` („Gesperrt“) of the Layer „Wand“ switched, OK. */
async function switchOfWand(name = "Gesperrt"): Promise<void> {
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
  const dialog = await screen.findByRole("dialog", { name: "Layer" });
  await within(dialog).findByRole("option", { name: /Wand/ });
  fireEvent.click(within(dialog).getByRole("checkbox", { name }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
}

function highlighted(plan: HTMLElement): readonly string[] {
  return viewportContent(plan)?.highlightedIds ?? [];
}

/** Drags with the primary button from `from` to `to`, as the browser reports it. */
function drag(
  plan: HTMLElement,
  from: { clientX: number; clientY: number },
  to: { clientX: number; clientY: number },
): void {
  fireEvent.pointerDown(plan, { button: 0, buttons: 1, pointerId: 1, ...from });
  fireEvent.pointerMove(plan, { buttons: 1, pointerId: 1, ...to });
  fireEvent.pointerUp(plan, { button: 0, buttons: 0, pointerId: 1, ...to });
  fireEvent.click(plan, { button: 0, ...to });
}

/** The walls Tab highlighted: their outlines in place among the preview. */
function stepped(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? [])
    .filter((shape): shape is Extract<PreviewShape, { kind: "outlines" }> => shape.kind === "outlines")
    .filter((shape) => shape.offset.x === 0 && shape.offset.y === 0)
    .flatMap((shape) => [...shape.entityIds]);
}

test("locking the layer takes its wall out of the selection, and then neither a click, a rectangle, Tab nor Strg+A selects it (#171)", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(highlighted(plan)).toEqual(["wall-001"]);

  await switchOfWand();

  await waitFor(() => expect(highlighted(plan)).toEqual([]));
  // Still shown.
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);

  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(highlighted(plan)).toEqual([]);
  drag(plan, at(plan, { x: 1.325, y: 3.255 }), at(plan, { x: 2.675, y: -0.255 }));
  expect(highlighted(plan)).toEqual([]);
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  expect(highlighted(plan)).toEqual([]);
  fireEvent.pointerMove(plan, { ...at(plan, ON_WALL_001), pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Tab" });
  expect(stepped(plan)).toEqual([]);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  expect(highlighted(plan)).toEqual([]);

  // Unlocked again, a click selects it.
  await switchOfWand();
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(highlighted(plan)).toEqual(["wall-002"]);
});

test("hiding the layer takes its wall out of the selection as well (#171)", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(plan, at(plan, ON_WALL_002));
  expect(highlighted(plan)).toEqual(["wall-002"]);

  await switchOfWand("Sichtbar");

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual([]));
  expect(highlighted(plan)).toEqual([]);
});

test("the wall tool still snaps to the end of a locked wall (#171)", async () => {
  const plan = await openPlan(musterhausBackend());
  await switchOfWand();

  fireEvent.click(await findToolButton("Wand"));
  // About 4 px beside the end (4, 0) of wall-001, at about (696, 522) px.
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.025, y: -0.019 }), pointerId: 1 });

  expect(
    (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker"),
  ).toEqual([{ kind: "snapMarker", snap: "endpoint", point: { x: 4, y: 0 }, text: "Endpunkt" }]);
});

/** The Pipette on wall-001: the Spritze gives only what is picked up (#199). */
async function pickUp(plan: HTMLElement): Promise<void> {
  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true });
  await waitFor(() => expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "true"));
  fireEvent.click(toolButton("Auswahl"));
}

test("the Spritze on a locked wall changes nothing and shows the core's message (#171)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await pickUp(plan);
  await switchOfWand();
  const before = await backend.objectParameters(["wall-001"]);

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true, ctrlKey: true });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Voreinstellung wurde nicht übertragen: Die Wand wall-001 liegt auf dem gesperrten " +
      "Layer „Wand“.",
  );
  expect(await backend.objectParameters(["wall-001"])).toEqual(before);
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toHaveAttribute("title", expect.stringContaining("Attribute ändern"));
});

test("the Spritze on a locked wall that already has the presets shows the message all the same (#171)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await pickUp(plan);
  await backend.changeObjectParameters(["wall-001"], [{ key: "thickness", value: 0.3 }]);
  // Unlocked, the Spritze gives wall-001 the presets.
  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true, ctrlKey: true });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", expect.stringContaining("Spritze")),
  );
  await switchOfWand();

  fireEvent.click(plan, { ...at(plan, ON_WALL_001), altKey: true, ctrlKey: true });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Die Voreinstellung wurde nicht übertragen: Die Wand wall-001 liegt auf dem gesperrten " +
      "Layer „Wand“.",
  );
});

test("a double click on a locked wall opens no settings, in the plan and in 3D, where a click and Strg+A select nothing either (#171)", async () => {
  const backend = musterhausBackend();
  const objectParameters = vi.spyOn(backend, "objectParameters");
  const plan = await openPlan(backend);
  await switchOfWand();

  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.dblClick(plan, at(plan, ON_WALL_001));
  expect(screen.queryByRole("dialog", { name: "Einstellungen" })).toBeNull();

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });
  // The camera looks at the middle of the walls; a click there hits wall-001.
  // Not a floor plan: the 3D view has no metres of the plan, so this is a pixel in its middle.
  const onWall = { clientX: 400, clientY: 300 };
  fireEvent.click(view, onWall);
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
  fireEvent.click(view, onWall);
  fireEvent.dblClick(view, onWall);
  expect(screen.queryByRole("dialog", { name: "Einstellungen" })).toBeNull();
  expect(objectParameters).not.toHaveBeenCalled();
});
