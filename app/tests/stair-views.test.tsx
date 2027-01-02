import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  ChangeResult,
  ErrorMessage,
  ParameterSetting,
  ProjectState,
  Result,
  SavedViewSetting,
  StoreyScene,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  MOCK_NEW_PROJECT_PEN_SETS,
  MOCK_SUPPLIED_RENOVATION_FILTERS,
} from "../src/backend/mock/Attributes";
import { mockSavedView } from "../src/backend/mock/SavedViews";
import { viewportContent } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton, showLeftPanels } from "./shellButtons";
import { showView } from "./displaySupport";

/*
 * Die Treppe in den Views (M24 mit M6) an Seam C: Der Mock zeichnet sie je View wie der Kern
 * (Seam B, `stair_views.rs`), „Darstellung in dieser View…“ gilt auch für sie, und das Werkzeug
 * zeichnet sie in einer Saved View.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const VIEW = "view-001";
const SAVED = "saved-view-001";
const STAIR = "stair-001";
/** „Neu und Bestand“, which hides what is demolished. */
const WITHOUT_DEMOLISHED = "renovation-filter-002";

afterEach(() => {
  vi.restoreAllMocks();
});

async function ok<T>(answer: Promise<Result<T, ErrorMessage>>): Promise<T> {
  const result = await answer;
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

async function accepted(answer: Promise<Result<ChangeResult, ErrorMessage>>): Promise<ProjectState> {
  const result = await ok(answer);
  expect(result.message ?? null).toBeNull();
  expect(result.status).toBe("accepted");
  return result.state;
}

/** Musterhaus with two Storeys and the Saved View „Umbau“ of the lower one. */
function backendWithViews(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 2.8 },
    { id: "storey-001", name: "Obergeschoss", elevation: 2.8, height: 2.8 },
  ];
  project.scenes = [mockStoreyScene("storey-ground"), mockStoreyScene("storey-001")];
  project.views = [
    { id: VIEW, viewType: "floorPlan", name: "Erdgeschoss", storeyId: "storey-ground" },
    { id: "view-002", viewType: "floorPlan", name: "Obergeschoss", storeyId: "storey-001" },
  ];
  project.savedViews = [mockSavedView(SAVED, "Umbau", VIEW, 50)];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    attributes: {
      penSet: MOCK_NEW_PROJECT_PEN_SETS,
      renovationFilter: MOCK_SUPPLIED_RENOVATION_FILTERS,
      criteriaSet: [
        {
          id: "criteria-001",
          values: {
            name: "Treppen",
            criteria: [
              [
                { key: "field", value: "type" },
                { key: "operator", value: "is" },
                { key: "value", value: "stair" },
              ],
            ],
          },
        },
      ],
      overrideRule: [
        {
          id: "override-rule-001",
          values: {
            name: "Treppen",
            criteriaSetRef: "criteria-001",
            color: "#999999",
            pen: 2,
            lineTypeRef: "line-type-002",
          },
        },
      ],
    },
  });
}

/** Creates a stair with handrail and numbers along x from 1 to 5.2 at `y`. */
function createStair(
  backend: MockBackendClient,
  y: number,
  status: "new" | "demolish",
): Promise<ProjectState> {
  return accepted(
    backend.createStair({
      baseStorey: "storey-ground",
      topStorey: "storey-001",
      walkingLine: [
        [1, y],
        [5.2, y],
      ],
      parameters: [
        { key: "handrail.enabled", value: true },
        { key: "plan.numbers", value: true },
        { key: "renovationStatus", value: status },
      ],
    }),
  );
}

/** That project with `stair-001`, to be demolished, and its Saved View open. */
async function withStair(): Promise<MockBackendClient> {
  const backend = backendWithViews();
  await ok(backend.openProject(FOLDER));
  await createStair(backend, 2, "demolish");
  await ok(backend.openSavedView(SAVED));
  return backend;
}

/** The scenes of the floor plan and of the Saved View with `settings`. */
async function shown(
  backend: MockBackendClient,
  settings: SavedViewSetting[],
): Promise<{ plan: StoreyScene; saved: StoreyScene }> {
  const state = await ok(showView(backend, SAVED, settings));
  return scenes(state);
}

function scenes(state: ProjectState): { plan: StoreyScene; saved: StoreyScene } {
  const saved = state.viewScenes?.[0].scene;
  if (saved === undefined) {
    throw new Error("the Saved View is open");
  }
  return { plan: state.scenes[0], saved };
}

const filter = (id: string): SavedViewSetting => ({
  setting: "combination",
  kind: "renovationFilter",
  id,
});

const stairs = (scene: StoreyScene) => (scene.stairs ?? []).map(({ entityId }) => entityId);

/** The Line Types of the lines of `kind`, each once. */
const lineTypes = (scene: StoreyScene, kind: "view" | "contour" | "symbol") => [
  ...new Set(
    scene.lines.filter((line) => line.kind === kind).map(({ lineType }) => lineType ?? null),
  ),
];

test("a rule and a View Override draw the stair, the Line Type only up to the break line", async () => {
  const backend = await withStair();

  const { plan, saved } = await shown(backend, [
    { setting: "overrideRules", ids: ["override-rule-001"] },
  ]);
  expect(saved.appearances).toEqual([{ entityId: STAIR, color: "#999999" }]);
  expect(saved.lines.every(({ pen }) => pen === 2)).toBe(true);
  expect(lineTypes(saved, "view")).toEqual(["line-type-002"]);
  expect(lineTypes(saved, "contour")).toEqual([null]);
  expect(new Set(lineTypes(saved, "symbol"))).toEqual(new Set(["builtin:hidden", null]));
  expect(plan.appearances ?? []).toEqual([]);

  const color: ParameterSetting[] = [{ key: "color", value: "#cc0000" }];
  const overridden = scenes(await accepted(backend.setViewOverride(VIEW, [STAIR], color)));
  for (const scene of [overridden.plan, overridden.saved]) {
    expect(scene.appearances).toEqual([{ entityId: STAIR, color: "#cc0000" }]);
  }
  const deleted = await accepted(backend.deleteObjects([STAIR]));
  expect(deleted.viewOverrides ?? []).toEqual([]);
});

test("the overview keeps the dot and leaves out handrail and numbers, „Nur Linien“ has no dot", async () => {
  const backend = await withStair();
  const { plan: detailed } = scenes(await ok(backend.projectState()));

  const overview: SavedViewSetting = {
    setting: "combination",
    kind: "modelViewOptions",
    id: "model-view-options-002",
  };
  const { saved: simple, plan } = await shown(backend, [overview]);
  expect(simple.cutPolygons).toEqual(detailed.cutPolygons);
  expect(simple.outlines).toEqual(detailed.outlines);
  expect(detailed.lines).toEqual(expect.arrayContaining(simple.lines));
  // At least the 21 digits and the rails.
  expect(simple.lines.length).toBeLessThan(detailed.lines.length - 21);
  expect(plan).toEqual(detailed);

  const { saved: wireframe } = await shown(backend, [{ setting: "style", value: "wireframe" }]);
  expect(wireframe.cutPolygons).toEqual([]);
  expect(wireframe.lines).toEqual(simple.lines);
});

test("an Umbau-Filter hides the stair in its view, also from a selection, and a new one shows there", async () => {
  const backend = await withStair();
  const { plan, saved } = await shown(backend, [filter(WITHOUT_DEMOLISHED)]);
  expect(stairs(plan)).toEqual([STAIR]);
  expect(stairs(saved)).toEqual([]);
  expect(saved.lines).toEqual([]);
  expect(await ok(backend.selectByCriteria([], "storey-ground", SAVED))).toEqual([]);
  expect(await ok(backend.selectByCriteria([], "storey-ground", null))).toEqual([STAIR]);

  const created = scenes(await createStair(backend, 5, "new"));
  expect(stairs(created.saved)).toEqual(["stair-002"]);
  expect(created.saved.appearances).toEqual([{ entityId: "stair-002", color: "#ff0000" }]);
});

/** Opens Musterhaus and its Saved View „Umbau“ from the Navigator. */
async function openSavedView(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Treppe");
  await showLeftPanels();
  const navigator = await screen.findByRole("region", { name: "Navigator" });
  fireEvent.doubleClick(within(navigator).getByRole("button", { name: /^Umbau 1:/ }));
  return screen.findByRole("img", { name: "Umbau" });
}

test("the tool draws a stair in a Saved View, whose context menu sets how the view draws it", async () => {
  const backend = backendWithViews();
  const setViewOverride = vi.spyOn(backend, "setViewOverride");
  const plan = await openSavedView(backend);
  const at = (x: number, y: number) => clientPoint(plan, { x, y }, viewportContent(plan)?.centre);

  fireEvent.click(await findToolButton("Treppe"));
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  await within(infobox).findByRole("textbox", { name: /Laufbreite/ });
  fireEvent.click(plan, at(-2, 0));
  fireEvent.click(plan, at(2, 0));
  fireEvent.keyDown(document.body, { key: "Enter" });
  const linesOfStair = () =>
    (viewportContent(plan)?.plan?.lines ?? []).filter(({ entityId }) => entityId === STAIR);
  await waitFor(() => expect(linesOfStair()).not.toEqual([]));
  fireEvent.keyDown(document.body, { key: "Escape" });

  fireEvent.contextMenu(plan, { button: 2, ...at(-1.1, 0.2) });
  const menu = await screen.findByRole("menu");
  fireEvent.click(
    within(menu).getByRole("menuitem", { name: "Darstellung in dieser View…" }),
  );
  const dialog = await screen.findByRole("dialog", { name: "Darstellung in dieser View" });
  fireEvent.click(await within(dialog).findByRole("checkbox", { name: "Farbe festlegen" }));
  fireEvent.change(within(dialog).getByLabelText("Farbe", { selector: "input[type=color]" }), {
    target: { value: "#cc0000" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(setViewOverride).toHaveBeenCalledOnce());
  expect(setViewOverride.mock.calls[0].slice(0, 2)).toEqual([VIEW, [STAIR]]);
  await waitFor(() =>
    expect(new Set(linesOfStair().map(({ color }) => color))).toEqual(new Set(["#cc0000"])),
  );
});
