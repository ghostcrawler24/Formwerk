import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The preview of `plan` without the labels at the pointer (see `live-display.test.tsx`). */
function withoutLabels(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind !== "label");
}

/**
 * The mock with the empty project Musterhaus and a second Storey: its plan shows the origin
 * in the middle at 50 px per metre, the point (x, y) at (400 + 50x, 300 − 50y) px.
 */
function emptyBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes.push(mockStoreyScene("storey-upper", []));
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** The switch „Fang“. */
function snapSwitch(): HTMLElement {
  return snapButton("Fang");
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

/** Every method of the backend called after this, in order. */
function watchBackend(backend: MockBackendClient): () => string[] {
  const names = Object.getOwnPropertyNames(MockBackendClient.prototype).filter(
    (name) => name !== "constructor",
  ) as (keyof MockBackendClient)[];
  const spies = names.map((name) => ({ name, spy: vi.spyOn(backend, name) }));
  return () =>
    spies
      .flatMap(({ name, spy }) => spy.mock.invocationCallOrder.map((order) => ({ name, order })))
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
}

/**
 * What `called` gives once no call follows any more: the parts that load anew after a change
 * ask the backend from their effects, which may still be waiting when the change shows. Turns
 * of the event loop are counted, no time.
 */
async function settled(called: () => string[]): Promise<string[]> {
  let count: number;
  do {
    count = called().length;
    await act(() => new Promise<void>((resolve) => setTimeout(resolve)));
  } while (called().length !== count);
  return called();
}

test("with „Fang“ off, a wall drawn from beside a wall end starts at the pointer to the millimetre, connected to nothing and without a snap marker; on again, it snaps as before", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "true");
  // It switches only the snap to points; Shift and Alt act on their own.
  expect(snapSwitch()).toHaveAttribute(
    "title",
    "Punktfang: Punkte rasten an Wandenden, Mitten, Schnittpunkten und Bezugslinien ein. Shift rastet die Richtung ein, Alt hebt den Punktfang auf.",
  );
  // wall-001 from (0, 0) to (4, 0).
  fireEvent.click(toolButton("Wand"));
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  const called = watchBackend(backend);
  const before = await settled(called);
  fireEvent.click(snapSwitch());
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "false");
  // Neither a Working Change nor a step of Rückgängig: the backend hears nothing.
  expect(await settled(called)).toEqual(before);

  // 6 px right of and 5 px above the end (4, 0): no marker, the point stays at the pointer.
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4.12, y: 0.1 }), pointerId: 1 });
  expect(markers(plan)).toEqual([]);
  fireEvent.click(plan, clientPoint(plan, { x: 4.12, y: 0.1 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 4, y: 3 }), pointerId: 1 });
  expect(withoutLabels(plan)).toEqual([
    { kind: "line", start: { x: 4.12, y: 0.1 }, end: { x: 4, y: 3 } },
  ]);
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 3 }));
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [4.12, 0.1],
      end: [4, 3],
      connections: { start: [], end: [] },
    }),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );

  fireEvent.click(snapSwitch());
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "true");
  // 6 px right of and 5 px above the start (0, 0) of wall-001 (the end (4, 0) now has
  // wall-002 beside it).
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0.12, y: 0.1 }), pointerId: 1 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "endpoint", point: { x: 0, y: 0 }, text: "Endpunkt" },
  ]);
  fireEvent.click(plan, clientPoint(plan, { x: 0.12, y: 0.1 }));
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 3 }));
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({
      start: [0, 0],
      end: [0, 3],
      connections: { start: [{ wallId: "wall-001", end: "start" }], end: [] },
    }),
  );
});

test("„Fang“ holds for the session across every tab: off stays off in 3D and in the plan of the other Storey", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  await openPlan(backend);
  fireEvent.click(snapSwitch());

  fireEvent.click(topbar().getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await findToolButton("Wand");
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "false");

  // Off there too: a wall from (0, 0) to (4, 0), then one from beside its end.
  fireEvent.click(toolButton("Wand"));
  fireEvent.click(upper, clientPoint(upper, { x: 0, y: 0 }));
  fireEvent.click(upper, clientPoint(upper, { x: 4, y: 0 }));
  await waitFor(() => expect(viewportContent(upper)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(upper, clientPoint(upper, { x: 4.12, y: 0.1 }));
  fireEvent.click(upper, clientPoint(upper, { x: 4, y: 3 }));
  expect(createWall).toHaveBeenLastCalledWith(
    expect.objectContaining({ start: [4.12, 0.1], connections: { start: [], end: [] } }),
  );

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(snapSwitch()).toHaveAttribute("aria-pressed", "false");
});
