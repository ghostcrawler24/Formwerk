import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import type { BackendClient } from "./backend/BackendClient";
import { MockBackendClient } from "./backend/MockBackendClient";
import { TauriBackendClient } from "./backend/TauriBackendClient";
import "./styles.css";

/**
 * Tauri in the desktop app. In the browser (`npm run dev`) the UI runs against the mock
 * with a few example projects, without Rust and OpenCascade.
 */
function backendClient(): BackendClient {
  if (isTauri()) {
    return new TauriBackendClient();
  }
  return new MockBackendClient({
    recentProjects: [
      { folder: "C:\\Projekte\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
      { folder: "C:\\Projekte\\Garage", name: "Garage", lastOpened: "2026-10-17T16:05:00Z" },
      { folder: "D:\\Archiv\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-12T08:00:00Z" },
    ],
  });
}

const root = document.getElementById("root");
if (root === null) {
  throw new Error("index.html has no element with id \"root\"");
}

createRoot(root).render(
  <StrictMode>
    <App backend={backendClient()} />
  </StrictMode>,
);
