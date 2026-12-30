import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { geometriesOf, heightsOf } from "./meshSupport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), connected at (2, 0), 0.24 m thick. The plan shows them
 * at 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const [first, second] = project.scenes[0].walls;
  first.connections = { start: [], end: [{ wallId: "wall-002", end: "start" }] };
  second.connections = { start: [{ wallId: "wall-001", end: "end" }], end: [] };
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** On the body of wall-002, 5 px beside its reference line. */
const ON_WALL_002 = { x: 3, y: -0.03125 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** Selects wall-002, clicks its body and chooses „Erhöhen“ in the Pet Palette. */
function startRaising(plan: HTMLElement): void {
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  chooseRaising(plan);
}

/** Clicks the body of the selected wall-002 and chooses „Erhöhen“ in the Pet Palette. */
function chooseRaising(plan: HTMLElement): void {
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  fireEvent.click(within(open).getByRole("button", { name: "Erhöhen" }));
}

/** „Erhöhen“ of `entityIds` by `difference` metres, as the UI sends it. */
function raising(entityIds: string[], difference: number) {
  return { entityIds, transformation: { kind: "raise", difference }, copies: 0 };
}

test("„Erhöhen“ from the Pet Palette on the body asks for the height difference, which may be a sum, and Enter raises the selection as the Undo Step „Erhöhen“", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  startRaising(plan);

  expect(statusbar).toHaveTextContent(
    "Höhenunterschied tippen, Enter erhöht, Escape bricht ab.",
  );
  const field = screen.getByRole("textbox", { name: "Höhenunterschied" });
  expect(field).toHaveFocus();
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  fireEvent.change(field, { target: { value: "0,5 + 0,25" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(raising(["wall-002"], 0.75));
  expect(screen.queryByRole("textbox", { name: "Höhenunterschied" })).toBeNull();
  expect(palette()).toBeNull();
  await waitFor(() =>
    expect(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Erhöhen (Strg+Z)",
    ),
  );
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  // The mock raised wall-002: its mesh starts 0.75 m up, its plan and connection stay.
  const state = await backend.projectState();
  const scene = state.status === "ok" ? state.data.scenes[0] : undefined;
  const [geometry] = await geometriesOf(backend, [scene!.meshes[1]]);
  expect(Math.min(...heightsOf(geometry))).toBe(0.75);
  expect(scene?.walls[1].axis).toEqual([
    [2, 0],
    [4, 0],
  ]);
  expect(scene?.walls[1].connections.start).toEqual([{ wallId: "wall-001", end: "end" }]);
});

test("a negative difference lowers the selection", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  startRaising(plan);

  const field = screen.getByRole("textbox", { name: "Höhenunterschied" });
  fireEvent.change(field, { target: { value: "-0,3" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(transformObjects).toHaveBeenCalledExactlyOnceWith(raising(["wall-002"], -0.3));
});

test("a difference that is no number is marked and raises nothing; 0 raises nothing and ends the mode; Escape cancels it", async () => {
  const backend = musterhausBackend();
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  startRaising(plan);

  const field = screen.getByRole("textbox", { name: "Höhenunterschied" });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(field).toHaveAttribute("aria-invalid", "true");
  fireEvent.change(field, { target: { value: "3 / 0" } });
  expect(field).toHaveAttribute("aria-invalid", "false");
  fireEvent.keyDown(field, { key: "Enter" });
  expect(field).toHaveAttribute("aria-invalid", "true");

  fireEvent.change(field, { target: { value: "0" } });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(screen.queryByRole("textbox", { name: "Höhenunterschied" })).toBeNull();
  expect(statusbar).not.toHaveTextContent("Höhenunterschied tippen");

  chooseRaising(plan);
  fireEvent.keyDown(screen.getByRole("textbox", { name: "Höhenunterschied" }), { key: "Escape" });
  expect(screen.queryByRole("textbox", { name: "Höhenunterschied" })).toBeNull();
  expect(statusbar).not.toHaveTextContent("Höhenunterschied tippen");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(transformObjects).not.toHaveBeenCalled();
});
