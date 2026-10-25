import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, toolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

/*
 * Die Arbeitsumgebung (#117): der Dialog „Arbeitsumgebung“ im Menü Einstellungen stellt den
 * Fangradius für die Sitzung ein und zeigt die Winkel-Liste. Nichts davon geht ans Backend.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0). When the plan opens, it shows them in its middle at
 * 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** 15 px straight below the start (0, 0) of wall-001, so 15 px from its end and its line. */
const BELOW_START_OF_WALL_001 = { x: 0, y: -0.09375 };

/** Every method of the backend called after this, in order. */
function watchBackend(backend: MockBackendClient): () => string[] {
  const names = Object.getOwnPropertyNames(MockBackendClient.prototype).filter(
    (name) => name !== "constructor",
  ) as (keyof MockBackendClient)[];
  const spies = names.map((name) => ({ name, spy: vi.spyOn(backend, name) }));
  return () =>
    spies
      .flatMap(({ name, spy }) => spy.mock.invocationCallOrder.map((order) => ({ name, order })))
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
}

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** Opens Musterhaus and returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Opens „Einstellungen › Arbeitsumgebung“ and returns the dialog. */
async function openWorkEnvironment(): Promise<HTMLElement> {
  fireEvent.click(topbar().getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  return screen.findByRole("dialog", { name: "Arbeitsumgebung" });
}

/** The snap markers among the preview of `plan`. */
function markers(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "snapMarker");
}

test("with the snap radius at 20 px in „Arbeitsumgebung“, the wall tool snaps onto a wall end from 15 px, with 10 px not", async () => {
  const plan = await openPlan(musterhausBackend());
  fireEvent.click(toolButton("Wand"));

  fireEvent.pointerMove(plan, { ...clientPoint(plan, BELOW_START_OF_WALL_001, PLAN_CENTRE), pointerId: 1 });
  expect(markers(plan)).toEqual([]);

  const dialog = await openWorkEnvironment();
  const radius = within(dialog).getByRole("textbox", { name: "Fangradius (px)" });
  expect(radius).toHaveValue("10");
  // Arithmetic in the field counts, like in every other field.
  fireEvent.change(radius, { target: { value: "2*10" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  expect(screen.queryByRole("dialog", { name: "Arbeitsumgebung" })).toBeNull();

  fireEvent.pointerMove(plan, { ...clientPoint(plan, BELOW_START_OF_WALL_001, PLAN_CENTRE), pointerId: 1 });
  expect(markers(plan)).toEqual([
    expect.objectContaining({ kind: "snapMarker", snap: "endpoint", point: { x: 0, y: 0 } }),
  ]);
});

test("a snap radius of „0“ or „abc“ marks the field and greys out OK; nothing is taken over", async () => {
  const plan = await openPlan(musterhausBackend());
  const dialog = await openWorkEnvironment();
  const radius = within(dialog).getByRole("textbox", { name: "Fangradius (px)" });
  const ok = within(dialog).getByRole("button", { name: "OK" });

  for (const text of ["0", "abc"]) {
    fireEvent.change(radius, { target: { value: text } });
    expect(radius).toHaveAttribute("aria-invalid", "true");
    expect(ok).toBeDisabled();
  }
  fireEvent.click(ok);
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  expect(screen.queryByRole("dialog", { name: "Arbeitsumgebung" })).toBeNull();

  // Still 10 px: from 15 px, the wall tool does not snap onto the wall end.
  fireEvent.click(toolButton("Wand"));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, BELOW_START_OF_WALL_001, PLAN_CENTRE), pointerId: 1 });
  expect(markers(plan)).toEqual([]);
  const reopened = await openWorkEnvironment();
  expect(within(reopened).getByRole("textbox", { name: "Fangradius (px)" })).toHaveValue("10");
});

test("the dialog shows the angle list from 0° in steps of 30° and 45° to 330°", async () => {
  await openPlan(musterhausBackend());
  const dialog = await openWorkEnvironment();

  const angles = within(dialog).getByRole("list", { name: "Winkel-Liste" });
  expect(within(angles).getAllByRole("listitem").map((item) => item.textContent)).toEqual([
    "0°",
    "30°",
    "45°",
    "60°",
    "90°",
    "120°",
    "135°",
    "150°",
    "180°",
    "210°",
    "225°",
    "240°",
    "270°",
    "300°",
    "315°",
    "330°",
  ]);
});

test("changing the working environment calls nothing at the backend", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const calls = watchBackend(backend);

  const dialog = await openWorkEnvironment();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Fangradius (px)" }), {
    target: { value: "20" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(screen.queryByRole("dialog", { name: "Arbeitsumgebung" })).toBeNull();
  expect(calls()).toEqual([]);
});
