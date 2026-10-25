import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

// The common stylesheet first: the stylesheets of the components come after it (ADR 0009).
import "./styles.css";
import { App } from "./App";
import type { BackendClient } from "./backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "./backend/MockBackendClient";
import { TauriBackendClient } from "./backend/TauriBackendClient";
import type { AppWindow } from "./window/AppWindow";
import { MockAppWindow } from "./window/MockAppWindow";
import { TauriAppWindow } from "./window/TauriAppWindow";

/**
 * Tauri in the desktop app. In the browser (`npm run dev`) the UI runs against the mock
 * with a few example projects, without Rust and OpenCascade. There the folder dialog asks
 * for a path; `C:\Projekte\Neu` is an empty folder for a new project, and the folder of
 * the last recently used project is gone. Musterhaus has Working Changes for a Model Commit;
 * Garage has an error, a warning and a geometry hint for the panel „Prüfung“.
 */
function backendClient(): BackendClient {
  if (isTauri()) {
    return new TauriBackendClient();
  }
  // Musterhaus has four walls round a ground floor of 10 × 8 m.
  const musterhaus = mockProject("C:\\Projekte\\Musterhaus", "Musterhaus");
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
