import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the wall, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 of 4 m on the Erdgeschoss and wall-002 on the Obergeschoss. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-002", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen and gives the plan of the Erdgeschoss. */
async function openMusterhaus(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Queries within the status bar. */
function statusbar() {
  return within(screen.getByRole("contentinfo"));
}

/** The choice „Maßstab“ in the status bar. */
function paperScale(): HTMLElement {
  return statusbar().getByRole("combobox", { name: "Maßstab" });
}

/** The width of each line of the plan in `element` in the model, in m. */
function lineWidths(element: HTMLElement): number[] {
  return (viewportContent(element)?.plan?.lines ?? []).map((line) => line.width);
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

test("the scale „Maßstab“ in the status bar is 1:100 at the start; 1:50 draws the pens half as wide in the model, the zoom changes it not, and nothing goes to the backend (#193)", async () => {
  const backend = musterhausBackend();
  const plan = await openMusterhaus(backend);
  const called = watchBackend(backend);
  expect(paperScale()).toHaveDisplayValue("1:100");
  const atHundred = lineWidths(plan);
  expect(atHundred.length).toBeGreaterThan(0);

  fireEvent.change(paperScale(), { target: { value: "50" } });

  expect(paperScale()).toHaveDisplayValue("1:50");
  const atFifty = lineWidths(plan);
  expect(atFifty).toHaveLength(atHundred.length);
  atFifty.forEach((width, index) => expect(width * 2).toBeCloseTo(atHundred[index], 9));

  // Closer: the scale stays, and so do the widths in the model, also once the plan is drawn
  // anew after the zoom.
  vi.useFakeTimers();
  fireEvent.wheel(plan, { deltaY: -300, ...clientPoint(plan, { x: 2, y: 0 }, PLAN_CENTRE) });
  vi.advanceTimersByTime(150);
  vi.useRealTimers();

  expect(paperScale()).toHaveDisplayValue("1:50");
  expect(lineWidths(plan)).toEqual(atFifty);
  // Neither a Working Change nor a step of Rückgängig: the backend hears nothing.
  expect(called()).toEqual([]);
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toBeDisabled();
});

test("the scale belongs to the tab: it stays when going to another tab and back, the other Storey keeps 1:100, and closing and opening the tab again gives 1:100 (#193)", async () => {
  await openMusterhaus(musterhausBackend());
  fireEvent.change(paperScale(), { target: { value: "200" } });

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  expect(paperScale()).toHaveDisplayValue("1:100");

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(paperScale()).toHaveDisplayValue("1:200");

  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Geschoss wechseln" })).getByRole("button", {
      name: "Erdgeschoss",
    }),
  );

  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(paperScale()).toHaveDisplayValue("1:100");
});
