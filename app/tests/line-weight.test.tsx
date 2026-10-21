import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type ViewportPlanLine } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the views get 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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
  await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" });
  return plan;
}

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** Queries within the middle of the window, where the tab of the floor plan stands. */
function middle() {
  return within(screen.getByRole("main"));
}

/** The switch „Dünne Linien“ at the floor plan, beside „Alles zeigen“. */
function thinLinesSwitch(): HTMLElement {
  return middle().getByRole("button", { name: "Dünne Linien" });
}

/** The width of each line of the plan in `element` on the screen, in px. */
function linePixels(element: HTMLElement): number[] {
  const content = viewportContent(element);
  return (content?.plan?.lines ?? []).map((line) => line.width * (content?.pixelsPerMetre ?? 0));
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

test("„Dünne Linien“ draws every line of the floor plan 1 px wide, keeps the cut areas and hatches, and switches back to the pen widths", async () => {
  const backend = musterhausBackend();
  const plan = await openMusterhaus(backend);
  const called = watchBackend(backend);
  const before = viewportContent(plan)!.plan!;
  const penPixels = linePixels(plan);
  expect(penPixels.length).toBeGreaterThan(0);
  // At the zoom of the whole wall the pens are wider than 1 px.
  expect(penPixels.every((pixels) => pixels > 1.5)).toBe(true);
  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(thinLinesSwitch());

  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "true");
  const thin = linePixels(plan);
  expect(thin).toHaveLength(penPixels.length);
  for (const pixels of thin) {
    expect(pixels).toBeCloseTo(1, 9);
  }
  expect(viewportContent(plan)?.plan?.areas).toEqual(before.areas);
  const withoutWidth = ({ entityId, kind, color }: ViewportPlanLine) => ({ entityId, kind, color });
  expect(viewportContent(plan)?.plan?.lines.map(withoutWidth)).toEqual(
    before.lines.map(withoutWidth),
  );

  fireEvent.click(thinLinesSwitch());

  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "false");
  expect(viewportContent(plan)?.plan).toEqual(before);
  // Neither a Working Change nor a step of Rückgängig: the backend hears nothing.
  expect(called()).toEqual([]);
  expect(topbar().getByRole("button", { name: "Rückgängig" })).toBeDisabled();
});

test("the line weight belongs to the tab of the floor plan: it stays when going to 3D and back, and the other Storey keeps its pens", async () => {
  await openMusterhaus(musterhausBackend());
  fireEvent.click(thinLinesSwitch());

  fireEvent.click(topbar().getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  expect(middle().queryByRole("button", { name: "Dünne Linien" })).toBeNull();
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss" }));

  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "true");
  for (const pixels of linePixels(plan)) {
    expect(pixels).toBeCloseTo(1, 9);
  }

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Obergeschoss" }));
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "false");
  expect(linePixels(upper).every((pixels) => pixels > 1.5)).toBe(true);
});

test("„Dünne Linien“ stands at the floor plan beside „Alles zeigen“ as a symbol with a tooltip, no longer in the topbar", async () => {
  await openMusterhaus(musterhausBackend());

  expect(topbar().queryByRole("button", { name: "Dünne Linien" })).toBeNull();
  const showAll = middle().getByRole("button", { name: "Alles zeigen" });
  const thinLines = thinLinesSwitch();
  expect(thinLines.parentElement).toBe(showAll.parentElement);
  expect(thinLines).toHaveAttribute(
    "title",
    "Dünne Linien: alle Linien 1 px statt der Stiftbreite",
  );
  expect(thinLines).toHaveTextContent("");
  expect(thinLines.querySelector("svg")).not.toBeNull();

  fireEvent.click(thinLines);

  expect(thinLinesSwitch()).toHaveAttribute("aria-pressed", "true");
  expect(topbar().queryByRole("button", { name: "Dünne Linien" })).toBeNull();
});
