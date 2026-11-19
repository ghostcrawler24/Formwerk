import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

/*
 * Layer, Umbau-Filter und Stiftset der View gelten im Compare Mode auch für das, was aus der
 * Basis kommt (#386, Story 14), at Seam C: a Layer hidden only in the Working Changes hides the
 * deleted component the plan would draw from the commit, in the floor plan and in 3D.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus as last committed: wall-001 on y = 0 and wall-002 on y = 3, both on „Wand“. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

test("a Layer hidden only in the Working Changes hides what the Compare Mode draws from the commit", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  // wall-002 deleted and „Wand“ hidden, both Working Changes; the commit shows the Layer.
  await backend.deleteObjects(["wall-002"]);
  await backend.changeCadAttributes([
    { action: "change", id: "layer-001", settings: [{ key: "visible", value: false }] },
  ]);
  const head = within(plan.closest(".floor-plan") as HTMLElement).getByRole("group", {
    name: "Vergleich",
  });

  fireEvent.click(within(head).getByRole("button", { name: "Vergleich" }));

  await waitFor(() => expect(viewportContent(plan)?.comparison).not.toBeNull());
  expect(viewportContent(plan)?.comparison?.marks).toEqual([]);
  expect(viewportContent(plan)?.comparison?.fromBase).toEqual([]);
  const model = await backend.compareModelScene({ kind: "lastCommit" }, null);
  expect(model.status === "ok" && model.data.baseMeshes).toEqual([]);
});
