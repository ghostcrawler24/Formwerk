import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockProject, mockWallMesh } from "../src/backend/MockBackendClient";
import { tauriBackendClient } from "../src/backend/TauriBackendClient";
import { takeUnshown } from "../src/profile";
import { ModelViewport, Viewport } from "../src/viewport";

/** Wann der Ersatz des Renderers gezeichnet hat (`performance.now()`). */
const renders = vi.hoisted((): number[] => []);

// jsdom kann nicht mit WebGL zeichnen; der Ersatz merkt sich nur, wann er gezeichnet hätte.
vi.mock("three", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  WebGLRenderer: class {
    shadowMap = { enabled: false, type: 0 };
    toneMapping = 0;
    domElement = document.createElement("canvas");
    info = { render: { calls: 1 } };
    getContext() {
      return { getExtension: () => null, isContextLost: () => false };
    }
    getPixelRatio() {
      return 1;
    }
    setPixelRatio() {}
    setViewport() {}
    setScissor() {}
    setScissorTest() {}
    setClearColor() {}
    setSize() {}
    dispose() {}
    render() {
      renders.push(performance.now());
    }
  },
}));

/*
 * Das Profil im Webview (#491): der Empfang des Zustands und `setScene` von 3D und Grundriss
 * hinterlassen je einen `performance.measure`-Eintrag mit festem Namen; nur mit
 * eingeschaltetem Profil geht jeder auch in die Konsole.
 */

const RECEIVE_STATE = "formwerk-profile:receive-state";
const SET_SCENE_3D = "formwerk-profile:set-scene-3d";
const SET_SCENE_PLAN = "formwerk-profile:set-scene-plan";
const COMMAND_TO_FRAME = "formwerk-profile:command-to-frame";

const PROJECT = mockProject("C:\\Projekte\\Haus", "Haus");
/** Ein Grundriss ohne Bauteile. */
const PLAN = { outlines: [] };
const MESHES = [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })];

beforeEach(() => {
  performance.clearMeasures();
  takeUnshown();
  renders.length = 0;
});

afterEach(() => {
  clearMocks();
  delete window.__FORMWERK_PROFILE__;
  vi.restoreAllMocks();
});

/** The names of the entries left so far, in their order. */
function measures(): string[] {
  return performance.getEntriesByType("measure").map((entry) => entry.name);
}

/** The lines of the profile in the console from now on, without their prefix. */
function profileLines(): () => unknown[] {
  const info = vi.spyOn(console, "info").mockImplementation(() => undefined);
  return () =>
    info.mock.calls
      .map(([line]) => String(line))
      .filter((line) => line.startsWith("formwerk-profile "))
      .map((line) => JSON.parse(line.slice("formwerk-profile ".length)));
}

/** Runs `use` with a viewport in the document, without the renderer. */
function withHost(use: (host: HTMLElement) => { dispose(): void }): void {
  const host = document.createElement("div");
  document.body.append(host);
  use(host).dispose();
  host.remove();
}

function showModel(): void {
  withHost((host) => {
    const viewport = new ModelViewport(host, { renderer: "none", geometryOf: () => undefined });
    viewport.setScene({ meshes: MESHES, surfaces: [] });
    return viewport;
  });
}

function showPlan(): void {
  withHost((host) => {
    const viewport = new Viewport(host, { renderer: "none" });
    viewport.setScene(PLAN);
    return viewport;
  });
}

test("receiving a project state leaves an entry with its command", async () => {
  mockIPC(() => PROJECT);

  await tauriBackendClient.openProject(PROJECT.folder);

  expect(measures()).toEqual([RECEIVE_STATE]);
  const [entry] = performance.getEntriesByName(RECEIVE_STATE) as PerformanceMeasure[];
  expect(entry?.detail).toEqual({ command: "openProject" });
});

test("the result of a change holds a project state too", async () => {
  mockIPC(() => ({ status: "accepted", report: [], message: null, state: PROJECT, entries: [] }));

  await tauriBackendClient.undo();

  expect(measures()).toEqual([RECEIVE_STATE]);
});

test("an answer without a project state and an error leave no entry", async () => {
  mockIPC((command) => {
    if (command === "open_project") {
      throw { message: "Der Ordner fehlt." };
    }
    return [];
  });

  await tauriBackendClient.recentProjects();
  const answer = await tauriBackendClient.openProject("C:\\Fehlt");

  expect(answer).toEqual({ status: "error", error: { message: "Der Ordner fehlt." } });
  expect(measures()).toEqual([]);
});

test("setScene of the 3D view leaves an entry", () => {
  showModel();

  expect(measures()).toEqual([SET_SCENE_3D]);
});

test("setScene of the floor plan leaves an entry with every scene", () => {
  showPlan();
  showPlan();

  expect(measures()).toEqual([SET_SCENE_PLAN, SET_SCENE_PLAN]);
});

test("without the profile nothing goes to the console", async () => {
  const lines = profileLines();
  mockIPC(() => PROJECT);

  await tauriBackendClient.openProject(PROJECT.folder);
  showModel();

  expect(lines()).toEqual([]);
});

test("with the profile each entry goes to the console as a line of JSON", async () => {
  const lines = profileLines();
  window.__FORMWERK_PROFILE__ = true;
  mockIPC(() => PROJECT);

  await tauriBackendClient.openProject(PROJECT.folder);
  showModel();
  showPlan();

  expect(lines()).toEqual([
    { measure: RECEIVE_STATE, command: "openProject", ms: expect.any(Number) },
    { measure: SET_SCENE_3D, ms: expect.any(Number) },
    { measure: SET_SCENE_PLAN, ms: expect.any(Number) },
  ]);
});

/** Zwei Bilder: eines zum Zeichnen und eines danach. */
async function twoFrames(): Promise<void> {
  for (let frame = 0; frame < 3; frame += 1) {
    await new Promise((resolve) => requestAnimationFrame(resolve));
  }
}

/** Die Antwort eines angenommenen Commands mit dem Zustand des Projekts. */
function accepted() {
  return { status: "accepted", report: [], message: null, state: PROJECT, entries: [] };
}

for (const { view, open, scene } of [
  {
    view: "the floor plan",
    open: (host: HTMLElement) => {
      const viewport = new Viewport(host, { renderer: "webgl" });
      return { viewport, show: () => viewport.setScene(PLAN) };
    },
    scene: SET_SCENE_PLAN,
  },
  {
    view: "the 3D view",
    open: (host: HTMLElement) => {
      const viewport = new ModelViewport(host, { renderer: "webgl", geometryOf: () => undefined });
      return { viewport, show: () => viewport.setScene({ meshes: MESHES, surfaces: [] }) };
    },
    scene: SET_SCENE_3D,
  },
]) {
  test(`from sending a command to the frame of ${view} with its scene the entries are in order`, async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const { viewport, show } = open(host);
    await twoFrames();
    mockIPC(() => accepted());

    await tauriBackendClient.moveObjects(["wall-001"], [0.1, 0]);
    show();
    expect(measures(), "nothing is drawn yet").not.toContain(COMMAND_TO_FRAME);
    const drawnBefore = renders.length;
    await twoFrames();

    // Sortiert nach dem Beginn: der Weg beginnt wie der Empfang beim Senden.
    expect(measures()).toEqual([RECEIVE_STATE, COMMAND_TO_FRAME, scene]);
    const [received, frame, shown] = performance.getEntriesByType("measure") as PerformanceMeasure[];
    expect(frame!.detail).toEqual({ command: "moveObjects" });
    // Vom Senden des Commands an, über Antwort und `setScene`, bis nach dem Zeichnen.
    expect(frame!.startTime).toBe(received!.startTime);
    expect(shown!.startTime).toBeGreaterThanOrEqual(received!.startTime + received!.duration);
    expect(renders.length).toBeGreaterThan(drawnBefore);
    expect(renders[drawnBefore]).toBeGreaterThanOrEqual(shown!.startTime + shown!.duration);
    expect(frame!.startTime + frame!.duration).toBeGreaterThanOrEqual(renders[drawnBefore]!);
    viewport.dispose();
    host.remove();
  });
}

test("a frame without the scene of the answer does not end the way of a command", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, { renderer: "webgl" });
  mockIPC(() => accepted());

  viewport.setScene(PLAN);
  await tauriBackendClient.moveObjects(["wall-001"], [0.1, 0]);
  await twoFrames();

  expect(measures()).not.toContain(COMMAND_TO_FRAME);

  viewport.setScene(PLAN);
  await twoFrames();
  viewport.setScene(PLAN);
  await twoFrames();

  expect(measures().filter((name) => name === COMMAND_TO_FRAME)).toHaveLength(1);
  viewport.dispose();
  host.remove();
});
