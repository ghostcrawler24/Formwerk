import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Mehrere Gefälleflächen (#315): an einer gewählten Decke zeichnet „Teilungslinie“ in der Pet
// Palette mit zwei Klicks eine Kehle, „Gefälle“ setzt dann je Gefällefläche einen eigenen
// Pfeil, und der Grundriss zeigt die Teilungslinie und beide Pfeile; an der Teilungslinie der
// gewählten Decke verschieben und löschen sie die Befehle der Pet Palette.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A slab 4 × 2 m from (1, 1) to (5, 3), 0.25 m thick, its top on the ground floor. */
const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [5, 3], bulge: 0 },
    { point: [1, 3], bulge: 0 },
  ],
  thickness: 0.25,
  top: 0,
};

/** The slab with a valley across it at x = 3. */
const DIVIDED: SceneSlab = { ...SLAB, slopeDividers: [{ from: [3, 1], to: [3, 3] }] };

/** Musterhaus with only `slab` on the Erdgeschoss; the plan shows it around its middle (3, 2). */
function musterhaus(slab: SceneSlab): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground");
  scene.meshes.push(
    mockSlabMesh(
      slab.entityId,
      slab.outline.map(({ point }) => point),
      slab.top,
      slab.thickness,
    ),
  );
  scene.slabs = [slab];
  project.scenes = [scene];
  return project;
}

const CENTRE: Metres = { x: 3, y: 2 };
/** In the slab, away from its edges and from the valley. */
const IN_SLAB: Metres = { x: 4, y: 2.6 };
/** On the valley of {@link DIVIDED}. */
const ON_VALLEY: Metres = { x: 3, y: 1.6 };

function backendOf(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-03T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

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

function palette(): HTMLElement {
  return screen.getByRole("toolbar", { name: "Pet Palette" });
}

/** The lines of the slab in the floor plan: its contour, two per arrow, one per valley. */
function slabLines(plan: HTMLElement): readonly unknown[] {
  return (viewportContent(plan)?.plan?.lines ?? []).filter((line) => line.entityId === "slab-001");
}

/** Selects the slab, unless it is, and opens the Pet Palette on its body. */
function openBodyPalette(plan: HTMLElement): void {
  if (!viewportContent(plan)?.highlightedIds.includes("slab-001")) {
    fireEvent.click(plan, at(plan, IN_SLAB));
  }
  fireEvent.click(plan, at(plan, IN_SLAB));
}

/** „Gefälle“ from `start` towards `towards`, 2 %. */
function setSlope(plan: HTMLElement, start: Metres, towards: Metres): void {
  openBodyPalette(plan);
  fireEvent.click(within(palette()).getByRole("button", { name: "Gefälle" }));
  fireEvent.click(plan, at(plan, start));
  fireEvent.click(plan, at(plan, towards));
  const field = screen.getByRole("textbox", { name: "Gefälle" });
  fireEvent.change(field, { target: { value: "2" } });
  fireEvent.keyDown(field, { key: "Enter" });
}

function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

test("„Teilungslinie“ stands in the Pet Palette of a selected slab before „Gefälle“, as a symbol", async () => {
  const plan = await openPlan(backendOf(musterhaus(SLAB)));

  openBodyPalette(plan);

  const names = within(palette())
    .getAllByRole("button")
    .map((entry) => entry.getAttribute("aria-label"));
  expect(names.slice(-2)).toEqual(["Teilungslinie", "Gefälle"]);
  const divider = within(palette()).getByRole("button", { name: "Teilungslinie" });
  expect(divider.textContent).toBe("");
  expect(divider.querySelector("svg")).not.toBeNull();
});

test("two clicks draw a valley, then each slope area gets its own arrow, and the plan shows the valley and both arrows", async () => {
  const backend = backendOf(musterhaus(SLAB));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  openBodyPalette(plan);

  fireEvent.click(within(palette()).getByRole("button", { name: "Teilungslinie" }));
  expect(statusbar).toHaveTextContent("Anfang der Teilungslinie klicken, Escape bricht ab.");
  fireEvent.click(plan, at(plan, { x: 3, y: 1 }));
  expect(statusbar).toHaveTextContent("Ende der Teilungslinie klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...at(plan, { x: 3, y: 3 }), pointerId: 1 });
  expect(viewportContent(plan)?.preview.filter((shape) => shape.kind === "line")).not.toHaveLength(0);
  fireEvent.click(plan, at(plan, { x: 3, y: 3 }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: {
      kind: "setDivider",
      index: null,
      from: [expect.closeTo(3, 6), expect.closeTo(1, 6)],
      to: [expect.closeTo(3, 6), expect.closeTo(3, 6)],
    },
  });
  // The contour and the valley.
  await waitFor(() => expect(slabLines(plan)).toHaveLength(2));
  // The title of the action follows the state one effect later than the plan (`useAction`).
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Teilungslinie setzen (Strg+Z)"));

  // Left of the valley an arrow falling towards it, then right of it a second one: a new
  // arrow, since it lies in the other slope area.
  setSlope(plan, { x: 1, y: 2 }, { x: 2, y: 2 });
  await waitFor(() => expect(slabLines(plan)).toHaveLength(4));
  setSlope(plan, { x: 5, y: 2 }, { x: 4, y: 2 });

  expect(editSlabSlope.mock.calls.map(([{ operation }]) => operation)).toMatchObject([
    { kind: "setDivider" },
    { kind: "set", index: null, slope: { slope: 0.02 } },
    { kind: "set", index: null, slope: { slope: 0.02 } },
  ]);
  // The contour, the valley and both arrows, shaft and head each.
  await waitFor(() => expect(slabLines(plan)).toHaveLength(6));
  expect(screen.queryByRole("alert")).toBeNull();
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Gefälle setzen (Strg+Z)"));
});

test("a valley the arrows do not meet at is refused with both slope areas in the message", async () => {
  const backend = backendOf(
    musterhaus({
      ...DIVIDED,
      slopes: [{ start: [1, 2], direction: [1, 0], slope: 0.02 }],
    }),
  );
  const plan = await openPlan(backend);

  // 3 % from the right: 0.06 m down at the valley, where the left side lies 0.04 m down.
  openBodyPalette(plan);
  fireEvent.click(within(palette()).getByRole("button", { name: "Gefälle" }));
  fireEvent.click(plan, at(plan, { x: 5, y: 2 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 2 }));
  const field = screen.getByRole("textbox", { name: "Gefälle" });
  fireEvent.change(field, { target: { value: "3" } });
  fireEvent.keyDown(field, { key: "Enter" });

  await waitFor(() =>
    expect(screen.getByText(/slope areas of slope 1 and slope 2 do not meet/)).toBeVisible(),
  );
  // The contour, the valley and the one arrow stay.
  expect(slabLines(plan)).toHaveLength(4);
});

test("a click on the valley of the selected slab opens the Pet Palette with Verschieben on; the target click moves it", async () => {
  const backend = backendOf(musterhaus(DIVIDED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));

  fireEvent.click(plan, at(plan, ON_VALLEY));

  expect(
    within(palette())
      .getAllByRole("button")
      .map((entry) => [entry.getAttribute("aria-label"), entry.getAttribute("aria-pressed")]),
  ).toEqual([
    ["Verschieben", "true"],
    ["Drehen", "false"],
    ["Löschen", "false"],
  ]);
  fireEvent.click(plan, at(plan, { x: 3.5, y: 1.6 }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: { kind: "moveDivider", index: 0, offset: [0.5, 0] },
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Teilungslinie verschieben (Strg+Z)"));
  // The slab stays selected, with its valley.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  expect(slabLines(plan)).toHaveLength(2);
});

test("Drehen at the valley turns it about its end farther from the click: the next click is its new other end", async () => {
  const backend = backendOf(musterhaus(DIVIDED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  // Nearer to the end at (3, 1): it moves, the valley turns about (3, 3).
  fireEvent.click(plan, at(plan, ON_VALLEY));

  fireEvent.click(within(palette()).getByRole("button", { name: "Drehen" }));
  expect(screen.getByRole("contentinfo")).toHaveTextContent(
    "Neues Ende der Teilungslinie klicken, Escape bricht ab.",
  );
  fireEvent.click(plan, at(plan, { x: 4, y: 1 }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: {
      kind: "turnDivider",
      index: 0,
      centre: [3, 3],
      to: [expect.closeTo(4, 6), expect.closeTo(1, 6)],
    },
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Teilungslinie drehen (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
});

test("Löschen at the valley deletes it at once: the plan shows the slab without it", async () => {
  const backend = backendOf(musterhaus(DIVIDED));
  const editSlabSlope = vi.spyOn(backend, "editSlabSlope");
  const plan = await openPlan(backend);
  expect(slabLines(plan)).toHaveLength(2);
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.click(plan, at(plan, ON_VALLEY));

  fireEvent.click(within(palette()).getByRole("button", { name: "Löschen" }));

  expect(editSlabSlope).toHaveBeenCalledExactlyOnceWith({
    slabId: "slab-001",
    operation: { kind: "deleteDivider", index: 0 },
  });
  await waitFor(() => expect(slabLines(plan)).toHaveLength(1));
});
