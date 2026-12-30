import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { branchMenu, createBranch, expectCurrentBranch, switchToBranch } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Aus Branch übernehmen (#389): in der nur lesbaren View auf variante schickt „Auswahl in main
// übernehmen“ im Hinweisband und im Kontextmenü die Auswahl an den Kern; das Ergebnis ist ein
// Undo Step des aktuellen Branch. Strg+C kopiert in der View in die Zwischenablage der App,
// Strg+V fügt nur in einer bearbeitbaren View ein.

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

/** On the body of wall-001, beside its axis, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/**
 * Musterhaus opened, with the branch `variante`, where wall-001 is 3 m high, committed; `main` is
 * current again; the view on variante is open and shows wall-001 and wall-002.
 */
async function viewOnVariante(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  const height = await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
  expect(height.status).toBe("ok");
  expect((await backend.modelCommit("Höher", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: VIEW });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001", "wall-002"]));
  return view;
}

/** The point on the screen of `at` in `plan`, at the view it shows now. */
function pointOf(plan: HTMLElement, at: Metres) {
  return clientPoint(plan, at, viewportContent(plan)?.centre);
}

function undoButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

/** The height of wall-001 in the current branch, as the core holds it. */
async function heightOnMain(backend: MockBackendClient): Promise<unknown> {
  const values = await backend.objectParameters(["wall-001"]);
  return values.status === "ok"
    ? values.data.find((value) => value.key === "height")?.value
    : null;
}

test("„Auswahl in main übernehmen“ in the band sends the selection of the view and is an Undo Step of main", async () => {
  const backend = musterhausBackend();
  const takeOver = vi.spyOn(backend, "takeOverFromBranch");
  const view = await viewOnVariante(backend);
  const band = screen.getByRole("note");
  const button = await within(band).findByRole("button", { name: "Auswahl in main übernehmen" });
  expect(button).toBeDisabled();

  fireEvent.click(view, pointOf(view, ON_WALL_001));
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);

  await waitFor(() => expect(takeOver).toHaveBeenCalledExactlyOnceWith("variante", ["wall-001"]));
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Aus Branch übernehmen (Strg+Z)"),
  );
  expect(await heightOnMain(backend)).toBe(3);
  await expectCurrentBranch("main");
});

test("the context menu of a component in the view offers „Auswahl in main übernehmen“ and „Kopieren“", async () => {
  const backend = musterhausBackend();
  const takeOver = vi.spyOn(backend, "takeOverFromBranch");
  const view = await viewOnVariante(backend);

  fireEvent.contextMenu(view, { button: 2, ...pointOf(view, ON_WALL_001) });

  const menu = await screen.findByRole("menu");
  const entry = (name: string) => within(menu).getByRole("menuitem", { name });
  expect(entry("Kopieren")).not.toHaveAttribute("aria-disabled");
  expect(entry("Zu variante wechseln")).toBeInTheDocument();
  await waitFor(() =>
    expect(entry("Auswahl in main übernehmen")).not.toHaveAttribute("aria-disabled"),
  );
  fireEvent.click(entry("Auswahl in main übernehmen"));
  await waitFor(() => expect(takeOver).toHaveBeenCalledExactlyOnceWith("variante", ["wall-001"]));
});

test("a window whose wall main lacks is not taken over, with the core's message", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "takeOverFromBranch").mockResolvedValue({
    status: "error",
    error: { message: "Wand wall-003 fehlt in main; übernimm sie mit" },
  });
  const view = await viewOnVariante(backend);
  fireEvent.click(view, pointOf(view, ON_WALL_001));
  const button = within(screen.getByRole("note")).getByRole("button", {
    name: "Auswahl in main übernehmen",
  });
  await waitFor(() => expect(button).toBeEnabled());

  fireEvent.click(button);

  expect(await screen.findByText("Wand wall-003 fehlt in main; übernimm sie mit")).toBeInTheDocument();
});

test("after a refused take-over the view shows the new IDs of the branch, and the second try sends them (#682)", async () => {
  const backend = musterhausBackend();
  const view = await viewOnVariante(backend);
  const branchScene = backend.branchScene.bind(backend);
  const takeOver = vi.spyOn(backend, "takeOverFromBranch").mockImplementation(() => {
    // The core migrated the branch before the kernel refused.
    vi.spyOn(backend, "branchScene").mockImplementation(async (...of) => {
      const scene = JSON.stringify(await branchScene(...of));
      return JSON.parse(scene.replaceAll('"wall-001"', '"wall~VA-m23ynw"'));
    });
    return Promise.resolve({ status: "error", error: { message: "Abgelehnt" } });
  });
  const button = within(screen.getByRole("note")).getByRole("button", {
    name: "Auswahl in main übernehmen",
  });
  fireEvent.click(view, pointOf(view, ON_WALL_001));
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  await waitFor(() =>
    expect(viewportContent(view)?.objectIds).toEqual(["wall~VA-m23ynw", "wall-002"]),
  );
  expect(button).toBeDisabled();

  fireEvent.click(view, pointOf(view, ON_WALL_001));
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);

  await waitFor(() => expect(takeOver).toHaveBeenLastCalledWith("variante", ["wall~VA-m23ynw"]));
});

test("Strg+C in the view copies from variante, Strg+V pastes only in the view of main", async () => {
  const backend = musterhausBackend();
  const copy = vi.spyOn(backend, "branchCopyToClipboard");
  const paste = vi.spyOn(backend, "pasteFromClipboard");
  const view = await viewOnVariante(backend);
  fireEvent.click(view, pointOf(view, ON_WALL_001));
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]));

  fireEvent.keyDown(document.body, { key: "c", ctrlKey: true });
  await waitFor(() => expect(copy).toHaveBeenCalledExactlyOnceWith("variante", ["wall-001"]));
  fireEvent.keyDown(document.body, { key: "v", ctrlKey: true });
  expect(paste).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.keyDown(document.body, { key: "v", ctrlKey: true });

  await waitFor(() => expect(paste).toHaveBeenCalledExactlyOnceWith("storey-ground"));
  // A copy with a new ID, of wall-001 as variante has it.
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  expect(await heightOnMain(backend)).toBe(2.8);
});

/** The height of the wall `id` in the current branch, as the core holds it. */
async function heightOf(backend: MockBackendClient, id: string): Promise<unknown> {
  const values = await backend.objectParameters([id]);
  return values.status === "ok" ? values.data.find((value) => value.key === "height")?.value : null;
}

/**
 * #453, Stories 27 und 42: Eine Übernahme macht keinen Merge-Commit. Die übernommene Wand wird
 * danach in variante geändert; der spätere Merge des ganzen Branch erkennt sie als dasselbe
 * Bauteil, mit ihrem Stand zur Zeit der Übernahme als gemeinsamem Stand: kein Abbruch, die
 * Änderung kommt ohne Widerspruch an.
 */
test("a wall taken over into main and changed in its branch afterwards comes with the merge, no abort", async () => {
  const backend = musterhausBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  const created = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 6],
    end: [4, 6],
    parameters: [],
  });
  const wall = created.status === "ok" ? created.data.entries[0].entityId : "";
  expect(wall).toMatch(/^wall~/);
  expect((await backend.modelCommit("Neue Wand", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  const taken = await backend.takeOverFromBranch("variante", [wall]);
  expect(taken.status).toBe("ok");
  expect((await backend.modelCommit("Wand übernommen", "")).status).toBe("ok");
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  const higher = await backend.changeObjectParameters([wall], [{ key: "height", value: 3.5 }]);
  expect(higher.status).toBe("ok");
  expect((await backend.modelCommit("Neue Wand höher", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");

  await branchMenu("variante", "In main mergen");

  const tab = await screen.findByRole("region", { name: "Merge variante → main" });
  const merge = await backend.mergeState();
  const step2 = merge.status === "ok" ? (merge.data?.step2 ?? []) : [];
  expect(step2.map(({ key, conflicts }) => [key, conflicts.length])).toContainEqual(["chg:wall-003", 0]);
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 2/ }));
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await within(tab).findByRole("list", { name: "Ergebnis" });
  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Merge variante → main" })).toBeNull());
  expect(await heightOf(backend, "wall-003")).toBe(3.5);
});
