import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ParameterValue, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Teilung des Fensters und Fensterband (#341): die Gruppe Teilung im Einstellungsdialog, ihre
// Tabellen Pfosten, Kämpfer und Felder erst, wenn das Fenster geteilt ist, und je Feld
// Öffnungsart und Anschlag.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001 and of window-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the hole of window-001, beside the axis of the wall. */
const ON_WINDOW: Metres = { x: 3, y: 0.05 };

/** window-001 of wall-001: 1.2 m wide round 3 m along it, from 0.90 m up to 2.30 m. */
const WINDOW: SceneOpening = {
  entityId: "window-001",
  hostId: "wall-001",
  kind: "window",
  centerDistance: 3,
  width: 1.2,
  bottom: 0.9,
  top: 2.3,
  ends: [
    [2.4, 0],
    [3.6, 0],
  ],
  exteriorSide: "left",
  warning: false,
  locked: false,
  aiAccess: "free",
};

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001 in its middle. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [WINDOW] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** The settings of window-001, opened with a double click into its hole in the plan. */
async function windowSettings(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  const point = clientPoint(plan, ON_WINDOW, CENTRE);
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

/** The value of the parameter `key` of window-001 in `backend`. */
async function value(backend: MockBackendClient, key: string): Promise<ParameterValue | null> {
  const values = await backend.objectParameters(["window-001"]);
  if (values.status !== "ok") {
    throw new Error(values.error.message);
  }
  return values.data.find((parameter) => parameter.key === key)?.value ?? null;
}

/** The cells `keys` of each row of the table `rows`, without the position of the row. */
function cells(rows: ParameterValue | null, keys: string[]): (ParameterValue | null)[][] {
  return (Array.isArray(rows) ? rows : []).map((row) =>
    keys.map((key) => row.find((cell) => cell.key === key)?.value ?? null),
  );
}

test("the group Teilung shows its tables of mullions, transoms and fields only once the window is divided", async () => {
  const dialog = await windowSettings(musterhausBackend());
  const division = within(dialog).getByRole("group", { name: "Teilung" });
  expect(within(division).queryByRole("table", { name: "Pfosten" })).toBeNull();

  fireEvent.click(within(division).getByRole("checkbox", { name: "Teilung" }));

  expect(within(division).getByRole("table", { name: "Pfosten" })).toBeVisible();
  expect(within(division).getByRole("table", { name: "Kämpfer" })).toBeVisible();
  // Without a mullion or transom the window is one fixed field.
  const fields = within(division).getByRole("table", { name: "Felder" });
  expect(within(fields).getByRole("combobox", { name: "Öffnungsart in Zeile 1" })).toHaveValue(
    "fixed",
  );
  expect(within(fields).queryByRole("combobox", { name: "Öffnungsart in Zeile 2" })).toBeNull();
});

test("a mullion added in the dialog divides the window into two fields, each with its operation and hinge", async () => {
  const backend = musterhausBackend();
  const dialog = await windowSettings(backend);
  const division = within(dialog).getByRole("group", { name: "Teilung" });
  fireEvent.click(within(division).getByRole("checkbox", { name: "Teilung" }));
  const mullions = within(division).getByRole("table", { name: "Pfosten" });
  fireEvent.click(
    within(mullions.parentElement as HTMLElement).getByRole("button", { name: "Zeile hinzufügen" }),
  );
  fireEvent.change(within(mullions).getByRole("textbox", { name: "Lage von links (m) in Zeile 1" }), {
    target: { value: "0.59" },
  });
  fireEvent.change(within(mullions).getByRole("textbox", { name: "Breite (m) in Zeile 1" }), {
    target: { value: "0.08" },
  });
  const fields = within(division).getByRole("table", { name: "Felder" });
  fireEvent.change(within(fields).getByRole("combobox", { name: "Öffnungsart in Zeile 1" }), {
    target: { value: "turn" },
  });
  fireEvent.change(within(fields).getByRole("combobox", { name: "Anschlag in Zeile 1" }), {
    target: { value: "right" },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(cells(await value(backend, "division.mullions"), ["position", "width"])).toEqual([
    [0.59, 0.08],
  ]);
  // The field shown before the mullion is the first; the new place is fixed.
  expect(cells(await value(backend, "division.fields"), ["operation", "hinge"])).toEqual([
    ["turn", "right"],
    ["fixed", null],
  ]);
});

test("two windows with tables of the same content show them as the same, not as varied", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  const second: SceneOpening = {
    ...WINDOW,
    entityId: "window-002",
    centerDistance: 1,
    ends: [
      [0.4, 0],
      [1.6, 0],
    ],
  };
  project.scenes = [{ ...scene, openings: [WINDOW, second] }];
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  await backend.openProject(FOLDER);
  const both = ["window-001", "window-002"];
  const mullion = [
    { key: "position", value: 0.59 },
    { key: "width", value: 0.08 },
  ];
  for (const id of both) {
    // Each window its own table, of the same content.
    const changed = await backend.changeObjectParameters(
      [id],
      [
        { key: "division", value: true },
        { key: "division.mullions", value: [structuredClone(mullion)] },
      ],
    );
    expect(changed.status === "ok" && changed.data.status).toBe("accepted");
  }

  const values = await backend.objectParameters(both);

  const mullions =
    values.status === "ok" ? values.data.find(({ key }) => key === "division.mullions") : null;
  expect(mullions?.varied).toBe(false);
  expect(cells(mullions?.value ?? null, ["position", "width"])).toEqual([[0.59, 0.08]]);
});
