import { act, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { useState, type ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  ChangeResult,
  ErrorMessage,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { IDLE } from "../src/backend/BackendGuard";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { receivedState, takeUnshown } from "../src/profile";
import { ProjectProvider, useProject, useProjectEffect } from "../src/project/ProjectContext";
import { ProjectStore } from "../src/project/ProjectStore";
import { ModelViewport, Viewport, modelViewportContent, viewportContent } from "../src/viewport";
import { useSelection } from "../src/workspace/Selection";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Der Projekt-Store (#627, Seam C): Der Zustand liegt außerhalb von React. Was nach einer Änderung
 * gleich blieb, bleibt dasselbe Objekt, und nur was sich änderte, rendert: die Ansichten ohne den
 * Rahmen des Workspace.
 */

/** Wie oft der Workspace seinen Rahmen, die Shell, gerendert hat. */
const frame = vi.hoisted(() => ({ renders: 0 }));

vi.mock("../src/layout/Shell", async (importOriginal) => {
  const { Shell } = await importOriginal<typeof import("../src/layout/Shell")>();
  return {
    Shell: (props: Parameters<typeof Shell>[0]) => {
      frame.renders += 1;
      return <Shell {...props} />;
    },
  };
});

const FOLDER = "C:\\Projekte\\Musterhaus";
const OTHER_FOLDER = "C:\\Projekte\\Gartenhaus";

beforeEach(() => {
  frame.renders = 0;
  performance.clearMeasures();
  takeUnshown();
});

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0) and wall-002 from (2, 0) to
 * (4, 0), on the Obergeschoss wall-003; and Gartenhaus with one wall.
 */
function backendWithTwo(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const other = mockProject(OTHER_FOLDER, "Gartenhaus");
  other.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-009", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [
      { folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
      { folder: OTHER_FOLDER, name: "Gartenhaus", lastOpened: "2026-10-17T09:30:00Z" },
    ],
    folders: { [FOLDER]: { project }, [OTHER_FOLDER]: { project: other } },
  });
}

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** `state` as it comes from the core: anew from JSON, and nobody may change it. */
function fromJson(state: ProjectState): ProjectState {
  return frozen(JSON.parse(JSON.stringify(state)) as ProjectState);
}

function frozen<T>(value: T): T {
  if (typeof value === "object" && value !== null) {
    Object.values(value).forEach(frozen);
    Object.freeze(value);
  }
  return value;
}

const storeOf = (state: ProjectState, holds: (state: ProjectState) => boolean = () => true) =>
  new ProjectStore(state, { holds }, IDLE);

const inStore =
  (store: ProjectStore) =>
  ({ children }: { children: ReactNode }) => (
    <ProjectProvider store={store}>{children}</ProjectProvider>
  );

/** Lets everything that only waits for answered promises go on. */
const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));

// --- The store ---------------------------------------------------------------------------------

test("what a change leaves equal stays the same object, although the state comes anew from JSON", async () => {
  const backend = backendWithTwo();
  const store = storeOf(fromJson(ok(await backend.openProject(FOLDER))));
  const before = store.project;
  const state = fromJson(ok(await backend.moveObjects(["wall-002"], [0, 1])).state);

  store.take(state);

  const { project } = store;
  expect(project).toEqual(state);
  expect(project).not.toBe(before);
  expect(project.units).toBe(before.units);
  expect(project.storeys).toBe(before.storeys);
  expect(project.scenes[1]).toBe(before.scenes[1]);
  expect(project.allStoreysScene).not.toBe(before.allStoreysScene);
  const [ground, groundBefore] = [project.scenes[0]!, before.scenes[0]!];
  expect(ground).not.toBe(groundBefore);
  const wall = (scene: typeof ground, id: string) => scene.walls.find((w) => w.entityId === id);
  expect(wall(ground, "wall-002")).not.toBe(wall(groundBefore, "wall-002"));
  expect(wall(ground, "wall-001")).toBe(wall(groundBefore, "wall-001"));
  const linesOf = (scene: typeof ground, id: string) =>
    scene.lines.filter((line) => line.entityId === id);
  expect(linesOf(ground, "wall-001").length).toBeGreaterThan(0);
  linesOf(ground, "wall-001").forEach((line, index) =>
    expect(line).toBe(linesOf(groundBefore, "wall-001")[index]),
  );
});

test("an equal state is another object with the same parts", async () => {
  const state = ok(await backendWithTwo().openProject(FOLDER));
  const store = storeOf(fromJson(state));
  const before = store.project;

  store.take(fromJson(state));

  expect(store.project).not.toBe(before);
  for (const name of Object.keys(before) as (keyof ProjectState)[]) {
    expect(store.project[name]).toBe(before[name]);
  }
});

test("over a sequence of changes the store always has exactly the state of the core", async () => {
  const backend = backendWithTwo();
  const store = storeOf(fromJson(ok(await backend.openProject(FOLDER))));
  const changes: (() => Promise<Result<ChangeResult, ErrorMessage>>)[] = [
    () => backend.moveObjects(["wall-001"], [0, 2]),
    () => backend.deleteObjects(["wall-001"]),
    () => backend.changeAiAccess(["wall-002"], "locked"),
    () => backend.undo(),
    () => backend.undo(),
    () => backend.moveToStoreys(["wall-001"], ["storey-upper"], false),
    () => backend.createNote("Fenster", "Maße prüfen"),
    () => backend.undo(),
    () => backend.redo(),
  ];

  for (const change of changes) {
    const state = fromJson(ok(await change()).state);
    store.take(state);
    expect(store.project).toEqual(state);
  }
  const filtered = fromJson(ok(await backend.chooseRenovationFilter("demolitionAndExisting")));
  store.take(filtered);
  expect(store.project).toEqual(filtered);
});

test("what no Plan Key and no Mesh Key covers is taken from the new state", async () => {
  const state = fromJson(ok(await backendWithTwo().openProject(FOLDER)));
  const store = storeOf(state);
  const [ground, upper] = state.scenes;
  const changed: ProjectState = {
    ...state,
    scenes: [
      {
        ...ground!,
        meshes: ground!.meshes.map((mesh) => ({ ...mesh, wireframe: true, locked: true })),
        walls: [...ground!.walls].reverse(),
        planKeys: [...ground!.planKeys!].reverse(),
        lines: [...ground!.lines].reverse(),
        renovationColors: [{ status: "existing", color: "#00ff00", entityIds: ["wall-001"] }],
      } as ProjectState["scenes"][number],
      upper!,
    ],
  };

  store.take(fromJson(changed));

  expect(store.project).toEqual(changed);
});

test("a field the store does not know keeps its equal parts too, also scenes of single views", async () => {
  const state = ok(await backendWithTwo().openProject(FOLDER));
  const withViews = (note: string) =>
    fromJson({
      ...state,
      viewScenes: [
        { viewId: "a", scene: state.scenes[0] },
        { viewId: "b", scene: state.scenes[1], note },
      ],
    } as ProjectState);
  const viewsOf = (project: ProjectState) =>
    (project as unknown as { viewScenes: { scene: unknown; note?: string }[] }).viewScenes;
  const store = storeOf(withViews("alt"));
  const before = viewsOf(store.project);

  store.take(withViews("neu"));

  const after = viewsOf(store.project);
  expect(after[0]).toBe(before[0]);
  expect(after[1]!.note).toBe("neu");
  expect(after[1]!.scene).toBe(before[1]!.scene);
});

test("a state of another project or without its meshes changes nothing", async () => {
  const backend = backendWithTwo();
  const state = ok(await backend.openProject(FOLDER));
  let complete = true;
  const store = storeOf(state, () => complete);
  const heard = vi.fn();
  store.subscribe(heard);

  store.take({ ...state, folder: OTHER_FOLDER });
  complete = false;
  store.take({ ...state, name: "Unvollständig" });

  expect(store.project).toBe(state);
  expect(heard).not.toHaveBeenCalled();
});

test("a component renders only when its part changed, also one it puts together itself", async () => {
  const backend = backendWithTwo();
  const store = storeOf(fromJson(ok(await backend.openProject(FOLDER))));
  let renders = 0;
  const { result } = renderHook(
    () => {
      renders += 1;
      return useProject((project) => ({
        upper: project.scenes[1]!.walls.map((wall) => wall.entityId),
      }));
    },
    { wrapper: inStore(store) },
  );
  const first = result.current;
  renders = 0;

  const moved = ok(await backend.moveObjects(["wall-001"], [0, 1])).state;
  act(() => store.take(fromJson(moved)));
  expect(renders).toBe(0);

  const deleted = ok(await backend.deleteObjects(["wall-003"])).state;
  act(() => store.take(fromJson(deleted)));
  expect(renders).toBe(1);
  expect(first).toEqual({ upper: ["wall-003"] });
  expect(result.current).toEqual({ upper: [] });
});

test("a render React starts over gets the same part, so that one that follows it ends", async () => {
  const backend = backendWithTwo();
  const store = storeOf(fromJson(ok(await backend.openProject(FOLDER))));
  const { result } = renderHook(
    () => {
      // As a selection follows its scene: a state set while rendering starts the render over.
      const part = useProject((project) => ({ scene: project.scenes[0]!, name: project.name }));
      const [seen, setSeen] = useState(part);
      if (seen !== part) {
        setSeen(part);
      }
      return seen;
    },
    { wrapper: inStore(store) },
  );

  const moved = fromJson(ok(await backend.moveObjects(["wall-001"], [0, 1])).state);
  act(() => store.take(moved));

  expect(result.current).toEqual({ scene: moved.scenes[0], name: "Musterhaus" });
});

test("a question to the core is asked once per state, after its render, without rendering", async () => {
  const state = fromJson(ok(await backendWithTwo().openProject(FOLDER)));
  const store = storeOf(state);
  const asked: string[] = [];
  const stopped: string[] = [];
  let renders = 0;
  const { unmount } = renderHook(
    () => {
      renders += 1;
      const name = useProject((project) => project.name);
      useProjectEffect(() => {
        asked.push(name);
        return () => void stopped.push(name);
      }, [name]);
    },
    { wrapper: inStore(store) },
  );
  renders = 0;

  store.take(fromJson({ ...state, undo: "Notiz anlegen" }));
  await settle();
  expect(asked).toEqual(["Musterhaus", "Musterhaus"]);
  expect(renders).toBe(0);

  act(() => store.take(fromJson({ ...state, name: "Umbenannt" })));
  await settle();
  expect(asked).toEqual(["Musterhaus", "Musterhaus", "Umbenannt"]);
  expect(stopped).toEqual(["Musterhaus", "Musterhaus"]);

  unmount();
  store.take(fromJson(state));
  await settle();
  expect(asked).toHaveLength(3);
});

test("new components the view does not show are not selected, also if its scene stays the same", async () => {
  const state = fromJson(ok(await backendWithTwo().openProject(FOLDER)));
  const store = storeOf(state);
  const { result } = renderHook(
    () => useSelection(useProject((project) => project.scenes[0]!)),
    { wrapper: inStore(store) },
  );

  // As „Einfügen“ does: the state of the change, and at once its components.
  act(() => {
    store.take(fromJson({ ...state, undo: "Einfügen" }));
    result.current.selectNew(["wall-hidden"]);
  });
  await settle();

  expect([...result.current.ids]).toEqual([]);
});

// --- With the whole UI -------------------------------------------------------------------------

const CENTRE: Metres = { x: 2, y: 0 };
/** Where wall-002 lies after {@link moveWall002}. */
const MOVED = -0.619;

async function open(name = "Musterhaus"): Promise<HTMLElement> {
  fireEvent.click(await screen.findByRole("button", { name: new RegExp(name) }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  // Until the branches named the tabs, the frame renders.
  await screen.findByRole("tab", { name: /^3D · / });
  await settle();
  return plan;
}

const clickAt = (plan: HTMLElement, point: Metres) =>
  fireEvent.click(plan, clientPoint(plan, point, CENTRE));

/** Selects wall-002 on its body and moves it with two more clicks. */
function moveWall002(plan: HTMLElement): void {
  clickAt(plan, { x: 3, y: -0.03125 });
  clickAt(plan, { x: 2.50625, y: 0.1 });
  clickAt(plan, { x: 3.03125, y: -0.51875 });
}

const undoKey = () => fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

/** Lets the next Rückgängig be answered by `answer` instead. */
function undoAs(
  backend: MockBackendClient,
  answer: () => Promise<Result<ChangeResult, ErrorMessage>>,
) {
  return vi.spyOn(backend, "undo").mockImplementationOnce(answer);
}

test("a change draws the floor plan and the 3D view anew without rendering the frame of the workspace", async () => {
  const backend = backendWithTwo();
  render(<App backend={backend} />);
  const plan = await open();
  const setPlan = vi.spyOn(Viewport.prototype, "setScene");
  const setModel = vi.spyOn(ModelViewport.prototype, "setScene");
  frame.renders = 0;

  moveWall002(plan);
  await waitFor(() =>
    expect(setPlan.mock.calls.at(-1)?.[0].walls?.[1]?.axis[0][1]).toBeCloseTo(MOVED),
  );
  await settle();
  expect(setPlan).toHaveBeenCalledOnce();
  expect(frame.renders).toBe(0);

  fireEvent.click(screen.getByRole("tab", { name: /^3D · / }));
  await screen.findByRole("img", { name: "3D" });
  await settle();
  const moved = setModel.mock.calls.at(-1)![0];
  setModel.mockClear();
  frame.renders = 0;

  undoKey();
  await waitFor(() => expect(setModel).toHaveBeenCalledOnce());
  await settle();
  const keyOf = (scene: typeof moved) =>
    scene.meshes.find(({ entityId }) => entityId === "wall-002")!.meshKey;
  expect(keyOf(setModel.mock.calls[0]![0])).not.toBe(keyOf(moved));
  expect(setModel).toHaveBeenCalledOnce();
  expect(frame.renders).toBe(0);
});

test("a state with the same scenes reaches the panels, and no view draws anew", async () => {
  const backend = backendWithTwo();
  render(<App backend={backend} />);
  moveWall002(await open());
  const banner = within(screen.getByRole("banner"));
  await waitFor(() => expect(banner.getByRole("button", { name: "Rückgängig" })).toBeEnabled());
  await settle();
  const setPlan = vi.spyOn(Viewport.prototype, "setScene");
  const threads = vi.spyOn(backend, "commentThreads");
  frame.renders = 0;
  const sent = { command: "undo", start: performance.now() };
  undoAs(backend, async () => {
    const answer = await backend.createNote("Fenster", "Maße prüfen");
    receivedState(sent);
    return answer;
  });

  undoKey();

  await waitFor(() =>
    expect(banner.getByRole("button", { name: "Rückgängig" }).title).toContain("Notiz"),
  );
  await settle();
  expect(setPlan).not.toHaveBeenCalled();
  expect(frame.renders).toBe(0);
  // What the state does not hold is asked anew all the same.
  expect(threads).toHaveBeenCalled();
  // The way of the command ends with the next frame, not with the next scene (#616).
  expect(takeUnshown()).toEqual([]);
  await waitFor(() =>
    expect(performance.getEntriesByName("formwerk-profile:command-to-frame")).toHaveLength(1),
  );
});

test("a new Storey gives its tab at once, and a deleted one takes it away", async () => {
  const backend = backendWithTwo();
  render(<App backend={backend} />);
  moveWall002(await open());
  await waitFor(async () => expect(ok(await backend.projectState()).undo).not.toBeNull());
  await settle();
  const ground = { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 };
  const full = ok(await backend.projectState());
  // Back to the Obergeschoss, whose tab goes while it is shown.
  fireEvent.click(screen.getByRole("tab", { name: /^Grundriss Obergeschoss/ }));
  await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await settle();
  undoAs(backend, async () => ({
    status: "ok",
    data: {
      status: "accepted",
      state: { ...full, storeys: [ground], scenes: [full.scenes[0]!] },
      message: null,
      entries: [],
    } as unknown as ChangeResult,
  }));

  undoKey();

  await waitFor(() =>
    expect(screen.queryByRole("tab", { name: /^Grundriss Obergeschoss/ })).toBeNull(),
  );
  expect(screen.queryByRole("img", { name: "Grundriss Obergeschoss" })).toBeNull();
});

test("a late state of a closed project shows nothing, neither at the start nor in another project", async () => {
  const backend = backendWithTwo();
  render(<App backend={backend} />);
  moveWall002(await open());
  const undoButton = () =>
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  await waitFor(() => expect(undoButton()).toBeEnabled());
  const late = ok(await backend.projectState());
  const answers: ((result: Result<ChangeResult, ErrorMessage>) => void)[] = [];
  vi.spyOn(backend, "undo").mockImplementation(
    () => new Promise((resolve) => void answers.push(resolve)),
  );
  const lateAnswer = {
    status: "ok",
    data: { status: "accepted", state: late, message: null, entries: [] },
  } as unknown as Result<ChangeResult, ErrorMessage>;
  undoKey();
  undoKey();
  await waitFor(() => expect(answers.length).toBeGreaterThan(0));

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Projekt schließen" }));
  await screen.findByRole("button", { name: /Gartenhaus/ });
  answers.shift()!(lateAnswer);
  await settle();
  expect(screen.queryByRole("img", { name: "Grundriss Erdgeschoss" })).toBeNull();

  const plan = await open("Gartenhaus");
  answers.splice(0).forEach((answer) => answer(lateAnswer));
  await settle();
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-009"]);
  fireEvent.click(screen.getByRole("tab", { name: /^3D · / }));
  const model = await screen.findByRole("img", { name: "3D" });
  expect(modelViewportContent(model)?.objectIds).toEqual(["wall-009"]);
});
