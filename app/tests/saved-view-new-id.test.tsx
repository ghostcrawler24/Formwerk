import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ErrorMessage, ProjectState, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { createBranch, expectCurrentBranch, switchToBranch } from "./branchSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";

// Eine Saved View und ihr Branch (#579): Bekommt sie in einem Merge eine andere ID, bleibt ihr Tab
// offen, vorn und ungespeichert. Gibt es sie auf dem anderen Branch nicht, fragt Formwerk vor dem
// Wechsel, was mit dem Ungespeicherten geschieht.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ASKED = "Ungespeichertes in Saved Views";

afterEach(() => {
  vi.restoreAllMocks();
});

async function ok<T>(result: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const answer = await result;
  if (answer.status === "error") {
    throw new Error(answer.error.message);
  }
  return answer.data;
}

/**
 * Musterhaus with the Saved View „Umbau“ of `main` and „Dach“ of the branch `variante`, which is
 * the current one, `merged` into `main` before or not; „Dach“ is open and shown at 1:10, unsaved.
 */
async function openDach(merged: boolean): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  project.savedViews = [mockSavedView("saved-view-001", "Umbau", "view-001", 50)];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  await ok(backend.createSavedView({ viewId: "view-001", name: "Dach", scale: 50 }));
  await ok(backend.modelCommit("Dach", ""));
  await switchToBranch("main");
  await expectCurrentBranch("main");
  if (merged) {
    await ok(backend.mergeStart("variante"));
    await finishMerge(backend);
  }
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  await showLeftPanels();
  const navigator = await screen.findByRole("region", { name: "Navigator" });
  fireEvent.doubleClick(await within(navigator).findByRole("button", { name: /^Dach 1:50/ }));
  await screen.findByRole("img", { name: "Dach" });
  fireEvent.change(paperScale(), { target: { value: "10" } });
  await waitFor(() => expect(shownTab()).toHaveAccessibleName("Dach · variante ungespeichert"));
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(within(left).getByRole("tab", { name: "Git" }));
  return backend;
}

async function finishMerge(backend: MockBackendClient): Promise<void> {
  await ok(backend.mergeKeepAll());
  await ok(backend.mergeTakeAllWithoutConflict());
  await ok(backend.mergeFinish());
}

function paperScale(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByRole("combobox", { name: "Maßstab" });
}

/** The tab of the middle that is shown. */
function shownTab(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("tab", { selected: true });
}

/** The question before the switch. */
function question(): Promise<HTMLElement> {
  return screen.findByRole("dialog", { name: ASKED });
}

function press(dialog: HTMLElement, name: string): void {
  fireEvent.click(within(dialog).getByRole("button", { name }));
}

test("a Saved View that has its Main ID on the other branch stays open, shown and unsaved over the switch, without a question", async () => {
  await openDach(true);

  await switchToBranch("main");

  await waitFor(() => expect(shownTab()).toHaveAccessibleName("Dach · main ungespeichert"));
  expect(paperScale()).toHaveDisplayValue("1:10");
  expect(screen.queryByRole("dialog", { name: ASKED })).toBeNull();
});

test("a Saved View the other branch lacks is asked for before the switch; „Abbrechen“ keeps everything, „Verwerfen und wechseln“ goes", async () => {
  await openDach(false);

  await switchToBranch("main");
  const asked = await question();
  expect(asked).toHaveTextContent(
    "Die Saved View „Dach“ gibt es auf „main“ nicht. Was in ihr ungespeichert ist, geht beim Wechsel verloren.",
  );
  press(asked, "Abbrechen");

  expect(screen.queryByRole("dialog", { name: ASKED })).toBeNull();
  await expectCurrentBranch("variante");
  expect(shownTab()).toHaveAccessibleName("Dach · variante ungespeichert");

  await switchToBranch("main");
  press(await question(), "Verwerfen und wechseln");

  await expectCurrentBranch("main");
  expect(screen.queryByRole("dialog", { name: ASKED })).toBeNull();
  expect(screen.queryByRole("tab", { name: /^Dach/ })).toBeNull();
});

test("„Erst speichern“ saves the Saved View on its branch, where it is a Working Change the switch asks for next", async () => {
  const backend = await openDach(false);

  await switchToBranch("main");
  press(await question(), "Erst speichern");

  await screen.findByRole("dialog", { name: "Du hast Änderungen, die nicht committet sind" });
  expect(shownTab()).toHaveAccessibleName("Dach · variante");
  const changes = await act(() => ok(backend.workingChanges()));
  expect(changes.entries).toHaveLength(1);
  expect((await ok(backend.projectState())).savedViews?.[1].saved.scale).toBe(10);
});

test("„Abbrechen“ while „Erst speichern“ still saves stops the switch", async () => {
  const backend = await openDach(false);
  const real = backend.saveSavedView.bind(backend);
  let goOn: () => void = () => {};
  vi.spyOn(backend, "saveSavedView").mockImplementation(async (id) => {
    await new Promise<void>((resolve) => {
      goOn = resolve;
    });
    return real(id);
  });
  const switched = vi.spyOn(backend, "switchBranch");

  await switchToBranch("main");
  const asked = await question();
  press(asked, "Erst speichern");
  press(asked, "Abbrechen");
  await act(async () => goOn());

  await waitFor(() => expect(shownTab()).toHaveAccessibleName("Dach · variante"));
  expect(switched).not.toHaveBeenCalled();
  await expectCurrentBranch("variante");
  expect(screen.queryByRole("dialog")).toBeNull();
});

/** `state` after a merge that moved the Saved View `from` to the ID `to`, without an alias. */
function withMoved(state: ProjectState, from: string, to: string): ProjectState {
  return {
    ...state,
    savedViews: state.savedViews?.map((view) => (view.id === from ? { ...view, id: to } : view)),
    viewScenes: state.viewScenes?.map((scene) =>
      scene.viewId === from ? { ...scene, viewId: to } : scene,
    ),
    movedIds: [{ from, to }],
  };
}

/**
 * Before the next setting of a view the project became `merged`: the answer does not fit to the
 * state the UI has (#666), which reads that one.
 */
function mergesMeanwhile(backend: MockBackendClient, merged: ProjectState): void {
  const change = backend.changeSavedView.bind(backend);
  vi.spyOn(backend, "changeSavedView").mockImplementationOnce(async (id, settings) => {
    const answer = await change(id, settings);
    vi.spyOn(backend, "projectState").mockResolvedValueOnce({ status: "ok", data: merged });
    return answer.status === "ok"
      ? { status: "ok", data: { ...answer.data, basedOn: answer.data.basedOn + 1 } }
      : answer;
  });
}

test("a Saved View whose ID a merge moved stays open and shown, and selected in the Navigator with its settings", async () => {
  const backend = await openDach(false);
  await showLeftPanels();
  const navigator = screen.getByRole("region", { name: "Navigator" });
  const dach = () => within(navigator).getByRole("button", { name: /^Dach 1:50/ });
  fireEvent.click(dach());
  within(navigator).getByRole("region", { name: "Einstellungen" });
  const state = await ok(backend.projectState());
  const id = state.savedViews?.find(({ name }) => name === "Dach")?.id ?? "";
  mergesMeanwhile(backend, withMoved(state, id, "saved-view-009"));

  fireEvent.change(paperScale(), { target: { value: "20" } });

  await waitFor(() => expect(dach()).toHaveAttribute("aria-current", "true"));
  expect(shownTab()).toHaveAccessibleName("Dach · variante ungespeichert");
  expect(dach()).toHaveAttribute("aria-pressed", "true");
  expect(within(navigator).getByRole("region", { name: "Einstellungen" })).toBeInTheDocument();
});

test("the View chosen in the Navigator stays chosen when a merge moves the ID of the Saved View shown", async () => {
  const backend = await openDach(false);
  await showLeftPanels();
  const navigator = screen.getByRole("region", { name: "Navigator" });
  fireEvent.click(within(navigator).getByRole("button", { name: "3D" }));
  const overrides = within(navigator).getByRole("region", { name: "View Overrides" });
  expect(overrides).toHaveTextContent("3D hat keine View Overrides.");
  const state = await ok(backend.projectState());
  const id = state.savedViews?.find(({ name }) => name === "Dach")?.id ?? "";
  mergesMeanwhile(backend, withMoved(state, id, "saved-view-009"));

  fireEvent.change(paperScale(), { target: { value: "20" } });

  await waitFor(() =>
    expect(within(navigator).getByRole("button", { name: /^Dach 1:50/ })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
  expect(overrides).toHaveTextContent("3D hat keine View Overrides.");
});
