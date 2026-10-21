import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";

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
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x and 0.24 m thick, the axis in the middle. The plan of the Erdgeschoss shows
 * wall-001 at y ≈ 522 px, wall-002 at y ≈ 78 px.
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

const ON_WALL_001 = { clientX: 400, clientY: 522 };
const ON_WALL_002 = { clientX: 400, clientY: 78 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(screen.getByRole("main")).findByRole("button", { name: "Wand" });
  return plan;
}

/** The infobox in the topbar. */
function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

/** The field „Dicke“ of the infobox, once it is there. */
async function thicknessField(): Promise<HTMLInputElement> {
  return (await within(infobox()).findByRole("textbox", { name: "Dicke" })) as HTMLInputElement;
}

test("with exactly one selected wall the infobox shows its thickness and Reference Side, otherwise nothing", async () => {
  const plan = await openPlan(musterhausBackend());
  expect(within(infobox()).queryByRole("textbox")).toBeNull();

  fireEvent.click(plan, ON_WALL_001);

  expect(await thicknessField()).toHaveValue("0.240");
  expect(within(infobox()).getByText("Mitte")).toBeInTheDocument();
  expect(
    within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }),
  ).toBeInTheDocument();

  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  await waitFor(() => expect(within(infobox()).queryByRole("textbox")).toBeNull());
  expect(within(infobox()).queryByRole("button")).toBeNull();

  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.click(plan, ON_WALL_002);
  expect(await thicknessField()).toHaveValue("0.240");
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(within(infobox()).queryByRole("textbox")).toBeNull());
});

/** The action `label` in the topbar. */
function action(label: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: label });
}

test("a thickness typed with a comma goes to the core on Enter, rounded to millimetres, once, as „Dicke ändern“, and Rückgängig shows the old one", async () => {
  const backend = musterhausBackend();
  const changeThickness = vi.spyOn(backend, "changeThickness");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_001);
  const field = await thicknessField();

  fireEvent.change(field, { target: { value: "0,3004" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);

  await waitFor(() => expect(field).toHaveValue("0.300"));
  expect(changeThickness).toHaveBeenCalledOnce();
  expect(changeThickness).toHaveBeenCalledWith("wall-001", 0.3);
  await waitFor(() =>
    expect(action("Rückgängig")).toHaveAttribute("title", "Rückgängig: Dicke ändern (Strg+Z)"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("0.240"));

  fireEvent.change(field, { target: { value: "0.2456" } });
  fireEvent.blur(field);
  await waitFor(() => expect(changeThickness).toHaveBeenLastCalledWith("wall-001", 0.246));
  await waitFor(() => expect(field).toHaveValue("0.246"));
});

test("no number or no number greater than 0 marks the field and goes nowhere; Escape shows the value of the project", async () => {
  const backend = musterhausBackend();
  const changeThickness = vi.spyOn(backend, "changeThickness");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_001);
  const field = await thicknessField();
  expect(field).toHaveAttribute("aria-invalid", "false");

  for (const text of ["abc", "0", "-0.2", ""]) {
    fireEvent.change(field, { target: { value: text } });
    expect(field).toHaveAttribute("aria-invalid", "true");
    fireEvent.keyDown(field, { key: "Enter" });
    fireEvent.blur(field);
  }
  expect(changeThickness).not.toHaveBeenCalled();
  expect(field).toHaveValue("");

  fireEvent.keyDown(field, { key: "Escape" });
  expect(field).toHaveValue("0.240");
  expect(field).toHaveAttribute("aria-invalid", "false");
  // Escape in the field leaves the selection alone.
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);
});

test("Entf and Strg+Z in the field are the field's, not the floor plan's", async () => {
  const backend = musterhausBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  const undo = vi.spyOn(backend, "undo");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_001);
  const field = await thicknessField();

  fireEvent.keyDown(field, { key: "Delete" });
  fireEvent.keyDown(field, { key: "Backspace" });
  fireEvent.keyDown(field, { key: "z", ctrlKey: true });

  expect(deleteObjects).not.toHaveBeenCalled();
  expect(undo).not.toHaveBeenCalled();
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("a blocked thickness and an error of the backend show their message as a toast, and the field the value of the project", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "Die Dicke wurde nicht geändert: wall wall-001 parameters.thickness is too large";
  vi.spyOn(backend, "changeThickness")
    .mockResolvedValueOnce({
      status: "ok",
      data: { status: "blocked", report: [], message, state: before.data },
    })
    .mockResolvedValueOnce({ status: "error", error: { message: "no project is open" } });
  fireEvent.click(plan, ON_WALL_001);
  const field = await thicknessField();

  fireEvent.change(field, { target: { value: "9" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await waitFor(() => expect(field).toHaveValue("0.240"));

  fireEvent.change(field, { target: { value: "8" } });
  fireEvent.blur(field);
  await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("no project is open"));
  await waitFor(() => expect(field).toHaveValue("0.240"));
});

test("the button of „Bezugsseite“ switches the selected wall in one change and shows the new side", async () => {
  const backend = musterhausBackend();
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_002);
  await thicknessField();

  fireEvent.click(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }));

  expect(switchReferenceSides).toHaveBeenCalledOnce();
  expect(switchReferenceSides).toHaveBeenCalledWith(["wall-002"]);
  expect(await within(infobox()).findByText("rechts")).toBeInTheDocument();

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  expect(await within(infobox()).findByText("Mitte")).toBeInTheDocument();
});

/** The field „Höhe“ of the infobox, once it is there. */
async function heightField(): Promise<HTMLInputElement> {
  return (await within(infobox()).findByRole("textbox", { name: "Höhe" })) as HTMLInputElement;
}

test("the infobox shows the height of the one selected wall; a new one goes to the core rounded, as „Höhe ändern“, and Rückgängig shows the old one", async () => {
  const backend = musterhausBackend();
  const changeHeight = vi.spyOn(backend, "changeHeight");
  const plan = await openPlan(backend);
  fireEvent.click(plan, ON_WALL_001);
  const field = await heightField();
  expect(field).toHaveValue("2.800");

  fireEvent.change(field, { target: { value: "2,5004" } });
  fireEvent.keyDown(field, { key: "Enter" });
  fireEvent.blur(field);

  await waitFor(() => expect(field).toHaveValue("2.500"));
  expect(changeHeight).toHaveBeenCalledOnce();
  expect(changeHeight).toHaveBeenCalledWith("wall-001", 2.5);
  await waitFor(() =>
    expect(action("Rückgängig")).toHaveAttribute("title", "Rückgängig: Höhe ändern (Strg+Z)"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(field).toHaveValue("2.800"));

  fireEvent.click(plan, { ...ON_WALL_002, shiftKey: true });
  await waitFor(() => expect(within(infobox()).queryByRole("textbox", { name: "Höhe" })).toBeNull());
});

test("the height field marks no number, takes Escape back and shows a blocked height as a toast", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "Die Höhe wurde nicht geändert: wall wall-001 parameters.height is too large";
  const changeHeight = vi.spyOn(backend, "changeHeight").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data },
  });
  fireEvent.click(plan, ON_WALL_001);
  const field = await heightField();

  fireEvent.change(field, { target: { value: "0" } });
  expect(field).toHaveAttribute("aria-invalid", "true");
  fireEvent.keyDown(field, { key: "Enter" });
  expect(changeHeight).not.toHaveBeenCalled();
  fireEvent.keyDown(field, { key: "Escape" });
  expect(field).toHaveValue("2.800");
  expect(field).toHaveAttribute("aria-invalid", "false");

  fireEvent.change(field, { target: { value: "99" } });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  await waitFor(() => expect(field).toHaveValue("2.800"));
});

test("with „Wand“ on the infobox shows the values of the next wall without a selection; changed ones go with the next wall to the core, changing alone does not", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const changeThickness = vi.spyOn(backend, "changeThickness");
  const changeHeight = vi.spyOn(backend, "changeHeight");
  const switchReferenceSides = vi.spyOn(backend, "switchReferenceSides");
  const plan = await openPlan(backend);
  fireEvent.click(within(screen.getByRole("main")).getByRole("button", { name: "Wand" }));

  const thickness = await thicknessField();
  const height = await heightField();
  expect(thickness).toHaveValue("0.240");
  expect(height).toHaveValue("2.800");
  expect(within(infobox()).getByText("Mitte")).toBeInTheDocument();

  fireEvent.change(thickness, { target: { value: "0" } });
  expect(thickness).toHaveAttribute("aria-invalid", "true");
  fireEvent.keyDown(thickness, { key: "Escape" });
  expect(thickness).toHaveValue("0.240");

  fireEvent.change(thickness, { target: { value: "0,3004" } });
  fireEvent.keyDown(thickness, { key: "Enter" });
  fireEvent.change(height, { target: { value: "3" } });
  fireEvent.blur(height);
  fireEvent.click(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" }));

  await waitFor(() => expect(thickness).toHaveValue("0.300"));
  await waitFor(() => expect(height).toHaveValue("3.000"));
  expect(within(infobox()).getByText("rechts")).toBeInTheDocument();
  expect(changeThickness).not.toHaveBeenCalled();
  expect(changeHeight).not.toHaveBeenCalled();
  expect(switchReferenceSides).not.toHaveBeenCalled();
  expect(action("Rückgängig")).toBeDisabled();

  // From (0, 1.5) to (4, 1.5), between the two walls.
  fireEvent.click(plan, { clientX: 104, clientY: 300 });
  fireEvent.click(plan, { clientX: 696, clientY: 300 });

  expect(createWall).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ thickness: 0.3, height: 3, referenceSide: "right" }),
  );
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  // The values stay for the wall after.
  expect(thickness).toHaveValue("0.300");
});