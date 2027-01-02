import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockSceneWall,
  mockStoreyScene,
  mockWallMesh,
} from "../src/backend/MockBackendClient";
import { Viewport, viewportContent, type ViewportScene } from "../src/viewport";
import { showingMocks } from "./meshSupport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Schichtlinien und Endlinien (#180) at Seam C: the columns of the Aufbau-Editor, the fields
// of the wall and the floor plan's dashed boundary line.

const FOLDER = "C:\\Projekte\\Musterhaus";

const LINE_TYPES = ["–", "Durchgezogen", "Gestrichelt", "Fein gestrichelt", "Strichpunkt"];

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0, 0.24 m thick, 4 m along x: at y ≈ 300 px in the plan. */
function musterhausBackend(): MockBackendClient {
  const project: ProjectState = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Opens the editor „Aufbauten“ of the menu „Attribute“, once its entries are listed. */
async function openAssemblies(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Aufbauten" }));
  const dialog = await screen.findByRole("dialog", { name: "Aufbauten" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Außenwand verputzt/,
  });
  return dialog;
}

/** The settings dialog of wall-001, opened with a double click, once its fields are there. */
async function wallSettings(plan: HTMLElement): Promise<HTMLElement> {
  // The plan opens on the middle of the wall, (2, 0).
  const at = clientPoint(plan, { x: 2, y: 0 }, { x: 2, y: 0 });
  fireEvent.click(plan, at);
  fireEvent.click(plan, at);
  fireEvent.dblClick(plan, at);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  return dialog;
}

test("each layer of an assembly sets pen and line type of its boundary and end lines, empty for the contour pen and solid", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  const dialog = await openAssemblies();
  const layers = within(dialog).getByRole("table", { name: "Schichten" });
  // The lines of a layer stand below the table, in the group of the chosen layer (#275).
  const ofLayer = (name: string, row: number) => {
    fireEvent.click(within(layers).getByRole("button", { name: `Schicht ${row} wählen` }));
    return within(within(dialog).getByRole("group", { name: `Schicht ${row}` })).getByRole(
      "combobox",
      { name },
    );
  };
  const pen = ofLayer;
  const lineType = ofLayer;
  expect(pen("Stift der Schichtlinie", 1)).toHaveValue("");
  expect(lineType("Linientyp der Schichtlinie", 1)).toHaveValue("");
  expect(pen("Stift der Endlinie", 1)).toHaveValue("");
  expect(lineType("Linientyp der Endlinie", 1)).toHaveValue("");
  expect(
    within(lineType("Linientyp der Endlinie", 1))
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(LINE_TYPES);

  fireEvent.change(pen("Stift der Schichtlinie", 1), { target: { value: "3" } });
  fireEvent.change(lineType("Linientyp der Schichtlinie", 1), {
    target: { value: "line-type-002" },
  });
  fireEvent.change(lineType("Linientyp der Endlinie", 2), { target: { value: "line-type-004" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Zeile hinzufügen" }));
  // A new layer has none either: not the first Line Type.
  expect(lineType("Linientyp der Schichtlinie", 4)).toHaveValue("");
  expect(lineType("Linientyp der Endlinie", 4)).toHaveValue("");
  fireEvent.change(within(layers).getByRole("textbox", { name: "Dicke (m) in Zeile 4" }), {
    target: { value: "0.01" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Aufbauten" })).toBeNull());
  const row = (
    material: string,
    thickness: number,
    kind: string,
    lines: [number | null, string | null, number | null, string | null],
    position?: number,
  ) => [
    { key: "materialRef", value: material },
    { key: "thickness", value: thickness },
    { key: "kind", value: kind },
    { key: "boundaryPen", value: lines[0] },
    { key: "boundaryLineTypeRef", value: lines[1] },
    { key: "endPen", value: lines[2] },
    { key: "endLineTypeRef", value: lines[3] },
    { key: "hatchOrientation", value: null },
    ...(position === undefined ? [] : [{ key: "row", value: position }]),
  ];
  expect(change).toHaveBeenCalledWith([
    {
      action: "change",
      id: "assembly-001",
      settings: [
        {
          key: "layers",
          value: [
            row("material-001", 0.015, "finish", [3, "line-type-002", null, null], 0),
            row("material-002", 0.3, "core", [null, null, null, "line-type-004"], 1),
            row("material-001", 0.05, "finish", [null, null, null, null], 2),
            row("material-001", 0.01, "core", [null, null, null, null]),
          ],
        },
      ],
    },
  ]);
});

test("the wall overrides pen and line type of all its boundaries under Darstellung, empty for those of the assembly", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  const dialog = await wallSettings(plan);
  const display = within(dialog)
    .getAllByRole("group")
    .find((group) => group.querySelector("legend")?.textContent === "Darstellung")!;
  const pen = within(display).getByRole("combobox", { name: "Stift der Schichtlinien" });
  const lineType = within(display).getByRole("combobox", { name: "Linientyp der Schichtlinien" });
  expect(pen).toHaveValue("");
  expect(lineType).toHaveValue("");
  expect(within(lineType).getAllByRole("option").map((option) => option.textContent)).toEqual(
    LINE_TYPES,
  );

  fireEvent.change(pen, { target: { value: "7" } });
  fireEvent.change(lineType, { target: { value: "line-type-003" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Einstellungen" })).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [
      { key: "boundaryPen", value: 7 },
      { key: "boundaryLineTypeRef", value: "line-type-003" },
    ],
  );
});

/**
 * A viewport of 800 × 600 px without renderer, as in plan-cut.test.ts: the point (x, y)
 * lies at (400 + 50·x, 300 − 50·y) px before anyone zooms.
 */
function openViewport(): { viewport: Viewport; host: HTMLElement } {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { renderer: "none", geometryOf }),
  );
  opened.push({ viewport, host });
  return { viewport, host };
}

test("the floor plan draws a boundary dashed in its pen and the end lines of its layers solid", () => {
  const { viewport, host } = openViewport();
  const line = (
    kind: "contour" | "boundary" | "end",
    layer: number | null,
    points: [number, number][],
    pen: number,
    lineType: string | null,
  ) => ({ entityId: "wall-001", points, pen, kind, layer, lineType });
  // wall-001 along x from 0 to 4 with two layers 0.12 m thick: its boundary at y = 0 in
  // „Gestrichelt“ (3 mm dash, 1.5 mm gap on paper) and pen 3, its ends per layer solid.
  const scene: ViewportScene = {
    meshes: [mockWallMesh("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
    walls: [mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 })],
    cutPolygons: [],
    outlines: [
      {
        entityId: "wall-001",
        points: [
          [0, -0.12],
          [4, -0.12],
          [4, 0.12],
          [0, 0.12],
        ],
        pen: 1,
        kind: "cut",
      },
    ],
    lines: [
      line("boundary", 0, [
        [0, 0],
        [4, 0],
      ], 3, "line-type-002"),
      line("end", 0, [
        [0, 0],
        [0, 0.12],
      ], 1, null),
      line("end", 1, [
        [0, -0.12],
        [0, 0],
      ], 1, null),
    ],
    lineTypes: [
      { id: "line-type-002", kind: "dashed", dashes: [{ dash: 3, gap: 1.5 }], scale: "paper" },
    ],
    hatchPatterns: [],
    pens: [
      { number: 1, color: "#000000", width: 0.13 },
      { number: 3, color: "#ff0000", width: 0.35 },
    ],
  };

  viewport.setScene(scene);

  expect(
    viewportContent(host)?.plan?.lines.map(({ kind, color, dashes, pieces }) => ({
      kind,
      color,
      dashes,
      pieces,
    })),
  ).toEqual([
    // 3 mm and 1.5 mm on paper are 0.3 m and 0.15 m at 1:100: nine dashes along 4 m.
    { kind: "boundary", color: "#ff0000", dashes: [{ dash: 0.3, gap: 0.15 }], pieces: 9 },
    { kind: "end", color: "#000000", dashes: undefined, pieces: undefined },
    { kind: "end", color: "#000000", dashes: undefined, pieces: undefined },
  ]);
});
