import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

// Schwelle der Tür ab Oberkante der Decke (#348): eine neue Tür misst ihre Schwelle ab der
// Oberkante der Decke unter ihr; ausgewählt zeigt sie den Bezug *Oberkante der Decke* (Gruppe
// *Höhe*), und der Bezug zurück auf Wandunterkante setzt sie auf den Boden der Wand.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE = { x: 2, y: 0 };

/** On door-001 once it is set, inside the wall. */
const ON_DOOR = { x: 2, y: 0.05 };

/** A slab below wall-001, 0.25 m thick, its top 0.1 m above the Erdgeschoss. */
const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [-1, -2], bulge: 0 },
    { point: [5, -2], bulge: 0 },
    { point: [5, 2], bulge: 0 },
    { point: [-1, 2], bulge: 0 },
  ],
  thickness: 0.25,
  top: 0.1,
};

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0) on the slab. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  scene.meshes.push(
    mockSlabMesh(SLAB.entityId, SLAB.outline.map(({ point }) => point), SLAB.top, SLAB.thickness),
  );
  scene.slabs = [SLAB];
  project.scenes = [scene];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }, CENTRE), pointerId: 1 });
  fireEvent.click(plan, clientPoint(plan, { x, y }, CENTRE));
}

/** The components Tab has stepped to under the pointer in `plan`. */
function stepped(plan: HTMLElement): string[] {
  return (viewportContent(plan)?.preview ?? [])
    .filter((shape): shape is Extract<PreviewShape, { kind: "outlines" }> => shape.kind === "outlines")
    .filter((shape) => shape.offset.x === 0 && shape.offset.y === 0)
    .flatMap((shape) => [...shape.entityIds]);
}

/** The openings of the Erdgeschoss in the mock. */
async function openings(backend: MockBackendClient): Promise<readonly SceneOpening[]> {
  const state = await backend.projectState();
  return state.status === "ok" ? (state.data.scenes[0].openings ?? []) : [];
}

test("a new door stands on the top of the slab below it; selected it shows the reference of its height", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Tür"));
  await within(within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" })).findByRole(
    "group",
    { name: "Ankerpunkt" },
  );

  click(plan, 2, 0);
  click(plan, 2.3, 0.6);

  await waitFor(async () =>
    expect((await openings(backend)).map(({ bottom, top }) => [bottom, top])).toEqual([[0.1, 2.2]]),
  );
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(async () =>
    expect(await findToolButton("Tür")).toHaveAttribute("aria-pressed", "false"),
  );
  // The slab lies under the door as well: Tab steps to the door before the click.
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ON_DOOR, CENTRE), pointerId: 1 });
  for (let step = 0; step < 3 && !stepped(plan).includes("door-001"); step += 1) {
    fireEvent.keyDown(document.body, { key: "Tab" });
  }
  fireEvent.click(plan, clientPoint(plan, ON_DOOR, CENTRE));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["door-001"]));
  const box = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const reference = await within(box).findByRole("combobox", { name: "Bezug der Höhe" });
  expect(reference).toHaveDisplayValue("Oberkante der Decke");
  expect(within(box).getByRole("textbox", { name: "Schwellenhöhe" })).toHaveValue("0.00");

  fireEvent.change(reference, { target: { value: "wallBase" } });

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(
      ["door-001"],
      expect.arrayContaining([{ key: "heightReference", value: "wallBase" }]),
    ),
  );
  await waitFor(async () =>
    expect((await openings(backend)).map(({ bottom, top }) => [bottom, top])).toEqual([[0, 2.1]]),
  );
});
