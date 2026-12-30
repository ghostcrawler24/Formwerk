import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

// The common stylesheet first: the stylesheets of the components come after it (ADR 0009).
import "./styles.css";
import { App } from "./App";
import type { BackendClient } from "./backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "./backend/MockBackendClient";
import {
  MOCK_NEW_PROJECT_PEN_SETS,
  MOCK_SUPPLIED_RENOVATION_FILTERS,
} from "./backend/mock/Attributes";
import { mockSavedView } from "./backend/mock/SavedViews";
import { tauriBackendClient } from "./backend/TauriBackendClient";
import type { AppWindow } from "./window/AppWindow";
import { MockAppWindow } from "./window/MockAppWindow";
import { TauriAppWindow } from "./window/TauriAppWindow";

/**
 * Tauri in the desktop app. In the browser (`npm run dev`) the UI runs against the mock
 * with a few example projects, without Rust and OpenCascade. There the folder dialog asks
 * for a path; `C:\Projekte\Neu` is an empty folder for a new project, and the folder of
 * the last recently used project is gone. Musterhaus has Working Changes for a Model Commit, two
 * Storeys with their Views, three Saved Views and two Override-Regeln;
 * Garage has an error, a warning and a geometry hint for the panel „Prüfung“.
 */
function backendClient(): BackendClient {
  if (isTauri()) {
    return tauriBackendClient;
  }
  // Musterhaus has four walls round a ground floor of 10 × 8 m and an empty upper floor.
  const musterhaus = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
  musterhaus.storeys = [
    ...musterhaus.storeys,
    { ...musterhaus.storeys[0], id: "storey-001", name: "Obergeschoss", elevation: 3 },
  ];
  musterhaus.scenes = musterhaus.storeys.map(({ id }) => mockStoreyScene(id, []));
  musterhaus.views = musterhaus.storeys.map(({ id, name }, index) => ({
    id: `view-00${index + 1}`,
    viewType: "floorPlan",
    name,
    storeyId: id,
  }));
  musterhaus.savedViews = [
    mockSavedView("saved-view-001", "Umbau 1:50", "view-001", 50),
    mockSavedView("saved-view-002", "Abbruchplan Erdgeschoss mit allen Einbauten", "view-001", 50),
    mockSavedView("saved-view-003", "Möblierung", "view-001", 100),
  ];
  const corners = [
    { x: 0, y: 0 },
    { x: 10, y: 0 },
    { x: 10, y: 8 },
    { x: 0, y: 8 },
  ];
  musterhaus.scenes[0] = mockStoreyScene(
    "storey-ground",
    corners.map((start, index) => ({
      entityId: `wall-00${index + 1}`,
      start,
      end: corners[(index + 1) % corners.length],
    })),
  );
  const garage = mockProject("C:\\Projekte\\Garage", "Garage");
  garage.diagnostics = [
    {
      severity: "error",
      entityId: "wall-001",
      recordPath: "objects/wall-001/object.json",
      message: "baseStorey references missing Storey storey-upper",
    },
    {
      severity: "warning",
      entityId: "view-001",
      recordPath: "views/view-001/view.json",
      message: "view view-001 is orphaned: related 3D Object wall-009 is missing",
    },
  ];
  garage.geometryHints = [
    {
      entityId: "wall-002",
      message: "wall `wall-002` has an invalid thickness: too small, too large or not a number",
    },
  ];
  return new MockBackendClient({
    recentProjects: [
      { folder: "C:\\Projekte\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
      { folder: "C:\\Projekte\\Garage", name: "Garage", lastOpened: "2026-10-17T16:05:00Z" },
      { folder: "D:\\Archiv\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-12T08:00:00Z" },
    ],
    folders: {
      "C:\\Projekte\\Musterhaus": { project: musterhaus, workingChanges: true },
      "C:\\Projekte\\Garage": { project: garage },
      "C:\\Projekte\\Neu": { files: [] },
      "C:\\Projekte\\Notizen": { files: ["notizen.txt"] },
    },
    attributes: {
      penSet: MOCK_NEW_PROJECT_PEN_SETS,
      renovationFilter: MOCK_SUPPLIED_RENOVATION_FILTERS,
      criteriaSet: [
        {
          id: "criteria-001",
          values: {
            name: "Wände",
            criteria: [
              [
                { key: "field", value: "type" },
                { key: "operator", value: "is" },
                { key: "value", value: "wall" },
              ],
            ],
          },
        },
      ],
      overrideRule: [
        ["override-rule-001", "Wände rot", "#c0392b"],
        ["override-rule-002", "Wände blau", "#1f5fbf"],
      ].map(([id, name, color]) => ({
        id,
        values: { name, criteriaSetRef: "criteria-001", color },
      })),
    },
    folderDialog: (title) => window.prompt(title, "C:\\Projekte\\Neu"),
  });
}

/** The window of the desktop app; in the browser a mock that only remembers „maximiert“. */
function appWindow(): AppWindow {
  return isTauri() ? new TauriAppWindow() : new MockAppWindow();
}

const root = document.getElementById("root");
if (root === null) {
  throw new Error("index.html has no element with id \"root\"");
}

createRoot(root).render(
  <StrictMode>
    <App backend={backendClient()} appWindow={appWindow()} />
  </StrictMode>,
);
