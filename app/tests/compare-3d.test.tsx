import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CompareModelScene } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { DEFAULT_COMPARE_COLORS } from "../src/workspace/CompareMode";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Der Compare Mode in 3D (#390) at Seam C: the switch *Vergleich* in the head of the tab 3D
 * colours the model like the floor plans, per component: unchanged grey, added and the new
 * state of changed blue, deleted and the old state of changed from the commit in orange, which
 * a click never finds. The panel „Änderungen“ lists the changes and is coupled with the
 * selection of the view.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus as last committed: wall-001, wall-002 and wall-003, each 4 m along x. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

const CENTRE: Metres = { x: 2, y: 3 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Opens the tab 3D; returns its view. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

/** The switch „Vergleich“ with what it compares, in the head of the 3D view `view`. */
function headOf(view: HTMLElement): HTMLElement {
  return within(view.closest(".three-d-view") as HTMLElement).getByRole("group", {
    name: "Vergleich",
  });
}

function compareSwitch(view: HTMLElement): HTMLElement {
  return within(headOf(view)).getByRole("button", { name: "Vergleich" });
}

/** The rows of the panel „Änderungen“ as the texts of their titles. */
async function changeTitles(): Promise<string[]> {
  const panel = await screen.findByRole("region", { name: "Änderungen" });
  const list = await within(panel).findByRole("list", { name: "Änderungen" });
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.querySelector(".git-change-title")?.textContent ?? "");
}

/** The colour the 3D view draws the layers of `entityId` in, each once. */
function drawnColours(view: HTMLElement, entityId: string): string[] {
  const layers = modelViewportContent(view)?.layers ?? [];
  return [
    ...new Set(
      layers
        .filter((layer) => layer.entityId === entityId)
        .flatMap(({ compared }) => compared ?? []),
    ),
  ];
}

test("the switch „Vergleich“ in the head of the 3D view colours the Working Changes against the last commit, like the floor plan", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).not.toContain("wall-002"));
  const view = await openThreeD();
  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "false");
  expect(modelViewportContent(view)?.comparison).toBeNull();
  expect(screen.queryByRole("region", { name: "Änderungen" })).toBeNull();

  fireEvent.click(compareSwitch(view));

  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "true");
  await within(headOf(view)).findByText("Working Changes gegen Commit 0000000");
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-002"]));
  // wall-002 is deleted: drawn from the commit in orange, the rest of the model grey.
  await waitFor(() =>
    expect(modelViewportContent(view)?.comparison).toEqual({
      marks: [{ entityId: "wall-002", change: "deleted" }],
      fromBase: ["wall-002"],
      baseColour: DEFAULT_COMPARE_COLORS.deleted,
    }),
  );
  expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001", "wall-003"]);
  expect(drawnColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.unchanged]);

  // Switched off, the model has its Surfaces again and the panel goes.
  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison).toBeNull());
  expect(drawnColours(view, "wall-001")).toEqual([]);
  expect(screen.queryByRole("region", { name: "Änderungen" })).toBeNull();
});

/** A comparison as the core gives it: wall-001 changed, wall-002 added, wall-009 deleted. */
function comparison(): CompareModelScene {
  const change = (entityId: string, operation: "updated" | "created" | "deleted") => ({
    entityId,
    entityKind: "object3d" as const,
    name: "Wand",
    operation,
    hostId: null,
    deletedSubblocks: [],
    parameters: [],
    validation: "valid" as const,
  });
  return {
    baseCommitId: "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
    changes: [
      change("wall-001", "updated"),
      change("wall-002", "created"),
      change("wall-009", "deleted"),
    ],
    baseMeshes: ["wall-001", "wall-009"].map((entityId) => ({
      entityId,
      positions: [0, 0, 0, 1, 0, 0, 0, 1, 0],
      normals: [0, 0, 1, 0, 0, 1, 0, 0, 1],
      indices: [0, 1, 2],
      layerIndex: 0,
      surfaceId: null,
      wireframe: false,
      groups: [],
    })),
    marks: [
      { entityId: "wall-001", change: "changed" },
      { entityId: "wall-002", change: "added" },
      { entityId: "wall-009", change: "deleted" },
    ],
  };
}

test("added and the new state of changed components are blue, what the commit had is drawn from it in orange", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  vi.spyOn(backend, "compareModelScene").mockResolvedValue({ status: "ok", data: comparison() });
  const view = await openThreeD();

  fireEvent.click(compareSwitch(view));

  await within(headOf(view)).findByText("Working Changes gegen Commit a1b2c3d");
  await waitFor(() =>
    expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001", "wall-009"]),
  );
  expect(drawnColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);
  expect(drawnColours(view, "wall-002")).toEqual([DEFAULT_COMPARE_COLORS.added]);
  expect(drawnColours(view, "wall-003")).toEqual([DEFAULT_COMPARE_COLORS.unchanged]);
  // What was deleted is not in the scene to be selected, only drawn.
  expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]);
});

test("a row of „Änderungen“ selects its component in the 3D view and the row of a selected one is marked", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  vi.spyOn(backend, "compareModelScene").mockResolvedValue({ status: "ok", data: comparison() });
  const view = await openThreeD();
  fireEvent.click(compareSwitch(view));
  await changeTitles();
  const list = await screen.findByRole("list", { name: "Änderungen" });

  fireEvent.click(within(list).getByRole("button", { name: "Wand wall-001" }));

  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001"]));
  await waitFor(() =>
    expect(
      within(list)
        .getAllByRole("listitem")
        .find((item) => item.querySelector(".git-change-title")?.textContent === "Wand wall-001"),
    ).toHaveAttribute("aria-current", "true"),
  );
  // A deleted component is not there to be selected: its row has no button.
  expect(within(list).queryByRole("button", { name: "Wand wall-009" })).toBeNull();
});

test("the Compare Mode of the 3D view is its own: the floor plan stays as it is", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const view = await openThreeD();
  fireEvent.click(compareSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison).not.toBeNull());

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));

  const shown = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(shown)?.comparison ?? null).toBeNull();
  expect(plan).toBeDefined();
});
