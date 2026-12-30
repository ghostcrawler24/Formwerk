import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape, type ProjectPoint } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Lauflinie und Breite einer ausgewählten Treppe in der Pet Palette (#610): am Punkt „Punkt der
// Lauflinie verschieben“ und „Knick löschen“, auf der Linie „Knick einfügen“, an der Laufkante
// „Laufbreite ändern“. Die Vorschau zeigt die Treppe, der Hinweis die Steigungen oder warum dort
// keine Treppe möglich ist.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** In the body of the stair, away from its line, its edges and its handles. */
const IN_STAIR = [-1.1, 0.3] as const;

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The floor plan of the Erdgeschoss, 3 m high, with the selected `stair-001` from (-3, 0) to
 * (1, 0), 1 m wide around its Walking Line unless the presets `stair` say otherwise. The
 * plan shows the project origin in its middle at 50 px per metre.
 */
async function planWithSelectedStair(
  stair: Record<string, string> = {},
  selectAt: readonly [number, number] = IN_STAIR,
): Promise<{ backend: MockBackendClient; plan: HTMLElement }> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes.push(mockStoreyScene("storey-001"));
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    toolPresets: { stair },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  // Drawn with the tool, so that the plan stays where it opened, on the origin.
  fireEvent.click(await findToolButton("Treppe"));
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  await within(infobox).findByRole("textbox", { name: /Laufbreite/ });
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  click(plan, ...selectAt);
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["stair-001"]));
  return { backend, plan };
}

function click(plan: HTMLElement, x: number, y: number): void {
  fireEvent.click(plan, clientPoint(plan, { x, y }));
}

function move(plan: HTMLElement, x: number, y: number): void {
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x, y }), pointerId: 1 });
}

function press(key: string): void {
  fireEvent.keyDown(document.body, { key });
}

function preview(plan: HTMLElement, kind: PreviewShape["kind"]): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === kind);
}

/** The entries of the open Pet Palette, each with whether it is greyed out. */
function entries(): [string, boolean][] {
  return within(screen.getByRole("toolbar", { name: "Pet Palette" }))
    .getAllByRole("button")
    .map((entry) => [
      entry.getAttribute("aria-label") ?? "",
      entry.getAttribute("aria-disabled") === "true",
    ]);
}

function entry(name: string): HTMLElement {
  return within(screen.getByRole("toolbar", { name: "Pet Palette" })).getByRole("button", { name });
}

/** The points of the Walking Line of the selected stair, as its handles show them. */
function handles(plan: HTMLElement): readonly ProjectPoint[] | undefined {
  return viewportContent(plan)?.stairHandles[0]?.points;
}

async function undoIs(title: string): Promise<void> {
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", `Rückgängig: ${title} (Strg+Z)`),
  );
}

test("the selected stair shows handles at the points of its Walking Line, and the Pet Palette fits the place", async () => {
  const { plan } = await planWithSelectedStair();
  expect(viewportContent(plan)?.stairHandles).toEqual([
    { entityId: "stair-001", points: [{ x: -3, y: 0 }, { x: 1, y: 0 }] },
  ]);

  click(plan, 1, 0);
  // The last two points stay.
  expect(entries()).toEqual([
    ["Punkt der Lauflinie verschieben", false],
    ["Knick löschen", true],
  ]);
  expect(entry("Knick löschen")).toHaveAttribute(
    "title",
    "Knick löschen: Ein Knick lässt sich nur löschen, solange zwei Punkte bleiben.",
  );
  press("Escape");
  press("Escape");

  await waitFor(() => expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull());
  if (viewportContent(plan)?.highlightedIds.length === 0) {
    click(plan, ...IN_STAIR);
  }
  click(plan, -1, 0);
  expect(entries()).toEqual([["Knick einfügen", false]]);
});

test("a point of the Walking Line goes to the next click, one Undo Step", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const editWalkingLine = vi.spyOn(backend, "editWalkingLine");

  click(plan, 1, 0);
  move(plan, 2, 0);
  expect(preview(plan, "polygon")).toEqual([
    {
      kind: "polygon",
      points: [
        { x: -3, y: -0.5 },
        { x: 2, y: -0.5 },
        { x: 2, y: 0.5 },
        { x: -3, y: 0.5 },
      ],
    },
  ]);
  expect(screen.getByText(/18 × 0.167 m, Auftritt 0.294 m\. Neue Lage des Punkts/)).toBeVisible();
  expect(editWalkingLine).not.toHaveBeenCalled();
  click(plan, 2, 0);

  await waitFor(() => expect(editWalkingLine).toHaveBeenCalledOnce());
  expect(editWalkingLine).toHaveBeenCalledWith({
    stairId: "stair-001",
    operation: { kind: "movePoint", index: 1, to: [2, 0] },
  });
  await waitFor(() => expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: 2, y: 0 }]));
  await undoIs("Punkt der Lauflinie verschieben");
  expect(preview(plan, "polygon")).toEqual([]);
});

test("Escape and a click on the point itself change nothing", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const editWalkingLine = vi.spyOn(backend, "editWalkingLine");

  click(plan, 1, 0);
  click(plan, 1, 0);
  expect(preview(plan, "polygon")).toEqual([]);
  click(plan, 1, 0);
  move(plan, 2, 0);
  press("Escape");
  expect(preview(plan, "polygon")).toEqual([]);

  expect(editWalkingLine).not.toHaveBeenCalled();
  expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: 1, y: 0 }]);
});

test("a Knick is inserted on the line and deleted again, each one Undo Step", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const editWalkingLine = vi.spyOn(backend, "editWalkingLine");

  click(plan, -1, 0);
  move(plan, -1, 1);
  // Two runs and the landing between them.
  expect(preview(plan, "polygon")).toHaveLength(3);
  click(plan, -1, 1);

  await waitFor(() =>
    expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: -1, y: 1 }, { x: 1, y: 0 }]),
  );
  expect(editWalkingLine).toHaveBeenCalledWith({
    stairId: "stair-001",
    operation: { kind: "insertPoint", segment: 0, point: [-1, 1] },
  });
  await undoIs("Knick einfügen");

  click(plan, -1, 1);
  fireEvent.click(entry("Knick löschen"));

  await waitFor(() => expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: 1, y: 0 }]));
  expect(editWalkingLine).toHaveBeenLastCalledWith({
    stairId: "stair-001",
    operation: { kind: "deletePoint", index: 1 },
  });
  await undoIs("Knick löschen");
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();
});

test("where no stair is possible the hint says why, a click sends nothing and the next one goes on", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const editWalkingLine = vi.spyOn(backend, "editWalkingLine");

  click(plan, -1, 0);
  // Beyond the Austritt the line would run back.
  move(plan, 2, 0);
  expect(
    screen.getByText(/Hier ist keine Treppe möglich: Die Lauflinie läuft auf sich selbst zurück/),
  ).toBeVisible();
  expect(preview(plan, "polygon")).toEqual([]);
  click(plan, 2, 0);
  expect(screen.getByText(/läuft auf sich selbst zurück/)).toBeVisible();
  expect(editWalkingLine).not.toHaveBeenCalled();

  click(plan, -1, 1);
  await waitFor(() => expect(editWalkingLine).toHaveBeenCalledOnce());
});

test("the width goes to the click at the edge; with the line in the middle to both sides, and the line stays", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const change = vi.spyOn(backend, "changeObjectParameters");

  click(plan, -1, 0.5);
  expect(entries()).toEqual([["Laufbreite ändern", false]]);
  move(plan, -1, 0.7);
  expect(preview(plan, "polygon")).toEqual([
    {
      kind: "polygon",
      points: [
        { x: -3, y: -0.7 },
        { x: 1, y: -0.7 },
        { x: 1, y: 0.7 },
        { x: -3, y: 0.7 },
      ],
    },
  ]);
  expect(screen.getByText("Laufbreite 1.40 m")).toBeVisible();
  click(plan, -1, 0.7);

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["stair-001"], [{ key: "width", value: 1.4 }]),
  );
  expect(change).toHaveBeenCalledOnce();
  await undoIs("Einstellungen ändern");
  expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: 1, y: 0 }]);
});

test("with the line on the left edge the stair grows to its right; the line itself is no edge", async () => {
  const { backend, plan } = await planWithSelectedStair(
    { walkingLineSide: "left" },
    [-1.1, -0.3],
  );
  const change = vi.spyOn(backend, "changeObjectParameters");

  click(plan, -1, -1);
  expect(entries()).toEqual([["Laufbreite ändern", false]]);
  click(plan, -1, -1.5);

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["stair-001"], [{ key: "width", value: 1.5 }]),
  );
  expect(handles(plan)).toEqual([{ x: -3, y: 0 }, { x: 1, y: 0 }]);
});

test("a typed length at the edge is the whole width", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const change = vi.spyOn(backend, "changeObjectParameters");

  click(plan, -1, 0.5);
  press("1");
  const field = await screen.findByRole("textbox", { name: "Länge" });
  fireEvent.change(field, { target: { value: "1.3" } });
  expect(preview(plan, "polygon")).toMatchObject([
    { points: [{ y: -0.65 }, { y: -0.65 }, { y: 0.65 }, { y: 0.65 }] },
  ]);
  fireEvent.keyDown(field, { key: "Enter" });

  await waitFor(() =>
    expect(change).toHaveBeenCalledWith(["stair-001"], [{ key: "width", value: 1.3 }]),
  );
});

test("a width that leaves no stair is not sent, and the hint says why", async () => {
  const { backend, plan } = await planWithSelectedStair();
  const change = vi.spyOn(backend, "changeObjectParameters");

  click(plan, -1, 0.5);
  click(plan, -1, -0.6);

  expect(
    screen.getByText(/Laufbreite, Steigung und Auftritt müssen größer als 0 sein/),
  ).toBeVisible();
  expect(change).not.toHaveBeenCalled();
});
