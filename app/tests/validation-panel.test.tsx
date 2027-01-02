import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { chooseFromMenu, findToolButton, showOtherPanels } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with the project Musterhaus in the state `project` among the recently used ones. */
function musterhausBackend(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens the project Musterhaus of `backend` from the start screen. */
async function openMusterhaus(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await showOtherPanels();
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
  await openMusterhaus(
    musterhausBackend({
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
    }),
  );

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
  await openMusterhaus(musterhausBackend(mockProject(FOLDER, "Musterhaus")));

  const panel = await screen.findByRole("region", { name: "Prüfung" });
  expect(panel).toHaveTextContent("Keine Fehler, Warnungen oder Geometrie-Hinweise.");
  expect(rows()).toEqual([]);
  expect(counters()).toBe("0 Fehler · 0 Warnungen");
});

test("a new project state after a change replaces the list and the counters", async () => {
  // jsdom lays nothing out: the plan gets 800 × 600 px, with the project origin in its
  // middle at 50 px per metre.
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
    // As the core counts: higher than in every state before.
    sceneRevision: 100,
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
  const backend = musterhausBackend(before);
  // The state of the project after the wall, as the core would answer.
  const createWall = vi.spyOn(backend, "createWall").mockResolvedValue({
    status: "ok",
    data: { status: "accepted", report: after.diagnostics, message: null, state: after, entries: [] },
  });
  await openMusterhaus(backend);
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(rows()).toHaveLength(3);
  expect(counters()).toBe("1 Fehler · 0 Warnungen");

  // A wall from (0, 0) to (4, 0) with the wall tool.
  fireEvent.click(await findToolButton("Wand"));
  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.click(plan, clientPoint(plan, { x: 4, y: 0 }));

  await waitFor(() => expect(counters()).toBe("0 Fehler · 2 Warnungen"));
  expect(createWall).toHaveBeenCalledOnce();
  expect(rows()).toEqual([
    ["Stufe", "Bauteil-ID", "Meldung"],
    ["Warnung", "view-001", "view view-001 is orphaned: related 3D Object wall-009 is missing"],
    ["Warnung", "view-002", "view view-002 is stale: wall-003 changed"],
  ]);
});

test("with „Hinweis bei kleinem Gefälle“ off in „Arbeitsumgebung“, the panel „Prüfung“ and the counters leave out the warning of a small slope by its code, whatever its wording (#314)", async () => {
  // The warning is told by its code `smallSlope`, not by its text: another wording is left
  // out all the same, and a warning of that wording without the code stays.
  const slope = "slab slab-001 slope 1 lies below the minimum slope";
  const lookalike =
    "slab slab-002 slope 1 of 1 % is below the minimum slope of 1.5 % for flat roofs";
  const orphaned = "view view-001 is orphaned: related 3D Object wall-009 is missing";
  await openMusterhaus(
    musterhausBackend({
      ...mockProject(FOLDER, "Musterhaus"),
      diagnostics: [
        {
          severity: "warning",
          entityId: "slab-001",
          recordPath: "objects/slab-001/object.json",
          message: slope,
          code: "smallSlope",
        },
        {
          severity: "warning",
          entityId: "slab-002",
          recordPath: "objects/slab-002/object.json",
          message: lookalike,
        },
        {
          severity: "warning",
          entityId: "view-001",
          recordPath: "views/view-001.json",
          message: orphaned,
        },
      ],
    }),
  );
  await screen.findByRole("region", { name: "Prüfung" });
  expect(rows()).toHaveLength(4);
  expect(counters()).toBe("0 Fehler · 3 Warnungen");

  await chooseFromMenu("Einstellungen", "Arbeitsumgebung");
  const dialog = await screen.findByRole("dialog", { name: "Arbeitsumgebung" });
  const hint = within(dialog).getByRole("checkbox", { name: "Hinweis bei kleinem Gefälle" });
  expect(hint).toBeChecked();
  fireEvent.click(hint);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(counters()).toBe("0 Fehler · 2 Warnungen"));
  expect(rows()).toEqual([
    ["Stufe", "Bauteil-ID", "Meldung"],
    ["Warnung", "slab-002", lookalike],
    ["Warnung", "view-001", orphaned],
  ]);
});
