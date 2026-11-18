import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MergeEntry, MergeState, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Merge, Schritt 1 pro Eintrag (#364): „Behalten“ und „Zurücknehmen“ pro Zeile, eine Zeile
// bleibt gesperrt, bis über ihren Host entschieden ist, und entfällt mit einem zurückgenommenen
// neuen Host („entfällt wegen wall-004“).

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x, as last committed on `main`.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** On the body of wall-001 and of wall-002, beside their axes, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}. */
const CENTRE: Metres = { x: 2, y: 1.5 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** The floor plan of the Erdgeschoss, once it is shown. */
function findPlan(): Promise<HTMLElement> {
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The entry `name` of the context menu of the branch `branch`. */
async function branchMenu(branch: string, name: string): Promise<void> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  fireEvent.contextMenu(await within(list).findByRole("button", { name: branch }));
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

/** Deletes the wall at `at` in `plan` and waits until only `left` remain. */
async function deleteWall(plan: HTMLElement, at: Metres, left: string[]): Promise<void> {
  fireEvent.click(plan, clientPoint(plan, at, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(left));
}

/**
 * Musterhaus opened, with the branch `variante` without wall-002 and `main` without
 * wall-001, each committed; `main` is current.
 */
async function twoBranches(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  let plan = await findPlan();
  await findToolButton("Wand");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await deleteWall(plan, ON_WALL_002, ["wall-001"]);
  expect((await backend.modelCommit("Ohne wall-002", "")).status).toBe("ok");
  await branchMenu("main", "Wechseln");
  plan = await findPlan();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]));
  await deleteWall(plan, ON_WALL_001, ["wall-002"]);
  expect((await backend.modelCommit("Ohne wall-001", "")).status).toBe("ok");
}

/** The tab Merge, once it is shown. */
async function findMergeTab(): Promise<HTMLElement> {
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  return screen.getByRole("region", { name: TAB });
}

/** The steps of the step bar with their counters, the one shown with „ (gezeigt)“. */
function steps(tab: HTMLElement): string[] {
  return within(within(tab).getByRole("navigation", { name: "Schritte" }))
    .getAllByRole("button")
    .map((button) =>
      button.getAttribute("aria-current") === "step"
        ? `${button.textContent} (gezeigt)`
        : (button.textContent ?? ""),
    );
}

test("each row of step 1 has „Behalten“ and „Zurücknehmen“, and an answer can be changed", async () => {
  const backend = musterhausBackend();
  const answer = vi.spyOn(backend, "mergeAnswer");
  await twoBranches(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  const row = () => within(tab).getByRole("list", { name: "Schritt 1" }).children[0] as HTMLElement;

  fireEvent.click(within(row()).getByRole("button", { name: "Zurücknehmen" }));

  // The last row of step 1 is answered, so step 2 is shown; step 1 stays open to look back.
  await waitFor(() => expect(steps(tab)[1]).toContain("(gezeigt)"));
  expect(answer).toHaveBeenLastCalledWith("del:wall-001", "revert");
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 1/ }));
  expect(within(row()).getByRole("button", { name: "Zurücknehmen" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(within(row()).getByRole("button", { name: "Behalten" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  // An answer is changeable until the end.
  fireEvent.click(within(row()).getByRole("button", { name: "Behalten" }));
  await waitFor(() => expect(steps(tab)[1]).toContain("(gezeigt)"));
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 1/ }));
  expect(within(row()).getByRole("button", { name: "Behalten" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

function entry(partial: Partial<MergeEntry> & Pick<MergeEntry, "key" | "entityId">): MergeEntry {
  return {
    kind: "created",
    name: "Wand",
    hostId: null,
    shown: [partial.entityId],
    parameters: [],
    conflicts: [],
    against: [],
    status: { status: "open" },
    ...partial,
  };
}

function merge(step1: MergeEntry[]): MergeState {
  return {
    source: "variante",
    target: "main",
    step1,
    step2: [],
    step1Done: step1.every(({ status }) => status.status === "decided" || status.status === "dropped"),
    step2Done: false,
    result: null,
    notes: [],
  };
}

test("a row of a subblock stays locked and names its host until the host is decided, and drops out with a host taken back", async () => {
  const backend = musterhausBackend();
  const wall = entry({ key: "new:wall-004", entityId: "wall-004" });
  const window = (status: MergeEntry["status"]) =>
    entry({
      key: "new:window-005",
      entityId: "window-005",
      name: "Fenster",
      hostId: "wall-004",
      status,
    });
  vi.spyOn(backend, "mergeStart").mockResolvedValue({
    status: "ok",
    data: merge([wall, window({ status: "locked", blocker: "wall-004" })]),
  });
  const answer = vi.spyOn(backend, "mergeAnswer").mockResolvedValue({
    status: "ok",
    data: merge([
      { ...wall, status: { status: "decided", answer: "revert" } },
      window({ status: "dropped", host: "wall-004" }),
    ]),
  });
  await twoBranches(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  const rows = () => [...within(tab).getByRole("list", { name: "Schritt 1" }).children] as HTMLElement[];

  expect(rows()[1]).toHaveTextContent("kommt nach wall-004");
  expect(within(rows()[1]).queryByRole("button")).toBeNull();

  fireEvent.click(within(rows()[0]).getByRole("button", { name: "Zurücknehmen" }));

  fireEvent.click(await within(tab).findByRole("button", { name: /^Schritt 1/ }));
  await waitFor(() => expect(rows()[1]).toHaveTextContent("entfällt wegen wall-004"));
  expect(answer).toHaveBeenCalledExactlyOnceWith("new:wall-004", "revert");
  expect(within(rows()[1]).queryByRole("button")).toBeNull();
});
