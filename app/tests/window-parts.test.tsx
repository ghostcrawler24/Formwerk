import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Rahmen, Glas, Fensterbank und Einbau des Fensters (#333): die Gruppen Rahmen, Verglasung und
// Fensterbank im Einstellungsdialog, das berechnete Rahmenmaß, die Felder einer Fensterbank erst,
// wenn sie eingeschaltet ist, das leere Fenster ohne Rahmen und Glas, und das Fenster mit seinem
// Körper in 3D: ein Klick wählt es, Strg+A nimmt es mit.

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

/** The settings of window-001, opened with a double click into its hole. */
async function windowSettings(plan: HTMLElement): Promise<HTMLElement> {
  const point = clientPoint(plan, ON_WINDOW, CENTRE);
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

function groups(dialog: HTMLElement): (string | null | undefined)[] {
  return within(dialog)
    .getAllByRole("group")
    .map((group) => group.querySelector("legend")?.textContent);
}

test("the settings of a window have the groups Rahmen, Verglasung and Fensterbank; the frame size is computed and cannot be changed", async () => {
  const dialog = await windowSettings(await openPlan(musterhausBackend()));

  expect(groups(dialog)).toEqual([
    // The type (#344).
    "Aufbau",
    "Lage",
    // The corner window (#441).
    "Eckfenster",
    "Maße",
    // The shape (#439).
    "Form",
    "Höhe",
    "Rahmen",
    "Teilung",
    "Verglasung",
    "Fensterbank",
    "Laibung",
    "Darstellung",
    "Allgemein",
  ]);
  const frame = within(dialog).getByRole("group", { name: "Rahmen" });
  expect(within(frame).getByRole("combobox", { name: "Ansichtsbreiten" })).toHaveValue("coupled");
  expect(within(frame).getByRole("textbox", { name: "Ansichtsbreite (m)" })).toHaveValue("0.07");
  expect(within(frame).queryByRole("textbox", { name: "Ansichtsbreite oben (m)" })).toBeNull();
  const glazing = within(dialog).getByRole("group", { name: "Verglasung" });
  expect(within(glazing).getByRole("textbox", { name: "Glasdicke (m)" })).toHaveValue("0.02");
  // The rough opening of 1.20 m less 1 cm of gap on either side.
  const frameWidth = within(dialog).getByRole("textbox", { name: "Rahmenmaß Breite (m)" });
  expect(frameWidth).toHaveValue("1.18");
  expect(frameWidth).toHaveAttribute("readonly");
});

test("the fields of a sill appear once it is switched on, the widths per side once they are chosen", async () => {
  const dialog = await windowSettings(await openPlan(musterhausBackend()));
  const sill = within(dialog).getByRole("group", { name: "Fensterbank" });
  expect(within(sill).queryByRole("textbox", { name: "Ausladung außen (m)" })).toBeNull();

  fireEvent.click(within(sill).getByRole("checkbox", { name: "Fensterbank außen" }));
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Ansichtsbreiten" }), {
    target: { value: "perSide" },
  });

  expect(within(sill).getByRole("textbox", { name: "Ausladung außen (m)" })).toBeVisible();
  expect(within(sill).queryByRole("textbox", { name: "Ausladung innen (m)" })).toBeNull();
  const frame = within(dialog).getByRole("group", { name: "Rahmen" });
  expect(within(frame).getByRole("textbox", { name: "Ansichtsbreite oben (m)" })).toBeVisible();
  expect(within(frame).queryByRole("textbox", { name: "Ansichtsbreite (m)" })).toBeNull();
});

test("an empty window has neither frame nor glazing in its settings, but its sills", async () => {
  const backend = musterhausBackend();
  const dialog = await windowSettings(await openPlan(backend));

  fireEvent.change(within(dialog).getByRole("combobox", { name: "Art" }), {
    target: { value: "empty" },
  });

  expect(groups(dialog)).toEqual([
    // The type (#344).
    "Aufbau",
    "Lage",
    // The corner window (#441).
    "Eckfenster",
    "Maße",
    // The shape (#439).
    "Form",
    "Höhe",
    "Rahmen",
    "Fensterbank",
    "Laibung",
    "Darstellung",
    "Allgemein",
  ]);
  const frame = within(dialog).getByRole("group", { name: "Rahmen" });
  expect(within(frame).getAllByRole("combobox").map((field) => field.getAttribute("aria-label")))
    .toEqual(["Art"]);
  expect(within(frame).queryByRole("textbox")).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const values = await backend.objectParameters(["window-001"]);
  expect(values.status === "ok" && values.data.find(({ key }) => key === "windowKind")?.value).toBe(
    "empty",
  );
});

test("in 3D the window has a body of its own: a click selects it, Strg+A takes it along", async () => {
  await openPlan(musterhausBackend());
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });
  expect(modelViewportContent(view)?.objectIds).toContain("window-001");

  // The camera looks at the middle of the meshes, where the window stands in its wall.
  fireEvent.click(view, { clientX: 400, clientY: 300 });
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["window-001"]);

  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  expect(modelViewportContent(view)?.highlightedIds).toEqual(["wall-001", "window-001"]);
});
