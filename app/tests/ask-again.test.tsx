import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ChangeResult, ErrorMessage, Result } from "../src/backend/BackendClient";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  gitPanel,
  switchToBranch,
  twoWallsBackend,
  varianteHigherWithoutWall002,
  varianteMovedWithoutWall002,
} from "./branchSupport";
import { baseChoice, compareSwitch, openThreeD } from "./compareSupport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Nach einem Fehler fragt der nächste Projektzustand neu (#620, #628, Seam C): die 3D-View eines
 * anderen Branches, die Ansichten eines Merges und jedes Panel, auch wenn der Zustand ihr Thema
 * nicht berührt. Je Zustand höchstens einmal, und nach einer Antwort nicht mehr.
 */

const NO = { status: "error", error: { message: "Das ging nicht." } } as const;

afterEach(() => {
  vi.restoreAllMocks();
});

/** Lets everything that only waits for answered promises go on. */
const settle = async () => {
  for (let round = 0; round < 3; round += 1) {
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));
  }
};

/** Lets the state after `change` arrive in the app, as the answer to a Rückgängig. */
async function bring(
  backend: MockBackendClient,
  change: () => Promise<Result<ChangeResult, ErrorMessage>>,
): Promise<void> {
  const answer = change();
  vi.spyOn(backend, "undo").mockImplementationOnce(() => answer);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  expect(await answer).toMatchObject({ status: "ok", data: { status: "accepted" } });
  await settle();
}

/** A change only the Notizblock asks anything after. */
const note = (backend: MockBackendClient) =>
  bring(backend, () => backend.createNote("Fenstermaße", "prüfen"));

/** „Aktualisieren“: a new state, in which nothing changed. */
async function refresh(): Promise<void> {
  // Behind the tab „Merge“ while a merge runs.
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(within(left).getByRole("tab", { name: "Git" }));
  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Aktualisieren" }));
  await settle();
}

// --- The views beside the project ----------------------------------------------------------------

test("the 3D view on a branch tells that its meshes cannot be fetched, and tries once more with each new state", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await openThreeD();
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."))
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));

  await branchMenu("variante", "View auf Branch öffnen");

  const view = await screen.findByRole("img", { name: "3D · variante" });
  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  await settle();
  expect(meshes).toHaveBeenCalledTimes(1);

  await note(backend);
  expect(meshes).toHaveBeenCalledTimes(2);
  expect(modelViewportContent(view)?.objectIds).toEqual([]);

  await note(backend);
  expect(modelViewportContent(view)?.objectIds).toEqual(["wall-001"]);
  expect(meshes).toHaveBeenCalledTimes(3);

  await note(backend);
  expect(meshes).toHaveBeenCalledTimes(3);
});

test("a view on a branch the core refused once is there after the next state", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const plan = vi.spyOn(backend, "branchScene").mockResolvedValueOnce(NO);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  expect(await screen.findByRole("alert")).toHaveTextContent("Das ging nicht.");

  await note(backend);

  expect(screen.queryByRole("alert")).toBeNull();
  expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]);
  plan.mockClear();
  await note(backend);
  expect(plan).not.toHaveBeenCalled();
});

test("the floor plan on a branch tells that its triangles cannot be fetched, and is drawn after the next state", async () => {
  const backend = twoWallsBackend();
  await varianteMovedWithoutWall002(backend);
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));

  await branchMenu("variante", "View auf Branch öffnen");

  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  await settle();
  expect(meshes).toHaveBeenCalledTimes(1);
  expect(viewportContent(plan)?.objectIds).toEqual([]);

  await note(backend);
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(meshes).toHaveBeenCalledTimes(2);

  await note(backend);
  expect(meshes).toHaveBeenCalledTimes(2);
});

test("a comparison of a floor plan whose triangles could not be fetched is drawn after the next state", async () => {
  const backend = twoWallsBackend();
  const plan = await varianteMovedWithoutWall002(backend);
  fireEvent.click(compareSwitch(plan));
  await waitFor(() => expect(viewportContent(plan)?.comparison).not.toBeNull());
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));

  fireEvent.change(await baseChoice(plan), { target: { value: "branch:variante" } });

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  await settle();
  expect(meshes).toHaveBeenCalledTimes(1);
  expect(viewportContent(plan)?.comparison?.fromBase).toEqual([]);

  await note(backend);

  expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-001"]);
  expect(meshes).toHaveBeenCalledTimes(2);
});

const INCOMING = "variante (hereinkommend)";

test("the floor plans of a merge whose triangles could not be fetched are drawn after the next state", async () => {
  const backend = twoWallsBackend();
  await varianteMovedWithoutWall002(backend);
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));

  const scene = vi.spyOn(backend, "mergeScene");

  await branchMenu("variante", "In main mergen");

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  await settle();
  expect(meshes).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("img", { name: `Grundriss ${INCOMING}` })).toBeNull();

  await refresh();

  const plan = screen.getByRole("img", { name: `Grundriss ${INCOMING}` });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(meshes).toHaveBeenCalledTimes(2);
  // The scene too: the core only has the meshes of what it drew last.
  expect(scene).toHaveBeenCalledTimes(2);
});

test("the 3D view of a merge whose meshes could not be fetched is drawn after the next state", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const meshes = vi
    .spyOn(backend, "meshes")
    .mockRejectedValueOnce(new Error("Die Mesh-Daten sind unvollständig."));
  const model = vi.spyOn(backend, "mergeModelScene");
  await branchMenu("variante", "In main mergen");
  // Only higher, wall-001 has the floor plan of the project: nothing to fetch yet.
  await screen.findByRole("img", { name: `Grundriss ${INCOMING}` });
  expect(meshes).not.toHaveBeenCalled();

  const view = screen.getByRole("group", { name: INCOMING });
  fireEvent.change(within(view).getByRole("combobox", { name: "Ansicht" }), {
    target: { value: "3d" },
  });

  expect(await screen.findByRole("alert")).toHaveTextContent("Die Mesh-Daten sind unvollständig.");
  await settle();
  expect(meshes).toHaveBeenCalledTimes(1);
  expect(within(view).queryByRole("img", { name: `3D ${INCOMING}` })).toBeNull();

  await refresh();

  const drawn = within(view).getByRole("img", { name: `3D ${INCOMING}` });
  expect(modelViewportContent(drawn)?.deletedIds).toEqual(["wall-002"]);
  expect(meshes).toHaveBeenCalledTimes(2);
  expect(model).toHaveBeenCalledTimes(2);
});

test("a merge tells why the core gives no floor plan or 3D view, and asks once more with each new state", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  const scene = vi
    .spyOn(backend, "mergeScene")
    .mockResolvedValueOnce(NO)
    .mockResolvedValueOnce(NO);
  await branchMenu("variante", "In main mergen");

  const view = await screen.findByRole("group", { name: INCOMING });
  expect(await within(view).findByRole("alert")).toHaveTextContent("Das ging nicht.");
  await settle();
  expect(scene).toHaveBeenCalledTimes(1);
  await refresh();
  expect(scene).toHaveBeenCalledTimes(2);
  expect(within(view).getByRole("alert")).toHaveTextContent("Das ging nicht.");

  await refresh();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.getByRole("img", { name: `Grundriss ${INCOMING}` })).toBeInTheDocument();
  await refresh();
  expect(scene).toHaveBeenCalledTimes(3);

  const model = vi.spyOn(backend, "mergeModelScene").mockResolvedValueOnce(NO);
  fireEvent.change(within(view).getByRole("combobox", { name: "Ansicht" }), {
    target: { value: "3d" },
  });
  expect(await within(view).findByRole("alert")).toHaveTextContent("Das ging nicht.");

  await refresh();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(within(view).getByRole("img", { name: `3D ${INCOMING}` })).toBeInTheDocument();
  expect(model).toHaveBeenCalledTimes(2);
});

// --- The panels ----------------------------------------------------------------------------------

/** Musterhaus with wall-001 and wall-002, opened. */
async function open(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await settle();
  return plan;
}

/** The questions of the panels to the core. */
const QUESTIONS = [
  "componentList",
  "branches",
  "history",
  "remote",
  "remoteOnGithub",
  "commentThreads",
  "notes",
] as const;

test.each(QUESTIONS)(
  "„%s“ failed: the next state asks again whatever it changed, and no more once answered",
  async (method) => {
    const backend = twoWallsBackend();
    let fails = true;
    const real = (backend[method] as () => Promise<unknown>).bind(backend);
    const asked = vi
      .spyOn(backend, method)
      .mockImplementation((() => (fails ? Promise.resolve(NO) : real())) as never);
    await open(backend);
    // A state that changes nothing of the answers.
    const unrelated = () =>
      method === "notes"
        ? bring(backend, () => backend.moveObjects(["wall-001"], [0, 1]))
        : note(backend);
    asked.mockClear();
    await settle();
    expect(asked).not.toHaveBeenCalled();

    await unrelated();
    const once = asked.mock.calls.length;
    expect(once).toBeGreaterThan(0);
    await settle();
    expect(asked).toHaveBeenCalledTimes(once);

    fails = false;
    asked.mockClear();
    await unrelated();
    expect(asked).toHaveBeenCalled();
    asked.mockClear();
    await unrelated();
    expect(asked).not.toHaveBeenCalled();
  },
);

test("the infobox of a wall whose values the core could not give shows them after the next state", async () => {
  const backend = twoWallsBackend();
  const plan = await open(backend);
  vi.spyOn(backend, "objectParameters").mockResolvedValueOnce(NO);
  vi.spyOn(backend, "cadAttributes").mockResolvedValueOnce(NO);
  fireEvent.click(
    plan,
    clientPoint(plan, { x: 2, y: 0.04 }, viewportContent(plan)?.centre),
  );
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await settle();
  const banner = within(screen.getByRole("banner"));
  expect(banner.queryByRole("textbox", { name: "Dicke" })).toBeNull();

  await note(backend);

  expect(banner.getByRole("textbox", { name: "Dicke" })).toBeInTheDocument();
  expect(backend.cadAttributes).toHaveBeenCalledTimes(2);
});

test("a branch laid over a floor plan the core refused once is drawn after the next state", async () => {
  const backend = twoWallsBackend();
  const plan = await varianteHigherWithoutWall002(backend);
  const scene = vi.spyOn(backend, "branchScene").mockResolvedValueOnce(NO);
  const overlays = await screen.findByRole("group", { name: "Überlagern" });
  fireEvent.click(within(overlays).getByRole("checkbox", { name: "variante" }));
  await waitFor(() => expect(scene).toHaveBeenCalledTimes(1));
  await settle();
  expect(viewportContent(plan)?.overlays).toEqual([]);

  await note(backend);

  expect(viewportContent(plan)?.overlays).toHaveLength(1);
});

test("only the overlaid branch without a plan is asked for again, the plans of the others stay", async () => {
  const backend = twoWallsBackend();
  const plan = await varianteHigherWithoutWall002(backend);
  await createBranch("skizze");
  await expectCurrentBranch("skizze");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  const answer = backend.branchScene.bind(backend);
  // „skizze“ lacks the Storey: the core refuses it every time.
  const scene = vi
    .spyOn(backend, "branchScene")
    .mockImplementation(async (branch, ...rest) =>
      branch === "skizze" ? NO : answer(branch, ...rest),
    );
  const overlays = await screen.findByRole("group", { name: "Überlagern" });
  fireEvent.click(within(overlays).getByRole("checkbox", { name: "variante" }));
  fireEvent.click(within(overlays).getByRole("checkbox", { name: "skizze" }));
  await waitFor(() => expect(viewportContent(plan)?.overlays).toHaveLength(1));
  await settle();
  const shown = viewportContent(plan)?.overlays;
  scene.mockClear();

  await note(backend);
  await note(backend);

  expect(scene.mock.calls.map(([branch]) => branch)).toEqual(["skizze", "skizze"]);
  expect(viewportContent(plan)?.overlays).toEqual(shown);

  // Another choice asks for all of it again.
  scene.mockClear();
  fireEvent.click(within(overlays).getByRole("checkbox", { name: "skizze" }));
  await settle();
  expect(scene.mock.calls.map(([branch]) => branch)).toEqual(["variante"]);
  expect(viewportContent(plan)?.overlays).toHaveLength(1);
});
