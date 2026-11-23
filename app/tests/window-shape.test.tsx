import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Rund- und Bogenfenster (#439): die Gruppe Form im Einstellungsdialog mit dem Feld Form und,
// nur beim Stichbogen, der Stichhöhe; dieselben Felder in der Infobox; ein Rundfenster, das
// nicht so breit wie hoch ist, lehnt der Kern ab.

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
  locked: false,
  aiAccess: "free",
};

afterEach(() => {
  vi.restoreAllMocks();
});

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

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Fenster");
  return plan;
}

/** Selects window-001 with a click into its hole. */
function selectWindow(plan: HTMLElement): void {
  const point = clientPoint(plan, ON_WINDOW, CENTRE);
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
}

/** The settings of window-001, opened with a double click into its hole. */
async function windowSettings(plan: HTMLElement): Promise<HTMLElement> {
  selectWindow(plan);
  fireEvent.dblClick(plan, clientPoint(plan, ON_WINDOW, CENTRE));
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

/** window-001 as the backend has it now. */
async function theWindow(backend: MockBackendClient): Promise<SceneOpening | undefined> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return state.data.scenes[0].openings?.find(({ entityId }) => entityId === "window-001");
}

test("the group Form of the settings sets the shape; the rise shows only with a segmental arch", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const dialog = await windowSettings(await openPlan(backend));
  const shape = within(dialog).getByRole("group", { name: "Form" });
  const form = within(shape).getByRole("combobox", { name: "Form" });
  expect(form).toHaveValue("rectangle");
  expect(
    within(form)
      .getAllByRole("option")
      .map((option) => option.textContent),
  ).toEqual(["Rechteck", "Stichbogen", "Rundbogen", "Rund"]);
  expect(within(shape).queryByRole("textbox", { name: "Stichhöhe (m)" })).toBeNull();

  fireEvent.change(form, { target: { value: "segmentalArch" } });
  const rise = within(shape).getByRole("textbox", { name: "Stichhöhe (m)" });
  expect(rise).toHaveValue("0.20");
  fireEvent.change(rise, { target: { value: "0.3" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["window-001"],
    expect.arrayContaining([
      { key: "shape", value: "segmentalArch" },
      { key: "archRise", value: 0.3 },
    ]),
  );
  const window001 = await theWindow(backend);
  expect([window001?.shape, window001?.archRise]).toEqual(["segmentalArch", 0.3]);
});

test("the infobox of the selected window has the shape, and the rise of a segmental arch", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  selectWindow(plan);
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  const form = await within(infobox).findByRole("combobox", { name: "Form" });
  expect(form).toHaveValue("rectangle");
  expect(within(infobox).queryByRole("textbox", { name: "Stichhöhe" })).toBeNull();

  fireEvent.change(form, { target: { value: "segmentalArch" } });

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["window-001"], [{ key: "shape", value: "segmentalArch" }]),
  );
  expect(await within(infobox).findByRole("textbox", { name: "Stichhöhe" })).toHaveValue("0.20");
});

test("a round window not as wide as high is refused with the kernel's message", async () => {
  const backend = musterhausBackend();
  const dialog = await windowSettings(await openPlan(backend));

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Form" }), {
    target: { value: "round" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(
    (await screen.findAllByText(/shape round must be as wide as high, not 1\.2 × 1\.4/)).length,
  ).toBeGreaterThan(0);
  expect((await theWindow(backend))?.shape).toBeUndefined();
});
