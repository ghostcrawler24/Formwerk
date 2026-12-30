import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { branchMenu, expectCurrentBranch } from "./branchSupport";

// Eine View bleibt nach dem Neustart auf ihrem Branch (#585): welche View auf welchem Branch
// steht, liegt nutzerlokal, nicht im Projekt.

const PLAN = "Grundriss Erdgeschoss · variante";
const THREE_D = "3D · variante";

/** Opens Musterhaus of `backend`, as after a start of the app; an earlier window is gone. */
async function start(backend: MockBackendClient): Promise<void> {
  cleanup();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/**
 * Musterhaus, open on `main`, with the branch `variante`, which the mock keeps over a restart
 * since its history names it.
 */
async function withBranch(): Promise<MockBackendClient> {
  const folder = "C:\\Projekte\\Musterhaus";
  const project = mockProject(folder, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const commit = {
    id: "a1",
    parents: [],
    title: "Erster Stand",
    description: "",
    warnings: [],
    author: "Erika Mustermann",
    time: 1_700_000_000,
    branches: ["main", "variante"],
  };
  const backend = new MockBackendClient({
    recentProjects: [{ folder, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [folder]: { project, history: [commit] } },
  });
  await start(backend);
  await expectCurrentBranch("main");
  return backend;
}

/** The floor plan and the 3D view, each opened on the branch `variante` too. */
async function openViewsOnVariante(): Promise<void> {
  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: PLAN });
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("tab", { name: THREE_D });
}

test("after a restart the views stand on their branch again", async () => {
  const backend = await withBranch();
  await openViewsOnVariante();

  await start(backend);

  await screen.findByRole("tab", { name: THREE_D });
  fireEvent.click(await screen.findByRole("tab", { name: PLAN }));
  const view = await screen.findByRole("img", { name: PLAN });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));
  expect(screen.getByRole("note")).toHaveTextContent("Nur lesbar: variante");
});

test("a closed view stays closed after a restart, the others come back", async () => {
  const backend = await withBranch();
  await openViewsOnVariante();

  fireEvent.click(screen.getByRole("button", { name: `${PLAN} schließen` }));
  await start(backend);

  await screen.findByRole("tab", { name: THREE_D });
  expect(screen.queryByRole("tab", { name: PLAN })).toBeNull();
});

test("a view whose branch is deleted does not come back, not even with a new branch of that name", async () => {
  const backend = await withBranch();
  await openViewsOnVariante();
  cleanup();
  expect((await backend.deleteBranch("variante")).status).toBe("ok");
  // Opened again, the history gives the mock a new branch `variante`.

  await start(backend);
  await expectCurrentBranch("main");

  expect(screen.queryByRole("tab", { name: PLAN })).toBeNull();
  expect(screen.queryByRole("tab", { name: THREE_D })).toBeNull();
});
