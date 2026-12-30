import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  MOCK_ATTRIBUTES,
  MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS,
  MOCK_SUPPLIED,
} from "../src/backend/mock/Attributes";
import { viewportContent } from "../src/viewport";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 of 4 m on the Erdgeschoss. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen and gives the plan of the Erdgeschoss. */
async function openMusterhaus(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/** Opens the editor „Stifte“ of the menu „Attribute“; the editor once „Standard“ is listed. */
async function openPenEditor(): Promise<HTMLElement> {
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Stifte" }));
  const dialog = await screen.findByRole("dialog", { name: "Stifte" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Standard/,
  });
  return dialog;
}

/** The grid of the pens in the editor `dialog`. */
function penGrid(dialog: HTMLElement): HTMLElement {
  return within(dialog).getByRole("group", { name: "Stifte" });
}

/** The choice of the Pen Set at the floor plan, beside „Dünne Linien“. */
function penSetChoice(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("combobox", { name: "Stiftset" });
}

/** Colour and width (m) of each line of the plan in `element`. */
function linePens(element: HTMLElement): { color: string; width: number }[] {
  return (viewportContent(element)?.plan?.lines ?? []).map(({ color, width }) => ({
    color,
    width: Math.round(width * 1e6) / 1e6,
  }));
}

test("the pen editor shows the 255 pens as a grid of their colours and edits the chosen one beside it (#185)", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openMusterhaus(backend);
  const dialog = await openPenEditor();
  const grid = penGrid(dialog);

  // A field per pen with its number, in the pen's colour, its description as the title.
  expect(within(grid).getAllByRole("button").map((field) => field.textContent)).toEqual(
    Array.from({ length: 255 }, (_, index) => String(index + 1)),
  );
  const first = within(grid).getByRole("button", { name: "1" });
  expect(first).toHaveAttribute("title", "Kontur und Schraffur");
  expect(first).toHaveStyle({ backgroundColor: "#000000" });
  expect(first).toHaveAttribute("aria-pressed", "true");
  // Fixed rows: none to add, remove or move, and the number cannot change.
  expect(within(dialog).queryByRole("table")).toBeNull();
  expect(within(dialog).queryByRole("button", { name: "Zeile hinzufügen" })).toBeNull();
  expect(within(dialog).queryByRole("textbox", { name: /Nummer/ })).toBeNull();

  fireEvent.click(within(grid).getByRole("button", { name: "9" }));

  expect(within(grid).getByRole("button", { name: "9" })).toHaveAttribute("aria-pressed", "true");
  expect(first).toHaveAttribute("aria-pressed", "false");
  const pen = within(dialog).getByRole("group", { name: "Nummer 9" });
  expect(within(pen).getByRole("textbox", { name: "Dicke (mm)" })).toHaveValue("0.1");
  expect(within(pen).getByRole("textbox", { name: "Beschreibung" })).toHaveValue("Hintergrund");
  fireEvent.change(within(pen).getByLabelText("Farbe"), { target: { value: "#ff0000" } });
  fireEvent.change(within(pen).getByRole("textbox", { name: "Dicke (mm)" }), {
    target: { value: "0.5" },
  });
  fireEvent.change(within(pen).getByRole("textbox", { name: "Beschreibung" }), {
    target: { value: "Schnitt dick" },
  });

  const nine = within(grid).getByRole("button", { name: "9" });
  expect(nine).toHaveAttribute("title", "Schnitt dick");
  expect(nine).toHaveStyle({ backgroundColor: "#ff0000" });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  const [[edits]] = change.mock.calls;
  expect(edits).toHaveLength(1);
  const [edit] = edits;
  expect(edit).toMatchObject({ action: "change", id: "pen-set-001" });
  const rows = edit.action === "change" ? edit.settings[0].value : null;
  expect(Array.isArray(rows) ? rows.length : null).toBe(255);
  expect(Array.isArray(rows) ? rows[8] : null).toEqual([
    { key: "number", value: 9 },
    { key: "color", value: "#ff0000" },
    { key: "width", value: 0.5 },
    { key: "description", value: "Schnitt dick" },
    { key: "row", value: 8 },
  ]);
});

test("the pen set chosen at the floor plan draws it with its pens, for the session and without a Working Change (#185)", async () => {
  const backend = musterhausBackend();
  const plan = await openMusterhaus(backend);
  expect(penSetChoice()).toHaveValue("pen-set-001");
  expect(
    within(penSetChoice())
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Standard"]);
  const standard = linePens(plan);
  expect(standard.length).toBeGreaterThan(0);
  // Pen 1, 0.13 mm at 1:100.
  expect(standard.every(({ color, width }) => color === "#000000" && width === 0.013)).toBe(true);
  // A second Pen Set from „Entwurf“, its pen 1 0.5 mm wide, kept by a Model Commit.
  const dialog = await openPenEditor();
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Entwurf" }));
  fireEvent.change(
    within(within(dialog).getByRole("group", { name: "Nummer 1" })).getByRole("textbox", {
      name: "Dicke (mm)",
    }),
    { target: { value: "0.5" } },
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Stifte" })).toBeNull());
  expect(await backend.modelCommit("Stiftset Entwurf", "")).toMatchObject({ status: "ok" });
  expect(
    within(penSetChoice())
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Standard", "Entwurf"]);
  expect(linePens(plan)).toEqual(standard);

  fireEvent.change(penSetChoice(), { target: { value: "pen-set-002" } });

  await waitFor(() => expect(penSetChoice()).toHaveValue("pen-set-002"));
  expect(linePens(plan)).toEqual(standard.map(() => ({ color: "#1d4ed8", width: 0.05 })));
  // Only for the session: neither a Working Change nor a step of Rückgängig.
  expect(await backend.modelCommit("Stiftset gewählt", "")).toEqual({
    status: "error",
    error: { message: "Keine Änderungen" },
  });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", "Rückgängig: Attribute ändern (Strg+Z)"),
  );

  fireEvent.change(penSetChoice(), { target: { value: "pen-set-001" } });

  await waitFor(() => expect(linePens(plan)).toEqual(standard));
});

test("the pen set Umbau is in the list Stiftset and draws every wall in the colour of its Renovation Status, new red, demolish yellow, existing black, with the widths of the pens (#327)", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 6 }, end: { x: 4, y: 6 } },
    ]),
  ];
  project.views = [
    { id: "view-001", viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
  ];
  const umbau = MOCK_SUPPLIED.penSet!.find(({ name }) => name === "Umbau")!;
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    attributes: {
      penSet: [
        ...MOCK_ATTRIBUTES.penSet,
        {
          id: "pen-set-002",
          values: { ...umbau.values, ...MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS },
        },
      ],
    },
  });
  const plan = await openMusterhaus(backend);
  expect(
    within(penSetChoice())
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Standard", "Umbau"]);
  await backend.changeObjectParameters(["wall-002"], [{ key: "renovationStatus", value: "demolish" }]);
  await backend.changeObjectParameters(["wall-003"], [{ key: "renovationStatus", value: "existing" }]);
  const colours = () =>
    (viewportContent(plan)?.plan?.lines ?? []).map(({ entityId, color }) => [entityId, color]);
  const standard = linePens(plan);

  fireEvent.change(penSetChoice(), { target: { value: "pen-set-002" } });

  await waitFor(() => expect(penSetChoice()).toHaveValue("pen-set-002"));
  expect(colours()).toEqual([
    ["wall-001", "#ff0000"],
    ["wall-002", "#ffcc00"],
    ["wall-003", "#000000"],
  ]);
  expect(linePens(plan).map(({ width }) => width)).toEqual(standard.map(({ width }) => width));

  fireEvent.change(penSetChoice(), { target: { value: "pen-set-001" } });

  await waitFor(() => expect(linePens(plan)).toEqual(standard));
});
