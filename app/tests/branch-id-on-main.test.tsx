import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MovedId, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Branch IDs auf main (#544, ADR 0019): Eine Branch ID auf `main` sperrt den Model Commit wie
// jeder Fehler, im Mock wie im Kern. Öffnet Formwerk einen Ordner mit Branch IDs, dessen `main`
// noch keinen Commit hat, bekommen sie Main IDs; das Hinweisband im Panel Git nennt sie bis zum
// Schließen.

const FOLDER = "C:\\Projekte\\Musterhaus";
const BLOCKED = "Kein Model Commit möglich: Das Projekt hat 1 Fehler.";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus on `main` with the one wall `wallId`, not committed. */
function musterhaus(wallId: string, arrivedInMain?: MovedId[]): MockBackendClient {
  const project: ProjectState = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: wallId, start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  if (arrivedInMain !== undefined) {
    project.arrivedInMain = arrivedInMain;
  }
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project, workingChanges: true } },
  });
}

async function openMusterhaus(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

test("der Mock sperrt den Model Commit bei einer Branch ID auf main wie der Kern", async () => {
  const backend = musterhaus("wall~DV-m23ynw");
  await backend.openProject(FOLDER);

  const changes = await backend.workingChanges();
  expect(changes.status === "ok" && changes.data.commitBlocked).toBe(BLOCKED);
  const wall =
    changes.status === "ok" &&
    changes.data.entries.find((entry) => entry.entityId === "wall~DV-m23ynw");
  expect(wall).toMatchObject({ validation: "error" });
  const commit = await backend.modelCommit("Wand aus dem Branch", "");
  expect(commit.status === "error" && commit.error.message).toBe(BLOCKED);
});

test("das Hinweisband nennt die Objekte, die beim Öffnen in main angekommen sind, bis zum Schließen", async () => {
  const backend = musterhaus("wall-002", [{ from: "wall~DV-m23ynw", to: "wall-002" }]);
  await openMusterhaus(backend);

  const band = await within(gitPanel()).findByRole("note", { name: "Neue Nummern" });
  expect(band).toHaveTextContent(
    "Beim Öffnen sind Objekte aus einem Branch in main angekommen. Sie haben neue Nummern: wall~DV-m23ynw → wall-002.",
  );

  fireEvent.click(within(band).getByRole("button", { name: "Hinweis schließen" }));

  await waitFor(() =>
    expect(within(gitPanel()).queryByRole("note", { name: "Neue Nummern" })).toBeNull(),
  );
});
