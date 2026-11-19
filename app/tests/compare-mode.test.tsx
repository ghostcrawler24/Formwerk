import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CompareScene, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { DEFAULT_COMPARE_COLORS } from "../src/workspace/CompareMode";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Der Compare Mode im Grundriss (#386) at Seam C: the switch *Vergleich* in the head of a
 * floor plan, for that view alone, compares the Working Changes with the last commit. The head
 * line names the commit, the plan is drawn in the colours of the comparison instead of its pens
 * (unchanged grey, added and the new state of changed blue, deleted and the old state orange,
 * from the commit, which a click never finds), and the panel „Änderungen“ lists the changes
 * like the Working Changes; a row selects its component in the plan, a click in the plan marks
 * the row. The Umbau-Filter of the view keeps hiding what it hides.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus as last committed: wall-001 on y = 0, wall-002 on y = 3 and wall-003 on y = 6 in
 * the Erdgeschoss, each 4 m along x, and wall-101 in the Obergeschoss.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-101", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** The middle of the view of the Erdgeschoss and points on the bodies of its walls. */
const CENTRE: Metres = { x: 2, y: 3 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };
const ON_WALL_003: Metres = { x: 2, y: 5.96 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The switch „Vergleich“ with what it compares, in the head of the floor plan `plan`. */
function headOf(plan: HTMLElement): HTMLElement {
  return within(plan.closest(".floor-plan") as HTMLElement).getByRole("group", {
    name: "Vergleich",
  });
}

function compareSwitch(plan: HTMLElement): HTMLElement {
  return within(headOf(plan)).getByRole("button", { name: "Vergleich" });
}

/** The list of the panel „Änderungen“, once it is there. */
async function changesList(): Promise<HTMLElement> {
  const panel = await screen.findByRole("region", { name: "Änderungen" });
  return within(panel).findByRole("list", { name: "Änderungen" });
}

/** The rows of the panel „Änderungen“ as the texts of their titles. */
async function changeTitles(): Promise<string[]> {
  const list = await changesList();
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.querySelector(".git-change-title")?.textContent ?? "");
}

/** The row of the panel „Änderungen“ titled `title`. */
async function changeRow(title: string): Promise<HTMLElement> {
  const list = await changesList();
  const row = within(list)
    .getAllByRole("listitem")
    .find((item) => item.querySelector(".git-change-title")?.textContent === title);
  if (row === undefined) {
    throw new Error(`No row „${title}“.`);
  }
  return row;
}

/** The colours the plan draws the lines of `entityId` in, each once. */
function lineColours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map(({ color }) => color))];
}

test("the switch „Vergleich“ colours the Working Changes against the last commit and the head of the view names the commit", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const penColours = lineColours(plan, "wall-001");
  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("region", { name: "Änderungen" })).toBeNull();
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).not.toContain("wall-002"));

  fireEvent.click(compareSwitch(plan));

  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  await within(headOf(plan)).findByText("Working Changes gegen Commit 0000000");
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-002"]));
  // wall-002 is deleted: drawn from the commit in orange, the rest of the plan grey.
  await waitFor(() =>
    expect(viewportContent(plan)?.comparison).toEqual({
      marks: [{ entityId: "wall-002", change: "deleted" }],
      fromBase: ["wall-002"],
      baseColour: DEFAULT_COMPARE_COLORS.deleted,
    }),
  );
  expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.unchanged]);

  // Drawing on, the comparison follows each change.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_003, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-002", "Wand wall-003"]));
  await waitFor(() =>
    expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-002", "wall-003"]),
  );
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(async () => expect(await changeTitles()).toEqual(["Wand wall-002"]));

  // Switched off, the plan has its pens again and the panel goes.
  fireEvent.click(compareSwitch(plan));
  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "false");
  await waitFor(() => expect(viewportContent(plan)?.comparison).toBeNull());
  expect(lineColours(plan, "wall-001")).toEqual(penColours);
  expect(screen.queryByRole("region", { name: "Änderungen" })).toBeNull();
});

/** A comparison as the core gives it: wall-001 changed, wall-003 added, wall-002 deleted. */
function comparison(): CompareScene {
  const outline = (y: number): [number, number][] => [
    [0, y - 0.12],
    [4, y - 0.12],
    [4, y + 0.12],
    [0, y + 0.12],
  ];
  return {
    baseCommitId: "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
    changes: [
      {
        entityId: "wall-001",
        entityKind: "object3d",
        name: "Wand",
        operation: "updated",
        hostId: null,
        deletedSubblocks: [],
        parameters: [
          {
            path: "parameters.height",
            label: "Höhe",
            kind: "length",
            before: { state: "set", value: 2.8 },
            after: { state: "set", value: 3 },
          },
        ],
        validation: "valid",
      },
      {
        entityId: "wall-003",
        entityKind: "object3d",
        name: "Wand",
        operation: "created",
        hostId: null,
        deletedSubblocks: [],
        parameters: [],
        validation: "valid",
      },
      {
        entityId: "wall-009",
        entityKind: "object3d",
        name: "Wand",
        operation: "deleted",
        hostId: null,
        deletedSubblocks: [],
        parameters: [],
        validation: "valid",
      },
    ],
    baseMeshes: [],
    baseOutlines: [
      { entityId: "wall-001", kind: "cut", pen: 1, points: outline(0.5) },
      { entityId: "wall-009", kind: "cut", pen: 1, points: outline(9) },
    ],
    marks: [
      { entityId: "wall-001", change: "changed" },
      { entityId: "wall-003", change: "added" },
      { entityId: "wall-009", change: "deleted" },
    ],
  };
}

test("added and the new state of changed components are blue, their old state comes from the commit in orange", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  vi.spyOn(backend, "compareScene").mockResolvedValue({ status: "ok", data: comparison() });

  fireEvent.click(compareSwitch(plan));

  await within(headOf(plan)).findByText("Working Changes gegen Commit a1b2c3d");
  await waitFor(() =>
    expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-001", "wall-009"]),
  );
  expect(lineColours(plan, "wall-001")).toEqual([DEFAULT_COMPARE_COLORS.added]);
  expect(lineColours(plan, "wall-003")).toEqual([DEFAULT_COMPARE_COLORS.added]);
  expect(lineColours(plan, "wall-002")).toEqual([DEFAULT_COMPARE_COLORS.unchanged]);
  // The colours of the Compare Mode are none of the Umbau-Filter (#327).
  for (const colour of Object.values(DEFAULT_COMPARE_COLORS)) {
    expect(["#ff0000", "#ffcc00", "#000000"]).not.toContain(colour.toLowerCase());
  }
});

test("a row of „Änderungen“ selects its component in the plan, and a click on a coloured component marks its row", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  vi.spyOn(backend, "compareScene").mockResolvedValue({ status: "ok", data: comparison() });
  fireEvent.click(compareSwitch(plan));
  const row = await changeRow("Wand wall-001");
  expect(within(row).getByRole("img", { name: "geändert" })).toHaveTextContent("G");

  fireEvent.click(within(row).getByRole("button", { name: "Wand wall-001" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  await waitFor(async () =>
    expect(await changeRow("Wand wall-001")).toHaveAttribute("aria-current", "true"),
  );

  // The row moved the view to wall-001.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_003, viewportContent(plan)!.centre));

  await waitFor(async () =>
    expect(await changeRow("Wand wall-003")).toHaveAttribute("aria-current", "true"),
  );
  expect(await changeRow("Wand wall-001")).not.toHaveAttribute("aria-current");
  // A deleted component is not there to be selected: its row has no button.
  expect(within(await changeRow("Wand wall-009")).queryByRole("button")).toBeNull();
});

test("a deleted component drawn from the commit cannot be selected or changed", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  fireEvent.click(compareSwitch(plan));
  await waitFor(() => expect(viewportContent(plan)?.comparison?.fromBase).toEqual(["wall-002"]));
  const deleteObjects = vi.spyOn(backend, "deleteObjects");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(viewportContent(plan)?.highlightedIds).toEqual([]);
  expect(deleteObjects).not.toHaveBeenCalled();
});

test("the Compare Mode belongs to its view: another floor plan stays as it is", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(compareSwitch(plan));
  await waitFor(() => expect(viewportContent(plan)?.comparison).not.toBeNull());

  fireEvent.click(screen.getByRole("button", { name: "Obergeschoss" }));
  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });

  expect(compareSwitch(upper)).toHaveAttribute("aria-pressed", "false");
  expect(viewportContent(upper)?.comparison).toBeNull();
  expect(within(headOf(upper)).queryByText(/Working Changes gegen/)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Erdgeschoss" }));
  const ground = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(compareSwitch(ground)).toHaveAttribute("aria-pressed", "true");
  await waitFor(() => expect(viewportContent(ground)?.comparison).not.toBeNull());
});

test("the Umbau-Filter of the view keeps hiding what it hides in the Compare Mode", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await backend.changeObjectParameters(["wall-002"], [{ key: "renovationStatus", value: "existing" }]);
  fireEvent.click(compareSwitch(plan));
  await waitFor(() => expect(viewportContent(plan)?.comparison).not.toBeNull());

  fireEvent.change(
    within(screen.getByRole("main")).getByRole("combobox", { name: "Umbau-Filter" }),
    { target: { value: "demolitionAndExisting" } },
  );

  // The new walls are hidden, the existing one is drawn in the colours of the comparison.
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-002"]));
  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  expect(viewportContent(plan)?.comparison).not.toBeNull();
  expect(lineColours(plan, "wall-002")).toEqual([DEFAULT_COMPARE_COLORS.unchanged]);
});

/*
 * Die Farben des Compare Mode (#391): the working environment holds them (`compareColors`,
 * `compareChangedAsOverlay`), the dialog „Arbeitsumgebung“ in the group „Vergleich“ changes
 * them and the views in the Compare Mode take the new colours at once.
 */

/** Opens „Einstellungen › Arbeitsumgebung“ and returns the dialog. */
async function openWorkEnvironment(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  return screen.findByRole("dialog", { name: "Arbeitsumgebung" });
}

test("the default colours of the Compare Mode differ from those of the Umbau-Filter", () => {
  const renovation = ["#ff0000", "#ffcc00", "#000000"];
  for (const colour of Object.values(DEFAULT_COMPARE_COLORS)) {
    expect(renovation).not.toContain(colour.toLowerCase());
  }
});

test("the group „Vergleich“ of „Arbeitsumgebung“ shows the defaults; new colours colour the views in the Compare Mode at once", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).not.toContain("wall-002"));
  fireEvent.click(compareSwitch(plan));
  await waitFor(() =>
    expect(viewportContent(plan)?.comparison?.baseColour).toBe(DEFAULT_COMPARE_COLORS.deleted),
  );

  const dialog = await openWorkEnvironment();
  const group = within(dialog).getByRole("group", { name: "Vergleich" });
  expect(within(group).getByLabelText("Unverändert")).toHaveValue(DEFAULT_COMPARE_COLORS.unchanged);
  expect(within(group).getByLabelText("Gelöscht")).toHaveValue(DEFAULT_COMPARE_COLORS.deleted);
  expect(within(group).getByLabelText("Hinzugefügt")).toHaveValue(DEFAULT_COMPARE_COLORS.added);
  expect(within(group).getByLabelText("Geändert")).toHaveValue(DEFAULT_COMPARE_COLORS.changed);
  expect(within(group).getByRole("checkbox", { name: "Geändert als Überlagerung" })).toBeChecked();

  fireEvent.change(within(group).getByLabelText("Gelöscht"), { target: { value: "#00aa00" } });
  fireEvent.change(within(group).getByLabelText("Unverändert"), { target: { value: "#223344" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(viewportContent(plan)?.comparison?.baseColour).toBe("#00aa00"));
  expect(lineColours(plan, "wall-001")).toEqual(["#223344"]);
});
