import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";

/*
 * Der Sonderfang Teilung und Abstand (#122): über „Sonderfang“ in der Topbar wählt man
 * „Teilung“ mit n oder „Abstand“ mit einer Länge; dann fangen auf der Bezugslinie der Wand
 * die Teilungspunkte bzw. die Punkte im Abstand von beiden Enden.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** The mock with Musterhaus and the walls `walls` on its Erdgeschoss (none: empty). */
function wallsBackend(walls: Parameters<typeof mockStoreyScene>[1] = []): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  if (walls.length > 0) {
    project.scenes = [mockStoreyScene("storey-ground", walls)];
  }
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** Opens Musterhaus and returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await topbar().findByRole("button", { name: "Wand" });
  return plan;
}

/**
 * In the empty plan at 50 px per metre, the point (x, y) lies at (400 + 50·x, 300 − 50·y) px.
 */
function at(x: number, y: number, extra: { altKey?: boolean } = {}) {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y, pointerId: 1, ...extra };
}

/** Draws a wall with the wall tool from `start` to `end`, free points in the empty plan. */
async function drawWall(
  plan: HTMLElement,
  start: [number, number],
  end: [number, number],
  count: number,
): Promise<void> {
  fireEvent.click(plan, at(...start));
  fireEvent.click(plan, at(...end));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toHaveLength(count));
}

/** Opens „Sonderfang“ from the topbar and returns the dialog. */
async function openSpecialSnap(): Promise<HTMLElement> {
  fireEvent.click(topbar().getByRole("button", { name: "Sonderfang" }));
  return screen.findByRole("dialog", { name: "Sonderfang" });
}

/** Chooses „Teilung“ or „Abstand“ with `text` (or „Kein Sonderfang“) and confirms with OK. */
async function chooseSpecialSnap(
  choice: "Teilung" | "Abstand" | "Kein Sonderfang",
  text = "",
): Promise<void> {
  const dialog = await openSpecialSnap();
  fireEvent.click(within(dialog).getByRole("radio", { name: choice }));
  if (choice === "Teilung") {
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl der Teile" }), {
      target: { value: text },
    });
  } else if (choice === "Abstand") {
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Abstand (m)" }), {
      target: { value: text },
    });
  }
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  expect(screen.queryByRole("dialog", { name: "Sonderfang" })).toBeNull();
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

test("„Teilung 3“ over a 6 m wall near 2 m: the new wall starts 2 m from its start, marked „Teilung 1/3“, connected to its body", async () => {
  const backend = wallsBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  fireEvent.click(topbar().getByRole("button", { name: "Wand" }));
  await drawWall(plan, [0, 0], [6, 0], 1);

  await chooseSpecialSnap("Teilung", "3");
  expect(topbar().getByRole("button", { name: "Sonderfang" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  // 5 px right of and 3 px below 2 m, far from the middle (3, 0).
  fireEvent.pointerMove(plan, { ...at(2, 0), clientX: 505, clientY: 303 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "division", point: { x: 2, y: 0 }, text: "Teilung 1/3" },
  ]);
  expect(plan).toHaveTextContent("Teilung 1/3");
  fireEvent.click(plan, { clientX: 505, clientY: 303 });
  fireEvent.click(plan, at(2, 3));

  await waitFor(() =>
    expect(createWall).toHaveBeenLastCalledWith(
      expect.objectContaining({
        start: [2, 0],
        end: [2, 3],
        connections: { start: [], end: [], startOnBody: ["wall-001"] },
      }),
    ),
  );
});

test("„Abstand 1,2“ over a 5 m wall: the points 1.2 m from both ends snap; a distance beyond the length gives none", async () => {
  const plan = await openPlan(wallsBackend());
  fireEvent.click(topbar().getByRole("button", { name: "Wand" }));
  await drawWall(plan, [0, 0], [5, 0], 1);

  await chooseSpecialSnap("Abstand", "1,2");
  fireEvent.pointerMove(plan, { ...at(1.2, 0), clientX: 464, clientY: 303 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "distance", point: { x: 1.2, y: 0 }, text: "Abstand 1.20 m" },
  ]);
  fireEvent.pointerMove(plan, { ...at(3.8, 0), clientX: 586, clientY: 296 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "distance", point: { x: 3.8, y: 0 }, text: "Abstand 1.20 m" },
  ]);

  await chooseSpecialSnap("Abstand", "6");
  fireEvent.pointerMove(plan, { ...at(1.2, 0), clientX: 464, clientY: 303 });
  expect(markers(plan)).toEqual([
    expect.objectContaining({ snap: "referenceLine", point: { x: 1.28, y: 0 } }),
  ]);
});

test("„Teilung 3“ on an arc wall divides the length of the arc", async () => {
  // A half circle bulging to +y from (0, 0) to (4, 0), radius 2 around (2, 0): its thirds lie
  // at 120° and 60° around the centre, (1, √3) and (3, √3).
  const plan = await openPlan(
    wallsBackend([
      {
        entityId: "wall-001",
        start: { x: 0, y: 0 },
        end: { x: 4, y: 0 },
        measures: { arcAngle: 180 },
      },
    ]),
  );
  await chooseSpecialSnap("Teilung", "3");
  fireEvent.click(topbar().getByRole("button", { name: "Wand" }));
  // The plan shows all: the footprint from (−0.12, 0) to (4.12, 2.12) fills it around (2, 1.06).
  const scale = viewportContent(plan)?.pixelsPerMetre ?? 0;
  const pixel = (x: number, y: number) => ({
    clientX: 400 + scale * (x - 2),
    clientY: 300 - scale * (y - 1.06),
    pointerId: 1,
  });
  fireEvent.pointerMove(plan, pixel(1.05, Math.sqrt(3) - 0.02));
  expect(markers(plan)).toEqual([
    {
      kind: "snapMarker",
      snap: "division",
      point: { x: expect.closeTo(1, 9), y: expect.closeTo(Math.sqrt(3), 9) },
      text: "Teilung 1/3",
    },
  ]);
  fireEvent.pointerMove(plan, pixel(3.03, Math.sqrt(3)));
  expect(markers(plan)).toEqual([
    expect.objectContaining({
      snap: "division",
      point: { x: expect.closeTo(3, 9), y: expect.closeTo(Math.sqrt(3), 9) },
      text: "Teilung 2/3",
    }),
  ]);
});

test("n = 1, „abc“ or a distance of 0 or less are invalid: OK is greyed out, no special snap is chosen", async () => {
  await openPlan(wallsBackend());
  const dialog = await openSpecialSnap();
  const ok = within(dialog).getByRole("button", { name: "OK" });
  const parts = within(dialog).getByRole("textbox", { name: "Anzahl der Teile" });
  const distance = within(dialog).getByRole("textbox", { name: "Abstand (m)" });

  fireEvent.click(within(dialog).getByRole("radio", { name: "Teilung" }));
  for (const text of ["1", "abc", "2,5"]) {
    fireEvent.change(parts, { target: { value: text } });
    expect(parts).toHaveAttribute("aria-invalid", "true");
    expect(ok).toBeDisabled();
  }
  // Typing into a field chooses it.
  for (const text of ["0", "-1", "1 - 1"]) {
    fireEvent.change(distance, { target: { value: text } });
    expect(within(dialog).getByRole("radio", { name: "Abstand" })).toBeChecked();
    expect(distance).toHaveAttribute("aria-invalid", "true");
    expect(ok).toBeDisabled();
  }
  fireEvent.click(ok);
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  expect(screen.queryByRole("dialog", { name: "Sonderfang" })).toBeNull();
  expect(topbar().getByRole("button", { name: "Sonderfang" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  const reopened = await openSpecialSnap();
  expect(within(reopened).getByRole("radio", { name: "Kein Sonderfang" })).toBeChecked();
});

test("the special snap stays chosen over several walls until it is chosen off; Alt lifts it", async () => {
  const backend = wallsBackend();
  const watched = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  await chooseSpecialSnap("Teilung", "3");
  fireEvent.click(topbar().getByRole("button", { name: "Wand" }));
  await drawWall(plan, [0, 0], [6, 0], 1);
  await drawWall(plan, [0, 2], [6, 2], 2);
  expect(watched).toHaveBeenCalledTimes(2);

  // On both walls the thirds snap.
  fireEvent.pointerMove(plan, { ...at(4, 2), clientX: 603, clientY: 203 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "division", point: { x: 4, y: 2 }, text: "Teilung 2/3" },
  ]);
  fireEvent.pointerMove(plan, { ...at(4, 0), clientX: 603, clientY: 303 });
  expect(markers(plan)).toEqual([
    { kind: "snapMarker", snap: "division", point: { x: 4, y: 0 }, text: "Teilung 2/3" },
  ]);

  // Alt lifts every snap to points, the special snap too.
  fireEvent.pointerMove(plan, { ...at(4, 0), clientX: 603, clientY: 303, altKey: true });
  expect(markers(plan)).toEqual([]);

  // Chosen off, the pointer snaps onto the reference line again.
  await chooseSpecialSnap("Kein Sonderfang");
  expect(topbar().getByRole("button", { name: "Sonderfang" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  fireEvent.pointerMove(plan, { ...at(4, 0), clientX: 603, clientY: 303 });
  expect(markers(plan)).toEqual([
    expect.objectContaining({ snap: "referenceLine", point: { x: 4.06, y: 0 } }),
  ]);
});
