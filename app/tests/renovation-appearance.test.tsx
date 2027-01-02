import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { previewContent, type AttributePreview } from "../src/preview";
import { viewportContent } from "../src/viewport";
import { chooseFromMenu } from "./shellButtons";
import { showView } from "./displaySupport";

/*
 * How an Umbau-Filter draws each Renovation Status (#587) at Seam C: the editor „Umbau-Filter“
 * has per status a pen, a colour and a Line Type, each optional, with a preview of the line;
 * they apply in the floor plan on top of the Pen Set, and empty fields leave it as it is.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus with wall-001 (new) and wall-002 (demolish) along x. */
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

async function openPlan(): Promise<HTMLElement> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await backend.changeObjectParameters(
    ["wall-002"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  return plan;
}

/** The colours of the lines of the component `entityId` in the plan, each once. */
function colours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map((line) => line.color))];
}

/** Whether every line of the component `entityId` in the plan is dashed. */
function dashed(plan: HTMLElement, entityId: string): boolean {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  const of = lines.filter((line) => line.entityId === entityId);
  return of.length > 0 && of.every((line) => line.dashes !== undefined);
}

/** What the preview of the status `label` shows, once the attributes are loaded. */
function preview(dialog: HTMLElement, label: string): AttributePreview | null | undefined {
  return previewContent(within(dialog).getByRole("group", { name: `Vorschau ${label}` }));
}

test("the editor „Umbau-Filter“ sets pen, colour and Line Type per status with a preview, and the plan draws them", async () => {
  const plan = await openPlan();
  const own = colours(plan, "wall-001");
  expect(dashed(plan, "wall-002")).toBe(false);

  await chooseFromMenu("Attribute", "Umbau-Filter");
  const dialog = await screen.findByRole("dialog", { name: "Umbau-Filter" });
  await within(dialog).findByRole("option", { name: /Neu und Bestand/ });
  for (const status of ["Bestand", "Abbruch", "Neu"]) {
    expect(within(dialog).getByRole("combobox", { name: `${status} Linientyp` })).toHaveValue("");
    expect(
      within(dialog).getByRole("checkbox", { name: `${status} Farbe festlegen` }),
    ).not.toBeChecked();
    // Nothing set: the line as the Stiftset draws it.
    await waitFor(() =>
      expect(preview(dialog, status)).toEqual({
        kind: "statusLine",
        color: null,
        width: null,
        dashes: [],
        scale: "paper",
      }),
    );
  }

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Abbruch Farbe festlegen" }));
  fireEvent.change(within(dialog).getByLabelText("Abbruch Farbe", { selector: "input[type=color]" }), {
    target: { value: "#ffcc00" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Abbruch Linientyp" }), {
    target: { value: "line-type-002" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Neu Stift" }), {
    target: { value: "2" },
  });

  expect(preview(dialog, "Abbruch")).toEqual({
    kind: "statusLine",
    color: "#ffcc00",
    width: null,
    dashes: [{ dash: 3, gap: 1.5 }],
    scale: "paper",
  });
  // The pen 2 of the first Stiftset, its colour and width.
  expect(preview(dialog, "Neu")).toMatchObject({ color: "#000000", width: 0.25 });

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Umbau-Filter" })).toBeNull());

  await waitFor(() => expect(colours(plan, "wall-002")).toEqual(["#ffcc00"]));
  expect(dashed(plan, "wall-002")).toBe(true);
  expect(colours(plan, "wall-001")).toEqual(own);
  expect(dashed(plan, "wall-001")).toBe(false);
});

test("a new project of the mock leaves the colours to the Stiftset, „Alle · SIA-Farben“ draws the statuses in SIA colours, „Alle · Graustufen“ in grey with demolition dashed", async () => {
  const backend = new MockBackendClient({ folders: { [FOLDER]: { files: [] } } });
  await backend.createProject(FOLDER);
  const wall = (y: number) => ({
    baseStorey: "storey-ground",
    start: [0, y] as [number, number],
    end: [4, y] as [number, number],
    parameters: [],
    connections: { start: [], end: [] },
  });
  await backend.createWall(wall(0));
  await backend.createWall(wall(3));
  await backend.changeObjectParameters(
    ["wall-002"],
    [{ key: "renovationStatus", value: "demolish" }],
  );

  const plain = await backend.projectState();
  expect(plain.status === "ok" && plain.data.scenes[0].appearances).toBeUndefined();

  const sia = await showView(backend, "view-001", [
    { setting: "combination", kind: "renovationFilter", id: "renovation-filter-010" },
  ]);
  const scene = sia.status === "ok" ? sia.data.scenes[0] : undefined;
  expect(scene?.appearances).toEqual([
    { entityId: "wall-001", color: "#ff0000" },
    { entityId: "wall-002", color: "#ffcc00" },
  ]);

  // A new wall has the first solid Line Type on its contour, like the core (#178).
  const lineTypes = (of: typeof scene, entityId: string) => [
    ...new Set(
      of?.lines.filter((line) => line.entityId === entityId).map((line) => line.lineType ?? null),
    ),
  ];
  expect(lineTypes(scene, "wall-002")).toEqual(["line-type-001"]);

  const grey = await showView(backend, "view-001", [
    { setting: "combination", kind: "renovationFilter", id: "renovation-filter-004" },
  ]);
  const drawn = grey.status === "ok" ? grey.data.scenes[0] : undefined;
  expect(drawn?.appearances).toEqual([
    { entityId: "wall-001", color: "#000000" },
    { entityId: "wall-002", color: "#999999" },
  ]);
  expect(lineTypes(drawn, "wall-002")).toEqual(["line-type-002"]);
  expect(lineTypes(drawn, "wall-001")).toEqual(["line-type-001"]);
  expect(drawn?.lineTypes.map(({ id }) => id)).toEqual(["line-type-001", "line-type-002"]);
});
