import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import type { ProjectState, SceneMesh, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { selectInPanel } from "./branchSupport";
import { compareSwitch, openThreeD } from "./compareSupport";
import { geometriesOf } from "./meshSupport";
import { openFloorPlan } from "./planSupport";
import { findToolButton, showLeftPanels, showOtherPanels } from "./shellButtons";

/*
 * Geförderte Details in der App (#646): Das Mock liefert die Szene mit `parts` wie der Core, und
 * Bauteil-Liste, *Suchen & Auswählen* und Verweise wählen das `part`, das 3D für sich zeigt und der
 * Grundriss an seinem Fenster.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** window-001 of wall-001: 1.2 m wide round 3 m along it. */
const WINDOW: SceneOpening = {
  entityId: "window-001",
  hostId: "wall-001",
  kind: "window",
  centerDistance: 3,
  width: 1.2,
  bottom: 0.9,
  top: 2.3,
  ends: [
    [2.4, 0],
    [3.6, 0],
  ],
  exteriorSide: "left",
  locked: false,
  aiAccess: "free",
};

/** Musterhaus with window-001 in wall-001, its frame promoted to part-001 with `promoted`. */
function backendWith({ promoted = true, locked }: { promoted?: boolean; locked?: string } = {}) {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [WINDOW] }];
  const entry = (id: string, objectType: string, hostId?: string) => ({
    id,
    objectType,
    storeyId: "storey-ground",
    ...(hostId === undefined ? {} : { hostId }),
    ...(id === locked ? { aiAccess: "locked" as const } : {}),
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          entry("wall-001", "wall"),
          entry("window-001", "window", "wall-001"),
          ...(promoted
            ? [{ ...entry("part-001", "part", "window-001"), detail: "frame" }]
            : []),
        ],
      },
    },
    attributes: { layer: [{ id: "layer-001", values: { name: "Wand", visible: true } }] },
  });
}

/** The state of Musterhaus as `backend` opens it. */
async function opened(backend: MockBackendClient): Promise<ProjectState> {
  const result = await backend.openProject(FOLDER);
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

function windowOf(state: ProjectState): SceneMesh {
  return state.allStoreysScene.meshes.find(({ entityId }) => entityId === "window-001")!;
}

test("the scene of the mock names the promoted frame with its groups; the mesh and its key stay", async () => {
  const backend = backendWith();
  const promoted = await opened(backend);
  const plain = await opened(backendWith({ promoted: false }));

  const { parts, ...mesh } = windowOf(promoted);
  expect(parts).toEqual([{ entityId: "part-001", groups: ["frame"], aiAccess: "free" }]);
  expect(mesh).toEqual(windowOf(plain));
  const [geometry] = await geometriesOf(backend, [windowOf(promoted)]);
  expect(geometry!.groups.map(({ name }) => name)).toEqual(["frame", "glass"]);
  expect(promoted.scenes[0]?.meshes.find(({ entityId }) => entityId === "window-001")?.parts).toEqual(
    parts,
  );
});

test("a window locked for the AI locks its part too, a locked part not the window", async () => {
  const byWindow = windowOf(await opened(backendWith({ locked: "window-001" })));
  expect([byWindow.aiAccess, byWindow.parts?.[0]?.aiAccess]).toEqual(["locked", "locked"]);

  const byPart = windowOf(await opened(backendWith({ locked: "part-001" })));
  expect([byPart.aiAccess, byPart.parts?.[0]?.aiAccess]).toEqual(["free", "locked"]);
});

test("a row of the Bauteil-Liste and „Suchen & Auswählen“ select the part: in the plan its window shows, in 3D the frame alone", async () => {
  const plan = await openFloorPlan(backendWith());
  await findToolButton("Wand");

  await selectInPanel("part-001");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001"]));
  expect(document.querySelector(".statusbar-hint")).toHaveTextContent("part-001");

  const view = await openThreeD();
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.change(within(panel).getByRole("combobox", { name: "Wert" }), {
    target: { value: "part" },
  });
  fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toEqual(["part-001"]));
});

test("a reference to the part selects it in 3D and brings it into view", async () => {
  await openFloorPlan(backendWith());
  await findToolButton("Wand");
  const view = await openThreeD();
  await showOtherPanels();
  const notes = screen.getByRole("region", { name: "Notizblock" });
  fireEvent.click(await within(notes).findByRole("button", { name: "Neue Notiz" }));
  const field = await within(notes).findByRole("textbox", { name: "Text" });
  fireEvent.change(field, { target: { value: "Siehe #part-001" } });
  fireEvent.blur(field);

  fireEvent.click(await within(notes).findByRole("button", { name: "#part-001" }));

  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toEqual(["part-001"]));
  await waitFor(() => expect(modelViewportContent(view)?.camera.target[0]).toBeCloseTo(3, 2));
});

test("Strg+A in 3D selects the window with its part; on a locked Layer nothing of it can be selected", async () => {
  await openFloorPlan(backendWith());
  await findToolButton("Wand");
  const view = await openThreeD();

  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await waitFor(() =>
    expect(modelViewportContent(view)?.highlightedIds).toEqual([
      "wall-001",
      "window-001",
      "part-001",
    ]),
  );
  expect(document.querySelector(".statusbar-hint")).toHaveTextContent("2 Bauteile ausgewählt");

  await showLeftPanels();
  const tree = await screen.findByRole("tree", { name: "Layer" });
  fireEvent.click(await within(tree).findByRole("button", { name: "Gesperrt: Wand" }));
  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toEqual([]));
  await selectInPanel("part-001");
  expect(modelViewportContent(view)?.highlightedIds).toEqual([]);
});

test("the Compare Mode draws a deleted window with its part from the last commit", async () => {
  const plan = await openFloorPlan(backendWith());
  await findToolButton("Wand");
  await selectInPanel("window-001");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001"]));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).not.toContain("window-001"));
  const view = await openThreeD();

  fireEvent.click(compareSwitch(view));

  await waitFor(() =>
    expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["window-001", "part-001"]),
  );
  expect(modelViewportContent(view)?.comparison?.marks).toContainEqual({
    entityId: "part-001",
    change: "deleted",
  });
});
