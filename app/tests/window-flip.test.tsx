import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342): in der Pet Palette einer
// ausgewählten Öffnung. Das Spiegeln tauscht bei der Tür die Bandseite, beim Fenster den
// Anschlag seiner Felder; „Aufschlag wechseln“ gibt es nur bei der Tür. Beides ist ein
// Undo-Schritt mit eigenem Titel, die Drehrichtung nach DIN folgt.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the holes of window-001 (1 m) and door-001 (4 m), beside the axis of the wall. */
const ON_WINDOW: Metres = { x: 1, y: 0.05 };
const ON_DOOR: Metres = { x: 4, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A window of wall-001 1.0 m wide at 1 m. */
const WINDOW: SceneOpening = {
  entityId: "window-001",
  hostId: "wall-001",
  kind: "window",
  centerDistance: 1,
  width: 1,
  bottom: 0.9,
  top: 2.15,
  ends: [
    [0.5, 0],
    [1.5, 0],
  ],
  exteriorSide: "left",
  warning: false,
  locked: false,
  aiAccess: "free",
};

/** A door of wall-001 0.9 m wide at 4 m, hinge and swing on the left (DIN rechts). */
const DOOR: SceneOpening = {
  entityId: "door-001",
  hostId: "wall-001",
  kind: "door",
  centerDistance: 4,
  width: 0.9,
  bottom: 0,
  top: 2.1,
  ends: [
    [3.55, 0],
    [4.45, 0],
  ],
  exteriorSide: null,
  hingeSide: "left",
  swingSide: "left",
  warning: false,
  locked: false,
  aiAccess: "free",
};

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001 and door-001. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [WINDOW, DOOR] }];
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

function click(plan: HTMLElement, point: Metres): void {
  const position = clientPoint(plan, point, CENTRE);
  fireEvent.pointerMove(plan, { ...position, pointerId: 1 });
  fireEvent.click(plan, position);
}

/** Selects the opening at `point` and opens its Pet Palette with a second click. */
function openPalette(plan: HTMLElement, point: Metres): void {
  click(plan, point);
  click(plan, point);
}

function palette(): HTMLElement {
  return screen.getByRole("toolbar", { name: "Pet Palette" });
}

/** The entries of the open Pet Palette by name, `[]` if it is closed. */
function entries(): string[] {
  const open = screen.queryByRole("toolbar", { name: "Pet Palette" });
  return open === null
    ? []
    : within(open)
        .getAllByRole("button")
        .map((entry) => entry.getAttribute("aria-label") ?? "");
}

/** The sides of door-001 as the backend has them now. */
async function doorSides(backend: MockBackendClient): Promise<[string, string]> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  const door = state.data.scenes[0].openings?.find(({ entityId }) => entityId === "door-001");
  return [String(door?.hingeSide), String(door?.swingSide)];
}

test("a selected window offers „Links/rechts spiegeln“ but not „Aufschlag wechseln“; the click mirrors it in one Undo Step of its own", async () => {
  const backend = musterhausBackend();
  const flipOpenings = vi.spyOn(backend, "flipOpenings");
  const plan = await openPlan(backend);
  // A window with a mullion and two fields: something to mirror.
  await backend.changeObjectParameters(
    ["window-001"],
    [
      { key: "division", value: true },
      { key: "division.mullions", value: [[{ key: "position", value: 0.3 }, { key: "width", value: 0.08 }]] },
      {
        key: "division.fields",
        value: [
          [{ key: "operation", value: "turn" }, { key: "hinge", value: "left" }],
          [{ key: "operation", value: "tiltTurn" }, { key: "hinge", value: "right" }],
        ],
      },
    ],
  );

  openPalette(plan, ON_WINDOW);

  expect(entries()).toContain("Links/rechts spiegeln");
  expect(entries()).not.toContain("Aufschlag wechseln");
  fireEvent.click(within(palette()).getByRole("button", { name: "Links/rechts spiegeln" }));

  await waitFor(() =>
    expect(flipOpenings).toHaveBeenCalledExactlyOnceWith({
      entityIds: ["window-001"],
      flip: "hinge",
    }),
  );
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.undo).toBe("Links/rechts spiegeln");
});

test("a selected door offers both; „Links/rechts spiegeln“ swaps the hinge side and „Aufschlag wechseln“ the swing side, each as its own Undo Step, and the DIN direction in the infobox follows", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);

  openPalette(plan, ON_DOOR);

  expect(entries()).toEqual([
    "Entlang der Wand verschieben",
    "Öffnung multiplizieren",
    "In andere Wand verschieben",
    "Links/rechts spiegeln",
    "Aufschlag wechseln",
    "In Wand einpassen",
    // #345
    "Als Typ speichern",
  ]);
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  expect(await within(infobox).findByRole("combobox", { name: "Drehrichtung" })).toHaveDisplayValue(
    "DIN rechts",
  );

  fireEvent.click(within(palette()).getByRole("button", { name: "Links/rechts spiegeln" }));
  await waitFor(async () => expect(await doorSides(backend)).toEqual(["right", "left"]));
  await waitFor(() =>
    expect(within(infobox).getByRole("combobox", { name: "Drehrichtung" })).toHaveDisplayValue(
      "DIN links",
    ),
  );
  const mirrored = await backend.projectState();
  expect(mirrored.status === "ok" && mirrored.data.undo).toBe("Links/rechts spiegeln");

  // The door stays selected, so one click on it opens the Pet Palette again.
  click(plan, ON_DOOR);
  fireEvent.click(within(palette()).getByRole("button", { name: "Aufschlag wechseln" }));
  await waitFor(async () => expect(await doorSides(backend)).toEqual(["right", "right"]));
  await waitFor(() =>
    expect(within(infobox).getByRole("combobox", { name: "Drehrichtung" })).toHaveDisplayValue(
      "DIN rechts",
    ),
  );
  const swung = await backend.projectState();
  expect(swung.status === "ok" && swung.data.undo).toBe("Aufschlag wechseln");
});
