import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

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
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick around their axes. When the plan opens,
 * it shows them in its middle at 160 px per metre: the point (x, y) lies at
 * (400 + 160·(x − 2), 300 − 160·y) px.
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

/** (3.25, 0.1), on the body of wall-002, away from its ends, its middle and its reference line. */
const ON_WALL_002 = { clientX: 600, clientY: 284 };
/** (3.25, −0.51875), to the millimetre (3.25, −0.519), away from every wall. */
const TARGET = { clientX: 600, clientY: 383 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The entry `name` of the open Pet Palette. */
function paletteEntry(name: string): HTMLElement {
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  return within(palette).getByRole("button", { name });
}

/** Selects wall-002 and chooses „Versetzen“ in the Pet Palette of a click on its body. */
function startOffset(plan: HTMLElement): void {
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(paletteEntry("Versetzen"));
}

function action(label: string): Promise<HTMLElement> {
  return within(screen.getByRole("banner")).findByRole("button", { name: label });
}

test("„Versetzen“ from the Pet Palette of the body offsets the wall across its axis by as far as the pointer went across, with the wall at its new place as preview", async () => {
  const backend = musterhausBackend();
  const offsetWall = vi.spyOn(backend, "offsetWall");
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  startOffset(plan);
  expect(paletteEntry("Versetzen")).toHaveAttribute("aria-pressed", "true");
  expect(statusbar).toHaveTextContent("Neue Lage klicken oder Abstand tippen, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  // From y = 0.1 to y = −0.519: 0.619 m to the right of wall-002, which runs along +x.
  const polygon = viewportContent(plan)?.preview.find((shape) => shape.kind === "polygon");
  expect(polygon).toEqual({
    kind: "polygon",
    points: [
      { x: 2, y: expect.closeTo(-0.739, 9) },
      { x: 4, y: expect.closeTo(-0.739, 9) },
      { x: 4, y: expect.closeTo(-0.499, 9) },
      { x: 2, y: expect.closeTo(-0.499, 9) },
    ],
  });
  expect(statusbar).toHaveTextContent("-0.62 m");
  fireEvent.click(plan, TARGET);

  expect(offsetWall).toHaveBeenCalledExactlyOnceWith("wall-002", -0.619);
  expect(moveObjects).not.toHaveBeenCalled();
  await waitFor(async () =>
    expect(await action("Rückgängig")).toHaveAttribute("title", "Rückgängig: Versetzen (Strg+Z)"),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  // The mock offset the wall: its axis now runs on y = −0.619.
  const state = await backend.projectState();
  const wall = state.status === "ok" ? state.data.scenes[0].walls[1] : undefined;
  expect(wall?.axis).toEqual([
    [2, -0.619],
    [4, -0.619],
  ]);
});

test("Escape cancels without a change, and a typed distance offsets the wall that far to the side of the pointer", async () => {
  const backend = musterhausBackend();
  const offsetWall = vi.spyOn(backend, "offsetWall");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  startOffset(plan);
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(statusbar).not.toHaveTextContent("Escape bricht ab.");

  fireEvent.click(plan, ON_WALL_002);
  fireEvent.click(paletteEntry("Versetzen"));
  fireEvent.pointerMove(plan, { ...TARGET, pointerId: 1 });
  fireEvent.keyDown(plan, { key: "1" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  fireEvent.change(length, { target: { value: "0,1" } });
  fireEvent.keyDown(length, { key: "Enter" });

  // The pointer lies to the right of wall-002.
  expect(offsetWall).toHaveBeenCalledExactlyOnceWith("wall-002", -0.1);
  await waitFor(() => expect(statusbar).not.toHaveTextContent("Escape bricht ab."));
});

test("with two walls selected, „Versetzen“ is greyed out with the reason in its title", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(plan, { clientX: 240, clientY: 284 });
  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });

  fireEvent.click(plan, ON_WALL_002);

  expect(paletteEntry("Versetzen")).toHaveAttribute("aria-disabled", "true");
  expect(paletteEntry("Versetzen")).toHaveAttribute(
    "title",
    "Versetzen: Nur eine Wand auf einmal lässt sich versetzen.",
  );
});
