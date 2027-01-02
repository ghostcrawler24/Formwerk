import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterValue, SceneOpening, SceneSlab } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Der Bezug der Höhe in den Werkzeugen *Fenster* und *Tür* (#556): Was die Öffnung an einer Stelle
// überschneidet und worauf sie fängt, richtet sich nach der Höhe, auf der sie wirklich liegt, z. B.
// ab der Oberkante der Decke unter ihr, auch solange die Wand keinen Körper hat (#667).

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001, which runs from (0, 0) to (6, 0). */
const CENTRE = { x: 3, y: 0 };

const START = { x: 0, y: 0 };
const END = { x: 6, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** window-001 of wall-001, 2 m wide from 1 m to 3 m, from `bottom` to `top`. */
function opening(bottom: number, top: number): SceneOpening {
  return {
    entityId: "window-001",
    hostId: "wall-001",
    kind: "window",
    centerDistance: 2,
    width: 2,
    bottom,
    top,
    ends: [
      [1, 0],
      [3, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/** A slab below wall-001 up to `right` along it, its top at `top`. */
function slab(top: number, right = 6, more: Partial<SceneSlab> = {}): SceneSlab {
  return {
    entityId: "slab-001",
    outline: [
      { point: [0, -2], bulge: 0 },
      { point: [right, -2], bulge: 0 },
      { point: [right, 2], bulge: 0 },
      { point: [0, 2], bulge: 0 },
    ],
    thickness: 0.25,
    top,
    ...more,
  };
}

/**
 * The mock with Musterhaus: wall-001, its floor at `floor`, with `there`, over the `slabs`, and
 * the presets `toolPresets`. With `cut` its mesh ends below its top, as cut by a slab; with
 * `defersDrawing` its body comes later, as in the desktop app (#667).
 */
function musterhausBackend({
  there,
  slabs = [],
  floor = 0,
  cut = false,
  defersDrawing = false,
  toolPresets = {},
}: {
  there: SceneOpening;
  slabs?: SceneSlab[];
  floor?: number;
  cut?: boolean;
  defersDrawing?: boolean;
  toolPresets?: Record<string, Record<string, ParameterValue | null>>;
}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const measures = { elevation: floor };
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: START, end: END, measures },
  ]);
  if (cut) {
    scene.meshes = [mockWallMesh("wall-001", START, END, { ...measures, height: 2.6 })];
  }
  project.scenes = [{ ...scene, openings: [there], slabs }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-29T09:30:00Z" }],
    toolPresets,
    folders: {
      [FOLDER]: { project, parameters: new Map([["wall-001", { baseOffset: floor }]]) },
    },
    defersDrawing,
  });
}

/** Opens Musterhaus and its floor plan, with `tool` on and its presets loaded. */
async function openTool(backend: MockBackendClient, tool: "Fenster" | "Tür"): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton(tool));
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  await within(infobox).findByRole("textbox", { name: "Breite" });
  return plan;
}

function move(plan: HTMLElement, x: number, y = 0): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
}

function click(plan: HTMLElement, x: number, y = 0): void {
  move(plan, x, y);
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

/** Whether the tool says at `x` along the wall that the opening would overlap window-001. */
async function blockedAt(plan: HTMLElement, x: number): Promise<boolean> {
  move(plan, x);
  const hint = await screen.findByText(/(Hier nicht: .* window-001 |in die Wand klicken)/);
  return hint.textContent!.includes("Hier nicht");
}

/** The text of the snap marker in the preview of `plan`; `null` without one. */
function markerText(plan: HTMLElement): string | null {
  const marker = (viewportContent(plan)?.preview ?? []).find((shape) => shape.kind === "snapMarker");
  return marker?.kind === "snapMarker" ? marker.text : null;
}

test("a door on the slab below it reaches into the window above: the tool blocks it and does not snap to its flush", async () => {
  // The door from 0.3 m to 2.4 m; from the floor of the wall it would end below the window.
  const plan = await openTool(
    musterhausBackend({ there: opening(2.2, 2.4), slabs: [slab(0.3)] }),
    "Tür",
  );

  expect(await blockedAt(plan, 2)).toBe(true);
  // 1.5 m would be in line with the left edge of the window.
  move(plan, 1.56);
  expect(markerText(plan)).toBeNull();
});

test("a door on the slab above a low opening goes in, where the slab ends it does not", async () => {
  const backend = musterhausBackend({ there: opening(0, 0.25), slabs: [slab(0.3, 1.8)] });
  const createDoor = vi.spyOn(backend, "createDoor");
  const plan = await openTool(backend, "Tür");

  expect(await blockedAt(plan, 2.2)).toBe(true);
  expect(await blockedAt(plan, 1.3)).toBe(false);
  click(plan, 1.3);
  click(plan, 1.3, 0.6);

  await waitFor(async () => {
    const state = await backend.projectState();
    const openings = state.status === "ok" ? (state.data.scenes[0].openings ?? []) : [];
    expect(openings.find(({ kind }) => kind === "door")).toMatchObject({ bottom: 0.3, top: 2.4 });
  });
  expect(createDoor).toHaveBeenCalledOnce();
});

test("the slope of the slab counts at the centre of the door", async () => {
  // Up to 4 m the top falls from 0.3 m at the start of the wall by 10 % along it: 0.17 m at
  // 1.3 m; the area behind the slope divider rises.
  const sloped = slab(0.3, 6, {
    slopes: [
      { start: [6, 0], direction: [-1, 0], slope: 0.05 },
      { start: [0, 0], direction: [1, 0], slope: 0.1 },
    ],
    slopeDividers: [{ from: [4, -2], to: [4, 2] }],
  });
  const plan = await openTool(
    musterhausBackend({ there: opening(0, 0.15), slabs: [sloped] }),
    "Tür",
  );

  expect(await blockedAt(plan, 1.3)).toBe(false);
  expect(await blockedAt(plan, 2.2)).toBe(true);
});

test.each(["projectZero", "storey"])(
  "the height of a window from %s counts from the floor of its raised wall",
  async (heightReference) => {
    // 1.9 m above it is 0.9 m above the floor of the wall at 1 m, below window-001.
    const plan = await openTool(
      musterhausBackend({
        there: opening(2.2, 2.4),
        floor: 1,
        toolPresets: { window: { heightReference, sillHeight: 1.9 } },
      }),
      "Fenster",
    );

    expect(await blockedAt(plan, 2)).toBe(false);
  },
);

test("the height also counts where a slab cuts the body of the wall", async () => {
  const plan = await openTool(
    musterhausBackend({
      there: opening(0.9, 2.15),
      cut: true,
      toolPresets: { window: { heightReference: "projectZero" } },
    }),
    "Fenster",
  );

  expect(await blockedAt(plan, 2)).toBe(true);
});

test.each([
  ["projectZero", []],
  ["slabTop", [slab(1.9)]],
])("the height from %s is checked before the body of the wall is built", async (heightReference, slabs) => {
  // Each 0.9 m above the floor of the wall at 1 m, where window-001 is; above its project zero
  // or without the floor, the window would lie over it.
  const sillHeight = heightReference === "slabTop" ? 0 : 1.9;
  const backend = musterhausBackend({
    there: opening(0.9, 1.5),
    floor: 1,
    slabs,
    defersDrawing: true,
    toolPresets: { window: { heightReference, sillHeight } },
  });
  vi.spyOn(backend, "drawPending").mockReturnValue(new Promise(() => {}));
  const plan = await openTool(backend, "Fenster");
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.allStoreysScene.meshes).toEqual([]);

  expect(await blockedAt(plan, 2)).toBe(true);
  expect(await blockedAt(plan, 4.5)).toBe(false);
});
