import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { modelViewportContent, viewportContent } from "../src/viewport";
import { clientPoint } from "./planSupport";
import {
  branchMenu,
  branchOption,
  expectCurrentBranch,
  switchToBranch,
  twoWallsBackend,
  varianteWithoutWall002WithComment,
} from "./branchSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

// View und Branch (#393): die View folgt standardmäßig dem aktuellen Branch; auf einen Branch
// festgelegt (View auf Branch öffnen) zeigt sie ihn auch nach einem Wechsel, lädt neu, wenn der
// Branch einen neuen Commit bekommt, und kehrt bei einem gelöschten Branch mit Hinweis zum
// aktuellen Branch zurück. Auch die 3D-View lässt sich auf einen Branch legen, und das Panel
// Kommentare zeigt in einer nur lesbaren View die Kommentare des dargestellten Branch.

const VIEW = "Grundriss Erdgeschoss · variante";
const VIEW_3D = "3D · variante";

afterEach(() => {
  vi.restoreAllMocks();
});

function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name });
}

/**
 * The tab of the view fixed on a branch named `name`, the last of that name: while its branch is
 * the current one, the floor plan of the current branch has the same title.
 */
function fixedTab(name: string): HTMLElement {
  return screen.getAllByRole("tab", { name }).at(-1) as HTMLElement;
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
  const backend = twoWallsBackend();
  await varianteWithoutWall002WithComment(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));

  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));

  await expectCurrentBranch("variante");
  // The floor plan of the current branch follows the switch and is the one shown, to edit.
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  // The view on variante stays; on its branch, now the current one, it is like the floor plan:
  // no band, the tools work.
  fireEvent.click(fixedTab(VIEW));
  const stays = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(stays)?.objectIds).toEqual(["wall-001"]));
  expect(screen.queryByRole("note")).toBeNull();
  expect(await findToolButton("Wand")).toBeEnabled();
  // Back on main, the view on variante shows variante only to look at, the floor plan main.
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await waitFor(() => expect(within(screen.getByRole("note")).getByRole("button", { name: "Zu variante wechseln" })).toBeEnabled());
  expect(screen.getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  fireEvent.click(tab("Grundriss Erdgeschoss · main"));
  const main = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(viewportContent(main)?.objectIds).toEqual(["wall-001", "wall-002"]));
});

test("a view fixed on the current branch shows its Working Changes, and its new commit after a switch away", async () => {
  const backend = twoWallsBackend();
  const scene = vi.spyOn(backend, "branchScene");
  await varianteWithoutWall002WithComment(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));
  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));
  await expectCurrentBranch("variante");
  fireEvent.click(fixedTab(VIEW));
  const shown = await screen.findByRole("img", { name: VIEW });

  // Not committed: the view on the current branch shows the change at once, as the floor plan.
  fireEvent.click(shown, clientPoint(shown, { x: 2, y: 0 }, viewportContent(shown)?.centre));
  await waitFor(() => expect(viewportContent(shown)?.highlightedIds).toEqual(["wall-001"]));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(shown)?.objectIds).toEqual([]));
  await commitFromTopbar();
  scene.mockClear();

  await switchToBranch("main");

  await expectCurrentBranch("main");
  fireEvent.click(tab(VIEW));
  const looked = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(scene).toHaveBeenCalledWith("variante", "storey-ground", null));
  expect(screen.getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  await waitFor(() => expect(viewportContent(looked)?.objectIds).toEqual([]));
});

test("the view of a deleted branch goes back to the current branch with a note", async () => {
  const backend = twoWallsBackend();
  await varianteWithoutWall002WithComment(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: VIEW });

  fireEvent.contextMenu(await branchOption("variante"));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Löschen" }));
  const dialog = await screen.findByRole("dialog", { name: "Branch löschen" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));

  await waitFor(() => expect(screen.queryByRole("tab", { name: VIEW })).toBeNull());
  expect(await screen.findByText(/Der Branch „variante“ wurde gelöscht/)).toBeInTheDocument();
  expect(tab("Grundriss Erdgeschoss · main")).toHaveAttribute("aria-selected", "true");
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("„View auf Branch öffnen“ in the 3D view shows the 3D view of the branch in a tab of its own, only to look at", async () => {
  const backend = twoWallsBackend();
  const scene = vi.spyOn(backend, "branchModelScene");
  const switchBranch = vi.spyOn(backend, "switchBranch");
  await varianteWithoutWall002WithComment(backend);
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
  // On variante, now the current branch, it shows the state of the project like the 3D view,
  // no longer only to look at.
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  fireEvent.click(fixedTab(VIEW_3D));
  const again = await screen.findByRole("img", { name: VIEW_3D });
  await waitFor(() => expect(modelViewportContent(again)?.objectIds).toEqual(["wall-001"]));
  expect(screen.queryByRole("note")).toBeNull();
});

test("a view only to look at shows the comments of its branch in the panel Kommentare", async () => {
  const backend = twoWallsBackend();
  const threads = vi.spyOn(backend, "branchCommentThreads");
  await varianteWithoutWall002WithComment(backend);
  // On main there is no comment.
  expect(await within(await commentsPanel()).findByText("Keine Kommentare.")).toBeInTheDocument();

  await branchMenu("variante", "View auf Branch öffnen");
  await screen.findByRole("img", { name: VIEW });

  const panel = await commentsPanel();
  // Made in `variante`, the thread has a Branch ID (#456).
  const thread = await within(panel).findByRole("listitem", { name: "comment~VA-m23ynw" });
  expect(within(thread).getByText("Höhe prüfen")).toBeInTheDocument();
  expect(threads).toHaveBeenCalledWith("variante");
  // Only to look at: no field „Antwort“, no „Erledigt“.
  expect(within(thread).queryByRole("textbox", { name: "Antwort" })).toBeNull();
  expect(within(thread).queryByRole("button", { name: "Erledigt" })).toBeNull();
  // Back in the floor plan of main, the panel shows main again.
  fireEvent.click(tab("Grundriss Erdgeschoss · main"));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(await within(await commentsPanel()).findByText("Keine Kommentare.")).toBeInTheDocument();
});
