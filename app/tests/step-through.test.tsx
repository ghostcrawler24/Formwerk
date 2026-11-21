import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

/*
 * Durchschalten mit Tab (#159): liegen unter dem Zeiger mehrere Bauteile, hebt Tab wie in
 * Archicad das nächste hervor, reihum; der Klick wählt das hervorgehobene.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of the walls, (2, 1.5). */
const PLAN_CENTRE = { x: 2, y: 1.5 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 0.1 overlapping it, each 4 m along x
 * and 0.24 m thick, and wall-003 on y = 3. When it opens, the plan of the Erdgeschoss shows
 * them around (2, 1.5) at about 148 px per metre: the axis of wall-001 at y ≈ 522 px, that of
 * wall-002 at y ≈ 507 px, wall-003 at y ≈ 78 px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 0.1 }, end: { x: 4, y: 0.1 } },
      { entityId: "wall-003", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/**
 * Points (in metres) in the plan: on the bodies of wall-001 and wall-002 at once, about 7 px
 * from both axes, so off the reference lines; on wall-003 alone; beside every wall.
 */
const ON_BOTH = { x: 2, y: 0.052 };
const ON_WALL_003 = { x: 2, y: 2.958 };
const BESIDE = { x: 2, y: 1.5 };

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(): Promise<HTMLElement> {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function moveTo(plan: HTMLElement, position: Metres) {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, position, PLAN_CENTRE), pointerId: 1 });
}

function tab() {
  fireEvent.keyDown(document.body, { key: "Tab" });
}

/** The walls the preview shows highlighted by stepping through: their outlines, in place. */
function stepped(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? [])
    .filter((shape): shape is Extract<PreviewShape, { kind: "outlines" }> => shape.kind === "outlines")
    .filter((shape) => shape.offset.x === 0 && shape.offset.y === 0)
    .flatMap((shape) => [...shape.entityIds]);
}

function hint(): string {
  return screen.getByRole("contentinfo").textContent ?? "";
}

test("Tab highlights the next wall under the pointer, round and round, and a click selects the one highlighted (#159)", async () => {
  const plan = await openPlan();
  moveTo(plan, ON_BOTH);
  expect(stepped(plan)).toEqual([]);

  // wall-001, the topmost, is what a click would hit; Tab goes on to the one below it.
  tab();
  expect(stepped(plan)).toEqual(["wall-002"]);
  expect(hint()).toContain("wall-002 hervorgehoben (2 von 2): Klick wählt, Tab das nächste");
  tab();
  expect(stepped(plan)).toEqual(["wall-001"]);
  expect(hint()).toContain("wall-001 hervorgehoben (1 von 2)");
  tab();
  expect(stepped(plan)).toEqual(["wall-002"]);

  fireEvent.click(plan, clientPoint(plan, ON_BOTH, PLAN_CENTRE));

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
  expect(stepped(plan)).toEqual([]);
  expect(hint()).not.toContain("hervorgehoben");
});

test("without Tab a click selects the topmost wall; with Shift it adds the highlighted one to the selection (#159)", async () => {
  const plan = await openPlan();
  moveTo(plan, ON_BOTH);
  fireEvent.click(plan, clientPoint(plan, ON_BOTH, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  tab();
  fireEvent.click(plan, { ...clientPoint(plan, ON_BOTH, PLAN_CENTRE), shiftKey: true });

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
});

test("a click on a highlighted wall that is selected selects it alone and starts no move (#159)", async () => {
  const plan = await openPlan();
  moveTo(plan, ON_BOTH);
  fireEvent.click(plan, clientPoint(plan, ON_BOTH, PLAN_CENTRE));
  tab();
  tab();
  expect(stepped(plan)).toEqual(["wall-001"]);

  fireEvent.click(plan, clientPoint(plan, ON_BOTH, PLAN_CENTRE));

  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  expect(hint()).not.toContain("Zielpunkt");
});

test("moving onto other walls ends the highlight; Tab on a single wall highlights it, beside every wall nothing (#159)", async () => {
  const plan = await openPlan();
  moveTo(plan, ON_BOTH);
  tab();
  expect(stepped(plan)).toEqual(["wall-002"]);

  moveTo(plan, ON_WALL_003);
  expect(stepped(plan)).toEqual([]);
  tab();
  expect(stepped(plan)).toEqual(["wall-003"]);
  tab();
  expect(stepped(plan)).toEqual(["wall-003"]);

  moveTo(plan, BESIDE);
  tab();
  expect(stepped(plan)).toEqual([]);
  expect(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("Escape takes back the highlight first and keeps the selection; the next Escape clears the selection (#159)", async () => {
  const plan = await openPlan();
  moveTo(plan, ON_BOTH);
  fireEvent.click(plan, clientPoint(plan, ON_BOTH, PLAN_CENTRE));
  tab();
  expect(stepped(plan)).toEqual(["wall-002"]);

  fireEvent.keyDown(document.body, { key: "Escape" });

  expect(stepped(plan)).toEqual([]);
  expect(hint()).not.toContain("hervorgehoben");
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
});

test("Tab steps through with „Auswahl“ only: with „Wand“ on it highlights nothing (#159)", async () => {
  const plan = await openPlan();
  fireEvent.click(toolButton("Wand"));
  moveTo(plan, ON_BOTH);

  tab();

  expect(stepped(plan)).toEqual([]);
});
