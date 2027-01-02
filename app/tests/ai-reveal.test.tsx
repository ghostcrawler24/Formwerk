import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiChatLine, AiOpenSet, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { VIEWPORT_SIZE } from "./viewportSize";

/*
 * Ein Klick auf einen Eintrag der KI (#522): Vorschlag, Eintrag der Zusammenfassung und
 * Referenz wählen das Bauteil aus und rücken es ins Bild, im Grundriss und in 3D; geprüft
 * über die Daten der Viewports (Ausschnitt, Kamera).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

type Point = readonly [number, number, number];

/** The middles of the walls, at half their height. */
const WALL_001: Point = [2, 0, 1.5];
const WALL_002: Point = [2, 3, 1.5];
const WALL_004: Point = [22, -20, 4.5];
const WALL_NEW: Point = [62, 0, 1.5];

/**
 * Musterhaus with wall-001, wall-002 and, far off, wall-003 in the Erdgeschoss and wall-004
 * in the Obergeschoss.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 40, y: 30 }, end: { x: 44, y: 30 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-004", start: { x: 20, y: -20 }, end: { x: 24, y: -20 }, measures: { elevation: 3 } },
    ]),
  ];
  return project;
}

/** An entry of the summary or of the open set that changes `entityIds`. */
function changes(entityIds: readonly string[], operation: "created" | "updated" | "deleted") {
  return entityIds.map((entityId) => ({ entityId, label: `Wand ${entityId}`, operation }));
}

/**
 * The open set with the entries 1 (changes wall-001), 2 (changes wall-001 and wall-002), 3
 * (deletes wall-002), 4 (creates wall-005, which only the preview has), 5 (changes wall-004)
 * and 6 (changes wall-001 and wall-004).
 */
function openSet(): AiOpenSet {
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-005", start: { x: 60, y: 0 }, end: { x: 64, y: 0 } },
  ]);
  scene.walls = scene.walls.map((wall) => ({ ...wall, proposed: "created" as const }));
  scene.meshes = scene.meshes.map((mesh) => ({ ...mesh, proposed: "created" as const }));
  const entry = (number: number, entityIds: string[], operation: "created" | "updated" | "deleted") => ({
    number,
    title: "Ändern",
    status: "open" as const,
    acceptable: true,
    dependsOn: [],
    changes: changes(entityIds, operation),
    warnings: [],
  });
  return {
    order: "Räum auf",
    entries: [
      entry(1, ["wall-001"], "updated"),
      entry(2, ["wall-001", "wall-002"], "updated"),
      entry(3, ["wall-002"], "deleted"),
      entry(4, ["wall-005"], "created"),
      entry(5, ["wall-004"], "updated"),
      entry(6, ["wall-001", "wall-004"], "updated"),
    ],
    preview: { scenes: [scene], allStoreysScene: { parts: [], meshes: scene.meshes, surfaces: [] } },
  };
}

const SUMMARY: AiChatLine = {
  kind: "changeSet",
  entries: [
    { title: "Umbauen", status: "accepted", changes: changes(["wall-001", "wall-002"], "updated"), warnings: [] },
    { title: "Aufräumen", status: "accepted", changes: changes(["wall-009"], "deleted"), warnings: [] },
  ],
};

/** Opens Musterhaus and sends „Räum auf“; returns the plan of the Erdgeschoss. */
async function order(reply: { lines?: AiChatLine[]; openSet?: AiOpenSet }): Promise<HTMLElement> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: {
      replies: [
        { ...reply, lines: [{ kind: "ai", text: "Fertig." }, ...(reply.lines ?? [])] },
      ],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Räum auf" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Fertig.");
  if (reply.openSet !== undefined) {
    // The proposals are read after the lines came.
    await within(chat()).findByRole("button", { name: /^Eintrag 1:/ });
  }
  return plan;
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

function proposal(number: number): HTMLElement {
  return within(chat()).getByRole("button", { name: new RegExp(`^Eintrag ${number}:`) });
}

async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

/** The part of the plan shown. */
function extract(plan: HTMLElement) {
  const { centre, pixelsPerMetre } = viewportContent(plan)!;
  return { centre, pixelsPerMetre };
}

/** Whether the plan shows the point. */
function inPlan(plan: HTMLElement, [x, y]: Point): boolean {
  const { centre, pixelsPerMetre } = extract(plan);
  return (
    Math.abs(x - centre.x) * pixelsPerMetre <= VIEWPORT_SIZE.width / 2 &&
    Math.abs(y - centre.y) * pixelsPerMetre <= VIEWPORT_SIZE.height / 2
  );
}

/**
 * Whether the camera of the 3D view sees the point: it looks at its target with Z up, with a
 * field of view of 45 degrees from bottom to top.
 */
function inModel(view: HTMLElement, point: Point): boolean {
  const { position, target } = modelViewportContent(view)!.camera;
  const minus = (a: Point, b: Point): Point => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const unit = (a: Point): Point => {
    const length = Math.hypot(...a);
    return [a[0] / length, a[1] / length, a[2] / length];
  };
  const ahead = unit(minus(target, position));
  const right = unit([ahead[1], -ahead[0], 0]);
  const up: Point = [
    right[1] * ahead[2] - right[2] * ahead[1],
    right[2] * ahead[0] - right[0] * ahead[2],
    right[0] * ahead[1] - right[1] * ahead[0],
  ];
  const to = minus(point, position);
  const half = dot(to, ahead) * Math.tan((45 * Math.PI) / 360);
  return (
    half > 0 &&
    Math.abs(dot(to, right)) <= (half * VIEWPORT_SIZE.width) / VIEWPORT_SIZE.height &&
    Math.abs(dot(to, up)) <= half
  );
}

/** Zooms far in beside the walls 001 and 002, so that the view shows neither. */
function zoomAway(plan: HTMLElement): void {
  const { centre, pixelsPerMetre } = extract(plan);
  fireEvent.wheel(plan, {
    deltaY: -1500,
    clientX: VIEWPORT_SIZE.width / 2 + (42 - centre.x) * pixelsPerMetre,
    clientY: VIEWPORT_SIZE.height / 2 - (30 - centre.y) * pixelsPerMetre,
  });
  expect(inPlan(plan, WALL_001)).toBe(false);
  expect(inPlan(plan, WALL_002)).toBe(false);
}

function zoomAwayModel(view: HTMLElement): void {
  fireEvent.wheel(view, { deltaY: -5000 });
  expect(inModel(view, WALL_001)).toBe(false);
  expect(inModel(view, WALL_002)).toBe(false);
}

test("a proposal moves the floor plan to its components, several of them together", async () => {
  const plan = await order({ openSet: openSet() });
  zoomAway(plan);

  fireEvent.click(proposal(1));
  expect(inPlan(plan, WALL_001)).toBe(true);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  zoomAway(plan);
  fireEvent.click(proposal(2));
  expect(inPlan(plan, WALL_001)).toBe(true);
  expect(inPlan(plan, WALL_002)).toBe(true);
});

test("a proposal moves the camera of 3D to its components, several of them together", async () => {
  await order({ openSet: openSet() });
  const view = await openThreeD();
  zoomAwayModel(view);

  fireEvent.click(proposal(2));

  expect(inModel(view, WALL_001)).toBe(true);
  expect(inModel(view, WALL_002)).toBe(true);
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "wall-002"]);
});

test("a component a proposal would create is moved into view from the preview", async () => {
  const plan = await order({ openSet: openSet() });
  expect(inPlan(plan, WALL_NEW)).toBe(false);

  fireEvent.click(proposal(4));
  expect(inPlan(plan, WALL_NEW)).toBe(true);

  const view = await openThreeD();
  zoomAwayModel(view);
  fireEvent.click(proposal(4));
  expect(inModel(view, WALL_NEW)).toBe(true);
});

test("a deleted component leaves the views as they are", async () => {
  const plan = await order({ openSet: openSet(), lines: [SUMMARY] });
  zoomAway(plan);
  const before = extract(plan);

  fireEvent.click(proposal(3));
  fireEvent.click(within(chat()).getByRole("button", { name: /Aufräumen/ }));
  expect(extract(plan)).toEqual(before);

  const view = await openThreeD();
  zoomAwayModel(view);
  const camera = modelViewportContent(view)!.camera;
  fireEvent.click(proposal(3));
  fireEvent.click(within(chat()).getByRole("button", { name: /Aufräumen/ }));
  expect(modelViewportContent(view)!.camera).toEqual(camera);
});

test("an entry of the summary selects its components and moves both views to them", async () => {
  const plan = await order({ lines: [SUMMARY] });
  zoomAway(plan);

  fireEvent.click(within(chat()).getByRole("button", { name: /Umbauen/ }));
  expect(inPlan(plan, WALL_001)).toBe(true);
  expect(inPlan(plan, WALL_002)).toBe(true);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]);

  const view = await openThreeD();
  zoomAwayModel(view);
  fireEvent.click(within(chat()).getByRole("button", { name: /Umbauen/ }));
  expect(inModel(view, WALL_001)).toBe(true);
  expect(inModel(view, WALL_002)).toBe(true);
});

test("a reference moves both views to its component", async () => {
  const plan = await order({ lines: [{ kind: "ai", text: "Siehe #wall-001." }] });
  zoomAway(plan);

  fireEvent.click(await within(chat()).findByRole("button", { name: "#wall-001" }));
  expect(inPlan(plan, WALL_001)).toBe(true);

  const view = await openThreeD();
  zoomAwayModel(view);
  fireEvent.click(within(chat()).getByRole("button", { name: "#wall-001" }));
  expect(inModel(view, WALL_001)).toBe(true);
});

test("a component of another Storey is shown on the floor plan of its Storey", async () => {
  await order({ openSet: openSet() });

  fireEvent.click(proposal(5));

  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await waitFor(() => expect(viewportContent(upper)?.highlightedIds).toEqual(["wall-004"]));
  expect(inPlan(upper, WALL_004)).toBe(true);
});

test("of components on several Storeys, the floor plan shown keeps its own if one lies there", async () => {
  const plan = await order({ openSet: openSet() });
  zoomAway(plan);

  fireEvent.click(proposal(6));

  expect(screen.queryByRole("img", { name: "Grundriss Obergeschoss" })).toBeNull();
  expect(inPlan(plan, WALL_001)).toBe(true);
});
