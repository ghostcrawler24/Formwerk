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

// „Öffnung multiplizieren“ (#339): ein ausgewähltes Fenster über die Pet Palette entlang seiner
// Wand multiplizieren, mit Anzahl und Abstand je Kopie. Jede Kopie bekommt eine neue ID; ragt
// eine heraus oder überschneidet sie eine andere Öffnung, lehnt der Kern alles ab (#352).

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/** In the hole of window-001 (1 m), beside the axis of the wall. */
const ON_WINDOW_001: Metres = { x: 1, y: 0.05 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** A window of wall-001 1.0 m wide with its centre `centre` metres along it. */
function opening(entityId: string, centre: number): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width: 1,
    bottom: 0.9,
    top: 2.15,
    ends: [
      [centre - 0.5, 0],
      [centre + 0.5, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

/** The mock with Musterhaus: wall-001 from (0, 0) to (6, 0) with window-001 at 1 m. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [opening("window-001", 1)] }];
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

/** The entries of the open Pet Palette by name, `[]` if it is closed. */
function entries(): string[] {
  const open = screen.queryByRole("toolbar", { name: "Pet Palette" });
  return open === null
    ? []
    : within(open)
        .getAllByRole("button")
        .map((entry) => entry.getAttribute("aria-label") ?? "");
}

/** The centres of the openings as the backend has them now. */
async function centres(backend: MockBackendClient): Promise<Record<string, number>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  return Object.fromEntries(
    (state.data.scenes[0].openings ?? []).map(({ entityId, centerDistance }) => [
      entityId,
      centerDistance,
    ]),
  );
}

/** Selects window-001, if it is not, and opens its Pet Palette with a click on it. */
async function openPalette(plan: HTMLElement): Promise<void> {
  click(plan, ON_WINDOW_001);
  if (entries().length === 0) {
    click(plan, ON_WINDOW_001);
  }
}

/** Starts „Öffnung multiplizieren“ from the Pet Palette and fills in the dialog. */
async function multiplyWith(count: string, spacing: string, confirm = true): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Öffnung multiplizieren" }));
  const dialog = await screen.findByRole("dialog", { name: "Öffnung multiplizieren" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl" }), {
    target: { value: count },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Abstand je Kopie" }), {
    target: { value: spacing },
  });
  if (confirm) {
    fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  }
  return dialog;
}

test("the Pet Palette of a selected window offers „Öffnung multiplizieren“; the dialog asks for number and spacing and OK makes the copies in one change", async () => {
  const backend = musterhausBackend();
  const multiplyOpening = vi.spyOn(backend, "multiplyOpening");
  await openPalette(await openPlan(backend));
  expect(entries()).toContain("Öffnung multiplizieren");

  await multiplyWith("2", "1,5");

  await waitFor(() =>
    expect(multiplyOpening).toHaveBeenCalledExactlyOnceWith({
      entityId: "window-001",
      count: 2,
      distance: 1.5,
    }),
  );
  await waitFor(async () =>
    expect(await centres(backend)).toEqual({ "window-001": 1, "window-002": 2.5, "window-003": 4 }),
  );
  expect(screen.queryByRole("dialog", { name: "Öffnung multiplizieren" })).toBeNull();
  expect(entries()).toEqual([]);
});

test("a number below 1 or a spacing of 0 is refused in the dialog and OK stays greyed out", async () => {
  const backend = musterhausBackend();
  const multiplyOpening = vi.spyOn(backend, "multiplyOpening");
  await openPalette(await openPlan(backend));

  const dialog = await multiplyWith("0", "1,5", false);

  expect(within(dialog).getByText("Die Anzahl muss eine ganze Zahl ab 1 sein.")).toBeVisible();
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl" }), {
    target: { value: "1" },
  });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Abstand je Kopie" }), {
    target: { value: "0" },
  });
  expect(within(dialog).getByText("Der Abstand darf nicht 0 sein.")).toBeVisible();
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  expect(multiplyOpening).not.toHaveBeenCalled();
});

test("a copy onto the window is blocked with the kernel's message; a copy off the end of the wall is blocked too", async () => {
  const backend = musterhausBackend();
  const multiplyOpening = vi.spyOn(backend, "multiplyOpening");
  const plan = await openPlan(backend);
  await openPalette(plan);

  await multiplyWith("1", "0,5");

  await waitFor(() => expect(multiplyOpening).toHaveBeenCalledTimes(1));
  const answer = await multiplyOpening.mock.results[0].value;
  expect(answer.status === "ok" ? answer.data.status : answer.status).toBe("blocked");
  expect(answer.status === "ok" ? answer.data.message : "").toContain(
    "Die Öffnung wurde nicht multipliziert",
  );
  expect(await centres(backend)).toEqual({ "window-001": 1 });

  await openPalette(plan);
  // From 6.5 to 7.5 m, no longer touching the wall of 6 m; one only reaching beyond it is
  // allowed (ADR 0018).
  await multiplyWith("1", "6");

  await waitFor(() => expect(multiplyOpening).toHaveBeenCalledTimes(2));
  const beyond = await multiplyOpening.mock.results[1].value;
  expect(beyond.status === "ok" ? beyond.data.status : beyond.status).toBe("blocked");
  expect(beyond.status === "ok" ? beyond.data.message : "").toContain("does not touch its host wall");
  expect(await centres(backend)).toEqual({ "window-001": 1 });
});
