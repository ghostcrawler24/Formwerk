import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type ViewportGridLine } from "../src/viewport";

/*
 * Das Konstruktionsraster (#124): der Grundriss zeigt es unter allem anderen, der Dialog
 * „Arbeitsumgebung“ stellt Abstände und Drehung ein, der Schalter „Raster“ blendet es aus.
 * Nichts davon geht ans Backend.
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

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (4, 0).
 * When the plan opens, it shows it in its middle at 160 px per metre.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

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
  await topbar().findByRole("button", { name: "Wand" });
  return plan;
}

/** Opens „Einstellungen › Arbeitsumgebung“ and returns the dialog. */
async function openWorkEnvironment(): Promise<HTMLElement> {
  fireEvent.click(topbar().getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Arbeitsumgebung" }));
  return screen.findByRole("dialog", { name: "Arbeitsumgebung" });
}

/** The direction of `line` in degrees from 0 up to 180, to the tenth. */
function directionOf([start, end]: ViewportGridLine): number {
  const degrees = (Math.atan2(end.y - start.y, end.x - start.x) * 180) / Math.PI;
  return Math.round(((degrees + 360) % 180) * 10) / 10;
}

/** The distances between neighbouring lines of `lines` in the direction `degrees`, in m. */
function spacingsOf(lines: readonly ViewportGridLine[], degrees: number): number[] {
  const radians = (degrees * Math.PI) / 180;
  const offsets = lines
    .filter((line) => directionOf(line) === degrees)
    .map(([start]) => -start.x * Math.sin(radians) + start.y * Math.cos(radians))
    .sort((a, b) => a - b);
  return offsets.slice(1).map((offset, index) => Math.round((offset - offsets[index]) * 1e6) / 1e6);
}

test("the plan shows the grid of 1 m with minor lines every 0.1 m when it opens", async () => {
  const plan = await openPlan(musterhausBackend());

  const grid = viewportContent(plan)?.grid;
  expect(new Set(grid?.major.map(directionOf))).toEqual(new Set([0, 90]));
  expect(new Set(spacingsOf(grid?.major ?? [], 0))).toEqual(new Set([1]));
  expect(new Set(spacingsOf(grid?.major ?? [], 90))).toEqual(new Set([1]));
  // 0.1 m apart, except across a major line, where none is.
  expect(new Set(spacingsOf(grid?.minor ?? [], 90))).toEqual(new Set([0.1, 0.2]));
  expect(topbar().getByRole("button", { name: "Raster" })).toHaveAttribute("aria-pressed", "true");
});

test("major spacing 2 m and 30° in „Arbeitsumgebung“ draw the lines 2 m apart, turned", async () => {
  const plan = await openPlan(musterhausBackend());
  const dialog = await openWorkEnvironment();
  const major = within(dialog).getByRole("textbox", { name: "Hauptabstand (m)" });
  const minor = within(dialog).getByRole("textbox", { name: "Nebenabstand (m)" });
  const angle = within(dialog).getByRole("textbox", { name: "Drehwinkel (°)" });
  expect(major).toHaveValue("1.00");
  expect(minor).toHaveValue("0.10");
  expect(angle).toHaveValue("0");

  fireEvent.change(major, { target: { value: "2" } });
  fireEvent.change(angle, { target: { value: "15 * 2" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  expect(screen.queryByRole("dialog", { name: "Arbeitsumgebung" })).toBeNull();

  const grid = viewportContent(plan)?.grid;
  expect(new Set(grid?.major.map(directionOf))).toEqual(new Set([30, 120]));
  expect(new Set(spacingsOf(grid?.major ?? [], 30))).toEqual(new Set([2]));
  expect(new Set(spacingsOf(grid?.major ?? [], 120))).toEqual(new Set([2]));
  expect(new Set(grid?.minor.map(directionOf))).toEqual(new Set([30, 120]));
});

test("the switch „Raster“ hides the grid and shows it again", async () => {
  const plan = await openPlan(musterhausBackend());
  const toggle = topbar().getByRole("button", { name: "Raster" });

  fireEvent.click(toggle);
  expect(toggle).toHaveAttribute("aria-pressed", "false");
  expect(viewportContent(plan)?.grid).toBeNull();

  fireEvent.click(toggle);
  expect(viewportContent(plan)?.grid?.major.length).toBeGreaterThan(0);
});

test("a spacing of „0“ marks the field and greys out OK; nothing is taken over and nothing goes to the backend", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const calls = watchBackend(backend);
  const dialog = await openWorkEnvironment();
  const ok = within(dialog).getByRole("button", { name: "OK" });

  for (const name of ["Hauptabstand (m)", "Nebenabstand (m)"]) {
    const field = within(dialog).getByRole("textbox", { name });
    const before = (field as HTMLInputElement).value;
    fireEvent.change(field, { target: { value: "0" } });
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(ok).toBeDisabled();
    fireEvent.change(field, { target: { value: before } });
    expect(field).toHaveAttribute("aria-invalid", "false");
  }
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Hauptabstand (m)" }), {
    target: { value: "0" },
  });
  fireEvent.click(ok);
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  expect(new Set(spacingsOf(viewportContent(plan)?.grid?.major ?? [], 0))).toEqual(new Set([1]));
  const reopened = await openWorkEnvironment();
  expect(within(reopened).getByRole("textbox", { name: "Hauptabstand (m)" })).toHaveValue("1.00");
  expect(calls()).toEqual([]);
});
