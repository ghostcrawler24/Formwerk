import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CompareModelScene, CompareScene, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { DEFAULT_COMPARE_COLORS } from "../src/workspace/CompareMode";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  switchToBranch,
} from "./branchSupport";
import { findToolButton } from "./shellButtons";

/*
 * Basis wählen und violett (#394) at Seam C: in the head of a view in the Compare Mode the
 * base is chosen, „Letzter Commit“ (the standard), a branch or a commit of the history; the
 * context menu of a commit in the history compares it with the state now. A view on another
 * branch compares that branch. The switch „Geändert violett“ shows a changed component only in
 * its new state, in violet; the head names base and subject.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

const VIEW = "Grundriss Erdgeschoss · variante";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus: in the Erdgeschoss wall-001 on y = 0 and wall-002 on y = 3, 4 m long. */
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
 * Musterhaus opened, with the branch `variante`, where wall-001 is 3 m high and wall-002 is
 * deleted, committed; `main` is current again and shows both walls. Returns the plan of the
 * Erdgeschoss.
 */
async function twoBranches(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  expect(
    (await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }])).status,
  ).toBe("ok");
  expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  expect((await backend.modelCommit("Höher, ohne wall-002", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/** The group „Vergleich“ in the head of the view whose drawing is `view`. */
function headOf(view: HTMLElement): HTMLElement {
  const container = view.closest(".floor-plan, .branch-floor-plan, .three-d-view, .branch-three-d-view") as HTMLElement;
  return within(container).getByRole("group", { name: "Vergleich" });
}

function compareSwitch(view: HTMLElement): HTMLElement {
  return within(headOf(view)).getByRole("button", { name: "Vergleich" });
}

/** The choice „Basis“ in the head of `view`, there while it compares. */
function baseChoice(view: HTMLElement): Promise<HTMLElement> {
  return within(headOf(view)).findByRole("combobox", { name: "Basis" });
}

/** The switch „Geändert violett“ in the head of `view`, there while it compares. */
function violetSwitch(view: HTMLElement): Promise<HTMLElement> {
  return within(headOf(view)).findByRole("button", { name: "Geändert violett" });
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

/** The colours the plan draws the lines of `entityId` in, each once. */
function lineColours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map(({ color }) => color))];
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

/** Opens the tab 3D with its button in the title bar. */
async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}

/** The part „Verlauf“ of the panel Git. */
function historyPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Verlauf",
  });
}

test("the base „Branch“ compares the Working Changes with the last commit of that branch, and the head names it", async () => {
  const backend = musterhausBackend();
  const plan = await twoBranches(backend);
  const compareScene = vi.spyOn(backend, "compareScene");
  fireEvent.click(compareSwitch(plan));
  const choice = await baseChoice(plan);
  expect(choice).toHaveValue("lastCommit");
  await within(headOf(plan)).findByText("Working Changes gegen Commit 0000000");
  // The branches with a commit and the commits of the history are offered.
  expect(within(choice).getByRole("group", { name: "Branch…" })).toBeInTheDocument();
  expect(within(choice).getByRole("group", { name: "Commit…" })).toBeInTheDocument();

  fireEvent.change(choice, { target: { value: "branch:variante" } });

  await within(headOf(plan)).findByText("Working Changes gegen Branch variante");
  expect(compareScene).toHaveBeenLastCalledWith(
    "storey-ground",
    { kind: "branch", name: "variante" },
    null,
  );
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
  expect(lineColours(plan, "wall-002")).toEqual([DEFAULT_COMPARE_COLORS.added]);
});

test("the base „Commit“ compares with a commit of the history", async () => {
  const backend = musterhausBackend();
  const plan = await twoBranches(backend);
  const compareScene = vi.spyOn(backend, "compareScene");
  const [variante] = await backend.history(0, 1).then((result) =>
    result.status === "ok" ? result.data : [],
  );
  expect(variante.title).toBe("Höher, ohne wall-002");
  fireEvent.click(compareSwitch(plan));
  const choice = await baseChoice(plan);
  await waitFor(() =>
    expect(within(choice).getByRole("option", { name: /Höher, ohne wall-002/ })).toBeInTheDocument(),
  );

  fireEvent.change(choice, { target: { value: `commit:${variante.id}` } });

  await waitFor(() =>
    expect(compareScene).toHaveBeenLastCalledWith(
      "storey-ground",
      { kind: "commit", id: variante.id },
      null,
    ),
  );
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
  expect(within(headOf(plan)).getByText(/^Working Changes gegen Commit /)).toBeInTheDocument();
});

test("„Mit aktuellem Stand vergleichen“ in the history compares the floor plan with that commit", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  const compareScene = vi.spyOn(backend, "compareScene");
  const [variante] = await backend.history(0, 1).then((result) =>
    result.status === "ok" ? result.data : [],
  );
  // Another tab is shown; the menu shows the floor plan again.
  await openThreeD();
  const row = await within(historyPart()).findByRole("button", { name: "Höher, ohne wall-002" });

  fireEvent.contextMenu(row);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Mit aktuellem Stand vergleichen" }));

  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  expect(await baseChoice(plan)).toHaveValue(`commit:${variante.id}`);
  await waitFor(() =>
    expect(compareScene).toHaveBeenLastCalledWith(
      "storey-ground",
      { kind: "commit", id: variante.id },
      null,
    ),
  );
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
});

/** A comparison with wall-001 changed, its old state from the commit. */
function changedWall(): CompareScene {
  const outline: [number, number][] = [
    [0, -0.1],
    [4, -0.1],
    [4, 0.1],
    [0, 0.1],
  ];
  return {
    baseCommitId: "a1b2c3d4e5f6",
    changes: [
      {
        entityId: "wall-001",
        entityKind: "object3d",
        name: "Wand",
        operation: "updated",
        hostId: null,
        deletedSubblocks: [],
        parameters: [],
        validation: "valid",
      },
    ],
    baseMeshes: [],
    baseOutlines: [{ entityId: "wall-001", kind: "cut", pen: 1, points: outline }],
    marks: [{ entityId: "wall-001", change: "changed" }],
  };
}

test("„Geändert violett“ shows a changed component only in its new state, in violet", async () => {
  const backend = musterhausBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  vi.spyOn(backend, "compareScene").mockResolvedValue({ status: "ok", data: changedWall() });
  fireEvent.click(compareSwitch(plan));
  await waitFor(() => expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-001"]));
  // By default, from the working environment: old and new overlaid.
  expect(await violetSwitch(plan)).toHaveAttribute("aria-pressed", "false");
  expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);

  fireEvent.click(await violetSwitch(plan));

  expect(await violetSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  await waitFor(() => expect(viewportContent(plan)?.comparison?.fromBase).toEqual([]));
  expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.changed]);

  fireEvent.click(await violetSwitch(plan));

  await waitFor(() => expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-001"]));
  expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);
});

test("without „Geändert als Überlagerung“ in the working environment a view starts violet", async () => {
  const backend = musterhausBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  vi.spyOn(backend, "compareScene").mockResolvedValue({ status: "ok", data: changedWall() });
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Geändert als Überlagerung" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());

  fireEvent.click(compareSwitch(plan));

  expect(await violetSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  await waitFor(() => expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.changed]));
  expect(viewportContent(plan)?.comparison?.fromBase).toEqual([]);
});

test("a view on another branch compares that branch with the last commit, without the Working Changes", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  const compareScene = vi.spyOn(backend, "compareScene");
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(compareSwitch(view));

  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "true");
  await within(headOf(view)).findByText("Branch variante gegen Commit 0000000");
  await waitFor(() =>
    expect(compareScene).toHaveBeenLastCalledWith(
      "storey-ground",
      { kind: "lastCommit" },
      "variante",
    ),
  );
  // wall-001 changed, wall-002 deleted on variante, from the commit of main.
  await waitFor(() => expect(viewportContent(view)?.comparison?.fromBase).toEqual(["wall-001", "wall-002"]));
  expect(lineColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);
  expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]);

  // Against a branch, the head names both.
  fireEvent.change(await baseChoice(view), { target: { value: "branch:main" } });
  await within(headOf(view)).findByText("Branch variante gegen Branch main");
});

test("in the Compare Mode the views on another branch have the button „Notizblock“ in their head too", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  const tab = screen.getByRole("tabpanel", { name: VIEW });
  expect(within(tab).queryByRole("button", { name: "Notizblock" })).toBeNull();

  fireEvent.click(compareSwitch(view));

  expect(await within(tab).findByRole("button", { name: "Notizblock" })).toBeInTheDocument();

  await openThreeD();
  await branchMenu("variante", "View auf Branch öffnen");
  const model = await screen.findByRole("img", { name: "3D · variante" });
  fireEvent.click(compareSwitch(model));
  const modelTab = screen.getByRole("tabpanel", { name: "3D · variante" });
  expect(await within(modelTab).findByRole("button", { name: "Notizblock" })).toBeInTheDocument();
});

test("a view on another branch compares only with the current branch or a commit, not with another branch", async () => {
  const backend = musterhausBackend();
  const plan = await twoBranches(backend);
  fireEvent.click(compareSwitch(plan));
  const offered = async (view: HTMLElement) => {
    const group = within(await baseChoice(view)).getByRole("group", { name: "Branch…" });
    return within(group).queryAllByRole("option").map((option) => option.textContent);
  };
  // The floor plan of the current branch offers every branch with a commit.
  await waitFor(async () => expect(await offered(plan)).toEqual(["main", "variante"]));
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });

  fireEvent.click(compareSwitch(view));

  await waitFor(async () => expect(await offered(view)).toEqual(["main"]));
  // The commits stay to choose.
  const choice = await baseChoice(view);
  await waitFor(() =>
    expect(within(choice).getByRole("option", { name: /Höher, ohne wall-002/ })).toBeInTheDocument(),
  );
});

test("„Vergleich“, „Geändert violett“ and „Notizblock“ in the head are symbols with a tooltip", async () => {
  const backend = musterhausBackend();
  const plan = await twoBranches(backend);
  fireEvent.click(compareSwitch(plan));
  await violetSwitch(plan);
  const tab = screen.getByRole("tabpanel", { name: "Grundriss Erdgeschoss · main" });

  for (const name of ["Vergleich", "Geändert violett", "Notizblock"]) {
    const button = within(tab).getByRole("button", { name });
    expect(button.textContent).toBe("");
    expect(button.getAttribute("title")).toMatch(new RegExp(`^${name}`));
  }
});

/** The note of the panel „Änderungen“ that the view shown changed nothing, once it is there. */
async function noChanges(): Promise<HTMLElement> {
  const panel = await screen.findByRole("region", { name: "Änderungen" });
  return within(panel).findByText("Keine Änderungen.");
}

test("the panel „Änderungen“ shows the comparison of the view on another branch shown; its rows select there and a click there marks them", async () => {
  const backend = musterhausBackend();
  const plan = await twoBranches(backend);
  // The floor plan of main compares too, without a change.
  fireEvent.click(compareSwitch(plan));
  expect(await noChanges()).toBeInTheDocument();
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });

  fireEvent.click(compareSwitch(view));

  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
  const panel = screen.getByRole("region", { name: "Änderungen" });
  expect(within(panel).getByText("Branch variante gegen Commit 0000000")).toBeInTheDocument();
  // wall-001 is there on variante: its row selects it in the view.
  fireEvent.click(within(panel).getByRole("button", { name: "Wand wall-001" }));
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]));
  await waitFor(() =>
    expect(
      within(panel).getByRole("button", { name: "Wand wall-001" }).closest("li"),
    ).toHaveAttribute("aria-current", "true"),
  );
  // Nothing changes on variante: Entf deletes nothing.
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  fireEvent.keyDown(document.body, { key: "Delete" });
  expect(deleteObjects).not.toHaveBeenCalled();
});

test("the panel „Änderungen“ shows the comparison of the 3D view shown, on another branch too", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  const main = await openThreeD();
  fireEvent.click(compareSwitch(main));
  expect(await noChanges()).toBeInTheDocument();
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "3D · variante" });

  fireEvent.click(compareSwitch(view));

  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
  const panel = screen.getByRole("region", { name: "Änderungen" });
  expect(within(panel).getByText("Branch variante gegen Commit 0000000")).toBeInTheDocument();
  // Back in the 3D view of main, its comparison again.
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  expect(await noChanges()).toBeInTheDocument();
});

/** A comparison of the 3D view with wall-001 changed. */
function changedModel(): CompareModelScene {
  const { baseCommitId, changes, marks } = changedWall();
  return {
    baseCommitId,
    changes,
    marks,
    baseMeshes: [
      {
        entityId: "wall-001",
        positions: [0, 0, 0, 4, 0, 0, 4, 0, 3],
        normals: [0, -1, 0, 0, -1, 0, 0, -1, 0],
        indices: [0, 1, 2],
        layerIndex: 0,
        surfaceId: null,
        wireframe: false,
        groups: [],
      },
    ],
  };
}

test("the 3D view chooses its base and „Geändert violett“ as the floor plan does", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  const compareModelScene = vi.spyOn(backend, "compareModelScene");
  const view = await openThreeD();
  fireEvent.click(compareSwitch(view));
  await waitFor(() =>
    expect(compareModelScene).toHaveBeenLastCalledWith({ kind: "lastCommit" }, null),
  );

  fireEvent.change(await baseChoice(view), { target: { value: "branch:variante" } });

  await within(headOf(view)).findByText("Working Changes gegen Branch variante");
  await waitFor(() =>
    expect(compareModelScene).toHaveBeenLastCalledWith({ kind: "branch", name: "variante" }, null),
  );

  compareModelScene.mockResolvedValue({ status: "ok", data: changedModel() });
  fireEvent.change(await baseChoice(view), { target: { value: "lastCommit" } });
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001"]));
  fireEvent.click(await violetSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual([]));
  expect(drawnColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.changed]);
});

test("the 3D view on another branch compares that branch with the last commit, as its floor plan does", async () => {
  const backend = musterhausBackend();
  await twoBranches(backend);
  const compareModelScene = vi.spyOn(backend, "compareModelScene");
  await openThreeD();
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "3D · variante" });
  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(compareSwitch(view));

  expect(compareSwitch(view)).toHaveAttribute("aria-pressed", "true");
  await within(headOf(view)).findByText("Branch variante gegen Commit 0000000");
  await waitFor(() =>
    expect(compareModelScene).toHaveBeenLastCalledWith({ kind: "lastCommit" }, "variante"),
  );
  // wall-001 changed, wall-002 deleted on variante, both drawn from the commit of main.
  await waitFor(() =>
    expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-001", "wall-002"]),
  );
  expect(drawnColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);

  fireEvent.change(await baseChoice(view), { target: { value: "branch:main" } });

  await within(headOf(view)).findByText("Branch variante gegen Branch main");
  await waitFor(() =>
    expect(compareModelScene).toHaveBeenLastCalledWith({ kind: "branch", name: "main" }, "variante"),
  );
  fireEvent.click(await violetSwitch(view));
  await waitFor(() => expect(modelViewportContent(view)?.comparison?.fromBase).toEqual(["wall-002"]));
  expect(drawnColours(view, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.changed]);
});
