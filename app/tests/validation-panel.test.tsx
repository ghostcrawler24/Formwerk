import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { BackendProvider } from "../src/backend/BackendContext";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { Workspace } from "../src/workspace/Workspace";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Opens the project Musterhaus with the state `project` from the start screen. */
async function openMusterhaus(project: ProjectState): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
}

/**
 * The rows of the panel „Prüfung“ as the texts of their cells, the column heads first;
 * none without a table.
 */
function rows(): string[][] {
  const panel = screen.getByRole("region", { name: "Prüfung" });
  return within(panel)
    .queryAllByRole("row")
    .map((row) =>
      [...within(row).queryAllByRole("columnheader"), ...within(row).queryAllByRole("cell")].map(
        (cell) => cell.textContent,
      ),
    );
}

/** The counters in the status bar: the text matching „… Fehler · …“ there. */
function counters(): string | null {
  const statusbar = screen.getByRole("contentinfo");
  return within(statusbar).getByText(/^\d+ Fehler · \d+ Warnung(en)?$/).textContent;
}

test("an error, a warning and a geometry hint stand in the panel „Prüfung“ with level, ID and message; the status bar counts errors and warnings", async () => {
  await openMusterhaus({
    ...mockProject(FOLDER, "Musterhaus"),
    diagnostics: [
      {
        severity: "error",
        entityId: "wall-001",
        recordPath: "objects/wall-001.json",
        message: "wall axis must have a length greater than zero",
      },
      {
        severity: "warning",
        entityId: "view-001",
        recordPath: "views/view-001.json",
        message: "view view-001 is orphaned: related 3D Object wall-009 is missing",
      },
    ],
    geometryHints: [
      {
        entityId: "wall-002",
        message: "wall `wall-002` has an invalid thickness: too small, too large or not a number",
      },
    ],
  });

  await screen.findByRole("region", { name: "Prüfung" });
  expect(rows()).toEqual([
    ["Stufe", "Bauteil-ID", "Meldung"],
    ["Fehler", "wall-001", "wall axis must have a length greater than zero"],
    ["Warnung", "view-001", "view view-001 is orphaned: related 3D Object wall-009 is missing"],
    [
      "Geometrie-Hinweis",
      "wall-002",
      "wall `wall-002` has an invalid thickness: too small, too large or not a number",
    ],
  ]);
  expect(counters()).toBe("1 Fehler · 1 Warnung");
});

test("without diagnostics the panel „Prüfung“ says so and the counters stand at 0", async () => {
  await openMusterhaus(mockProject(FOLDER, "Musterhaus"));

  const panel = await screen.findByRole("region", { name: "Prüfung" });
  expect(panel).toHaveTextContent("Keine Fehler, Warnungen oder Geometrie-Hinweise.");
  expect(rows()).toEqual([]);
  expect(counters()).toBe("0 Fehler · 0 Warnungen");
});

test("a new project state after a change replaces the list and the counters", async () => {
  // The workspace gets each new state of the open project, as the app passes it on.
  const backend = new MockBackendClient();
  const before: ProjectState = {
    ...mockProject(FOLDER, "Musterhaus"),
    diagnostics: [
      {
        severity: "error",
        entityId: "wall-001",
        recordPath: "objects/wall-001.json",
        message: "wall axis must have a length greater than zero",
      },
    ],
    geometryHints: [{ entityId: "wall-002", message: "geometry engine failed for `wall-002`: x" }],
  };
  const after: ProjectState = {
    ...mockProject(FOLDER, "Musterhaus"),
    diagnostics: [
      {
        severity: "warning",
        entityId: "view-001",
        recordPath: "views/view-001.json",
        message: "view view-001 is orphaned: related 3D Object wall-009 is missing",
      },
      {
        severity: "warning",
        entityId: "view-002",
        recordPath: "views/view-002.json",
        message: "view view-002 is stale: wall-003 changed",
      },
    ],
  };
  const workspace = (project: ProjectState) => (
    <BackendProvider backend={backend}>
      <Workspace project={project} onChanged={() => {}} onClosed={() => {}} />
    </BackendProvider>
  );
  const { rerender } = render(workspace(before));
  expect(rows()).toHaveLength(3);

  rerender(workspace(after));

  expect(rows()).toEqual([
    ["Stufe", "Bauteil-ID", "Meldung"],
    ["Warnung", "view-001", "view view-001 is orphaned: related 3D Object wall-009 is missing"],
    ["Warnung", "view-002", "view view-002 is stale: wall-003 changed"],
  ]);
  expect(counters()).toBe("0 Fehler · 2 Warnungen");
});
