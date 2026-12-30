import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockProject, mockWallMesh } from "../src/backend/MockBackendClient";
import { tauriBackendClient } from "../src/backend/TauriBackendClient";
import { ModelViewport, Viewport } from "../src/viewport";

/*
 * Das Profil im Webview (#491): der Empfang des Zustands und `setScene` von 3D und Grundriss
 * hinterlassen je einen `performance.measure`-Eintrag mit festem Namen; nur mit
 * eingeschaltetem Profil geht jeder auch in die Konsole.
 */

const RECEIVE_STATE = "formwerk-profile:receive-state";
const SET_SCENE_3D = "formwerk-profile:set-scene-3d";
const SET_SCENE_PLAN = "formwerk-profile:set-scene-plan";

const PROJECT = mockProject("C:\\Projekte\\Haus", "Haus");
const MESHES = [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })];

beforeEach(() => {
  performance.clearMeasures();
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
    const viewport = new ModelViewport(host, { renderer: "none" });
    viewport.setScene({ meshes: MESHES, surfaces: [] });
    return viewport;
  });
}

function showPlan(outlines?: []): void {
  withHost((host) => {
    const viewport = new Viewport(host, { renderer: "none" });
    viewport.setScene({ meshes: MESHES, outlines });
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

test("setScene of the floor plan leaves an entry, drawn from meshes or as a plan", () => {
  showPlan();
  showPlan([]);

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
