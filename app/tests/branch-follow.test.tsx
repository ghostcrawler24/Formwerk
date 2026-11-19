import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import {
  branchMenu,
  branchOption,
  createBranch,
  expectCurrentBranch,
  switchToBranch,
} from "./branchSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

// View und Branch (#393): die View folgt standardmäßig dem aktuellen Branch; auf einen Branch
// festgelegt (View auf Branch öffnen) zeigt sie ihn auch nach einem Wechsel, lädt neu, wenn der
// Branch einen neuen Commit bekommt, und kehrt bei einem gelöschten Branch mit Hinweis zum
// aktuellen Branch zurück. Auch die 3D-View lässt sich auf einen Branch legen, und das Panel
// Kommentare zeigt in einer nur lesbaren View die Kommentare des dargestellten Branch.

const FOLDER = "C:\\Projekte\\Musterhaus";

const VIEW = "Grundriss Erdgeschoss · variante";
const VIEW_3D = "3D · variante";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus: in the Erdgeschoss wall-001 on y = 0 and wall-002 on y = 3. */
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

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/**
 * Musterhaus opened, with the branch `variante`, where wall-002 is deleted and a comment sits at
 * wall-001, committed; `main` is current again and shows both walls, without a comment.
 */
async function twoBranches(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  expect((await backend.createComment(["wall-001"], "Höhe prüfen")).status).toBe("ok");
  expect((await backend.modelCommit("Ohne wall-002, mit Kommentar", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
}

function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name });
}

/** A Model Commit „Weiter“ from the topbar. */
async function commitFromTopbar(): Promise<void> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Model Commit" }));
  const dialog = await screen.findByRole("dialog", { name: "Model Commit" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Weiter" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Commit" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
}

async function commentsPanel(): Promise<HTMLElement> {
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  return within(right).getByRole("region", { name: "Kommentare" });
}

test("a view fixed on a branch shows it after the switch, the floor plan of the current branch follows", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));

  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));

  await expectCurrentBranch("variante");
  // The floor plan of the current branch follows the switch and is the one shown, to edit.
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  // The view on variante stays, without the button to switch to the branch it is on.
  fireEvent.click(tab(VIEW));
  const stays = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(stays)?.objectIds).toEqual(["wall-001"]));
  const band = screen.getByRole("note");
  expect(band).toHaveTextContent("Nur lesbar: variante");
  expect(within(band).queryByRole("button")).toBeNull();
  // Back on main, the view on variante still shows variante, the floor plan shows main.
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await waitFor(() => expect(within(screen.getByRole("note")).getByRole("button", { name: "Zu variante wechseln" })).toBeEnabled());
  fireEvent.click(tab("Grundriss Erdgeschoss"));
  const main = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(viewportContent(main)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

test("a view on a branch loads anew when the branch gets a new commit", async () => {
  const backend = musterhausBackend();
  const scene = vi.spyOn(backend, "branchScene");
  await twoBranches(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));
  await expectCurrentBranch("variante");
  fireEvent.click(tab(VIEW));
  const shown = await screen.findByRole("img", { name: VIEW });
  expect((await backend.deleteObjects(["wall-001"])).status).toBe("ok");
  // Not committed yet: the view shows the last commit.
  expect(viewportContent(shown)?.objectIds).toEqual(["wall-001"]);
  scene.mockClear();

  await commitFromTopbar();

  await waitFor(() => expect(scene).toHaveBeenCalledWith("variante", "storey-ground"));
  await waitFor(() => expect(viewportContent(shown)?.objectIds).toEqual([]));
});

test("the view of a deleted branch goes back to the current branch with a note", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: VIEW });

  fireEvent.contextMenu(await branchOption("variante"));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Löschen" }));
  const dialog = await screen.findByRole("dialog", { name: "Branch löschen" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));

  await waitFor(() => expect(screen.queryByRole("tab", { name: VIEW })).toBeNull());
  expect(await screen.findByText(/Der Branch „variante“ wurde gelöscht/)).toBeInTheDocument();
  expect(tab("Grundriss Erdgeschoss")).toHaveAttribute("aria-selected", "true");
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("„View auf Branch öffnen“ in the 3D view shows the 3D view of the branch in a tab of its own, only to look at", async () => {
  const backend = musterhausBackend();
  const scene = vi.spyOn(backend, "branchModelScene");
  const switchBranch = vi.spyOn(backend, "switchBranch");
  await twoBranches(backend);
  switchBranch.mockClear();

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  await branchMenu("variante", "View auf Branch öffnen");

  const view = await screen.findByRole("img", { name: VIEW_3D });
  expect(tab(VIEW_3D)).toHaveAttribute("aria-selected", "true");
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001"]));
  expect(scene).toHaveBeenCalledWith("variante");
  expect(switchBranch).not.toHaveBeenCalled();
  expect(screen.getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  expect(tab(VIEW_3D).querySelector(".shell-tab-accent")).not.toBeNull();
  // The 3D view of the current branch is a tab of its own, with both walls.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const main = await screen.findByRole("img", { name: "3D" });
  await waitFor(() =>
    expect(modelViewportContent(main)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  // A new commit of variante gives its new state.
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  expect((await backend.deleteObjects(["wall-001"])).status).toBe("ok");
  fireEvent.click(tab(VIEW_3D));
  const again = await screen.findByRole("img", { name: VIEW_3D });
  await commitFromTopbar();
  await waitFor(() => expect(modelViewportContent(again)?.objectIds).toEqual([]));
});

test("a view only to look at shows the comments of its branch in the panel Kommentare", async () => {
  const backend = musterhausBackend();
  const threads = vi.spyOn(backend, "branchCommentThreads");
  await twoBranches(backend);
  // On main there is no comment.
  expect(await within(await commentsPanel()).findByText("Keine Kommentare.")).toBeInTheDocument();

  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: VIEW });

  const panel = await commentsPanel();
  const thread = await within(panel).findByRole("listitem", { name: "comment-001" });
  expect(within(thread).getByText("Höhe prüfen")).toBeInTheDocument();
  expect(threads).toHaveBeenCalledWith("variante");
  // Only to look at: no field „Antwort“, no „Erledigt“.
  expect(within(thread).queryByRole("textbox", { name: "Antwort" })).toBeNull();
  expect(within(thread).queryByRole("button", { name: "Erledigt" })).toBeNull();
  // Back in the floor plan of main, the panel shows main again.
  fireEvent.click(tab("Grundriss Erdgeschoss"));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(await within(await commentsPanel()).findByText("Keine Kommentare.")).toBeInTheDocument();
});
