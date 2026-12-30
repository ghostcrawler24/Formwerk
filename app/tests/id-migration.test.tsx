import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { expectCurrentBranch, gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Migration beim Öffnen (#465): Ist der aktuelle Branch noch im alten ID-System und hat Working
// Changes, stellt das Öffnen ihn nicht um, sondern fragt wie vor einem Branch-Wechsel: Erst
// committen…, Verwerfen und umstellen, Abbrechen. Die Frage nennt nur „das neue Format“, denn sie
// gilt auch für eine Freiform aus der Zeit vor M5.3 (#553). Bei Abbrechen bleibt er im alten
// Format; nach Verwerfen steht der Commit „ID-System umgestellt“ im Verlauf.

const FOLDER = "C:\\Projekte\\Musterhaus";
const QUESTION =
  "Der Branch „variante“ wird auf das neue Format umgestellt. Die Änderungen im Projekt lassen sich vorher committen oder verwerfen.";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus, offen auf dem Branch `variante` aus der Zeit vor dem ID-System, mit Working Changes. */
function oldBranchBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project, idMigrationPending: "variante" } },
  });
}

/** The Branch Code of the branch `name`, as the list of the branch button has it. */
async function codeOf(backend: MockBackendClient, name: string): Promise<string | null> {
  const branches = await backend.branches();
  if (branches.status !== "ok") {
    throw new Error(branches.error.message);
  }
  return branches.data.find((branch) => branch.name === name)?.branchCode ?? null;
}

async function openMusterhaus(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  return screen.findByRole("dialog", { name: "Du hast Änderungen, die nicht committet sind" });
}

test("Working Changes im Branch aus der Zeit vor dem ID-System: Abbrechen lässt ihn im alten Format", async () => {
  const backend = oldBranchBackend();
  const migrate = vi.spyOn(backend, "migrateCurrentBranch");

  const dialog = await openMusterhaus(backend);

  expect(within(dialog).getByText(QUESTION)).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(migrate).not.toHaveBeenCalled();
  await expectCurrentBranch("variante");
  expect(await codeOf(backend, "variante")).toBeNull();
});

test("Verwerfen und umstellen stellt den Branch um, mit dem Commit „ID-System umgestellt“", async () => {
  const backend = oldBranchBackend();
  const migrate = vi.spyOn(backend, "migrateCurrentBranch");
  const dialog = await openMusterhaus(backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen und umstellen" }));
  expect(
    within(dialog).getByText(
      "Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich verwerfen und „variante“ umstellen?",
    ),
  ).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(migrate).toHaveBeenCalledExactlyOnceWith({ kind: "discard" });
  const history = within(gitPanel()).getByRole("list", { name: "Verlauf" });
  expect(
    await within(history).findByRole("button", { name: "ID-System umgestellt" }),
  ).toBeInTheDocument();
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.idMigrationPending).toBeUndefined();
  expect(await codeOf(backend, "variante")).toBe("VA");
});
