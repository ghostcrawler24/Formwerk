import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

/*
 * Der Tracker (#119): das Eingabefeld am Zeiger mit Länge, Winkel, Δx, Δy, X und Y in drei
 * Gruppen (polar, relativ, absolut); X/Y zum Benutzerursprung. Getippte Felder halten ihren
 * Wert, nicht getippte kommen vom Zeiger; Tippen in einer Gruppe verwirft die anderen.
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

/** The mock with an empty Musterhaus. */
function emptyBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
}

/**
 * Opens the empty Musterhaus and switches the wall tool on; returns the plan of the
 * Erdgeschoss, which shows the point (x, y) at (400 + 50·x, 300 − 50·y) px.
 */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await within(screen.getByRole("banner")).findByRole("button", { name: "Wand" }));
  await waitFor(() => expect(screen.getByRole("contentinfo")).toHaveTextContent("Dicke"));
  return plan;
}

/** The pointer event at the point (x, y) of the empty plan. */
function at(x: number, y: number) {
  return { clientX: 400 + 50 * x, clientY: 300 - 50 * y, pointerId: 1 };
}

/** The field of the tracker named `name`, e.g. „Δx“. */
function field(name: string): HTMLInputElement {
  return screen.getByRole("textbox", { name });
}

/** Types `text` into the field `name`, as the user replaces what it holds. */
function type(name: string, text: string): void {
  fireEvent.change(field(name), { target: { value: text } });
}

test("Δx „3“, Δy „1,5“ and Enter create the wall from the first point to (1 + 3, 1 + 1.5)", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  fireEvent.click(plan, at(1, 1));
  fireEvent.pointerMove(plan, at(2, 3));

  fireEvent.keyDown(plan, { key: "3" });
  type("Δx", "3");
  type("Δy", "1,5");
  fireEvent.keyDown(field("Δy"), { key: "Enter" });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(expect.objectContaining({ start: [1, 1], end: [4, 2.5] }));
});

/** Sets the first point of a wall at (1, 1) and moves the pointer to (2, 3). */
function startAtOneOne(plan: HTMLElement): void {
  fireEvent.click(plan, at(1, 1));
  fireEvent.pointerMove(plan, at(2, 3));
}

test("only Δx „2“ typed: the end point takes x from the field and y from the pointer", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOneOne(plan);

  fireEvent.keyDown(plan, { key: "2" });
  type("Δx", "2");
  // Δy is not typed: it shows the value at the pointer, 3 − 1.
  expect(field("Δy")).toHaveValue("");
  expect(field("Δy")).toHaveAttribute("placeholder", "2.00");
  fireEvent.keyDown(field("Δx"), { key: "Enter" });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(expect.objectContaining({ start: [1, 1], end: [3, 3] }));
});

test("first the length, then Δx typed: the length is dropped and Δx counts", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOneOne(plan);

  fireEvent.keyDown(plan, { key: "5" });
  expect(field("Länge")).toHaveValue("5");
  type("Δx", "2");
  expect(field("Länge")).toHaveValue("");
  fireEvent.keyDown(field("Δx"), { key: "Enter" });

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(expect.objectContaining({ start: [1, 1], end: [3, 3] }));
});

test("X „2“ and Y „1“ set the first point of a wall from the user origin", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", { name: "Benutzerursprung setzen" }),
  );
  fireEvent.click(plan, at(1, 1));
  fireEvent.pointerMove(plan, at(1, 1));

  // Without a first point the tracker offers only X and Y, at the user origin both 0.
  fireEvent.keyDown(plan, { key: "2" });
  expect(screen.queryByRole("textbox", { name: "Länge" })).toBeNull();
  expect(field("X")).toHaveValue("2");
  expect(field("Y")).toHaveAttribute("placeholder", "0.00");
  type("Y", "1");
  fireEvent.keyDown(field("Y"), { key: "Enter" });
  expect(screen.queryByRole("textbox", { name: "X" })).toBeNull();

  fireEvent.click(plan, at(5, 2));
  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall).toHaveBeenCalledWith(expect.objectContaining({ start: [3, 2], end: [5, 2] }));
});

test("Tab and Shift+Tab go round all fields; without a first point only X and Y", async () => {
  const plan = await openWallTool(emptyBackend());
  fireEvent.pointerMove(plan, at(2, 3));

  fireEvent.keyDown(plan, { key: "1" });
  expect(field("X")).toHaveFocus();
  fireEvent.keyDown(field("X"), { key: "Tab" });
  expect(field("Y")).toHaveFocus();
  fireEvent.keyDown(field("Y"), { key: "Tab" });
  expect(field("X")).toHaveFocus();
  fireEvent.keyDown(field("X"), { key: "Tab", shiftKey: true });
  expect(field("Y")).toHaveFocus();
  fireEvent.keyDown(field("Y"), { key: "Escape" });

  startAtOneOne(plan);
  fireEvent.keyDown(plan, { key: "1" });
  const round = ["Länge", "Winkel", "Δx", "Δy", "X", "Y", "Länge"];
  for (let index = 1; index < round.length; index++) {
    fireEvent.keyDown(field(round[index - 1]), { key: "Tab" });
    expect(field(round[index])).toHaveFocus();
  }
  fireEvent.keyDown(field("Länge"), { key: "Tab", shiftKey: true });
  expect(field("Y")).toHaveFocus();
});

test("„3 / 0“ in Δx and Enter marks the field and creates no wall", async () => {
  const backend = emptyBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openWallTool(backend);
  startAtOneOne(plan);

  fireEvent.keyDown(plan, { key: "3" });
  type("Δx", "3 / 0");
  fireEvent.keyDown(field("Δx"), { key: "Enter" });

  expect(field("Δx")).toHaveAttribute("aria-invalid", "true");
  expect(field("Δy")).not.toHaveAttribute("aria-invalid", "true");
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(createWall).not.toHaveBeenCalled();
});
