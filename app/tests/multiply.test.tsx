import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. The plan shows them at 160 px per metre:
 * the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px.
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

/** On the body of wall-002, 5 px beside its reference line. */
const ON_WALL_002 = { x: 3, y: -0.03125 };
/** (4, 0), the end of wall-002. */
const END_OF_WALL_002 = { x: 4, y: 0 };
/** (4, 1), away from every wall: straight above the end of wall-002. */
const ABOVE_END = { x: 4, y: 1 };

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Strg+U, which opens the dialog „Multiplizieren“ for the selection. */
async function pressCtrlU(): Promise<HTMLElement> {
  fireEvent.keyDown(document.body, { key: "u", ctrlKey: true });
  fireEvent.keyUp(document.body, { key: "Control" });
  return screen.findByRole("dialog", { name: "Multiplizieren" });
}

/** The title of „Rückgängig“ in the topbar. */
function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

/** The walls of the Erdgeschoss in the mock now, by ID with their axes. */
async function wallsOf(backend: MockBackendClient): Promise<Record<string, number[][]>> {
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error("no open project");
  }
  return Object.fromEntries(
    state.data.scenes[0].walls.map((wall) => [wall.entityId, wall.axis.map((point) => [...point])]),
  );
}

test("Strg+U opens „Multiplizieren“; three copies at a spacing of the vector clicked, every copy in the preview, lie once, twice and three times the vector away, the one Undo Step „Multiplizieren“, the copies selected", async () => {
  const backend = musterhausBackend();
  const multiplyObjects = vi.spyOn(backend, "multiplyObjects");
  const transformObjects = vi.spyOn(backend, "transformObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));

  const dialog = await pressCtrlU();
  expect(within(dialog).getByRole("radio", { name: "Verschieben" })).toBeChecked();
  expect(within(dialog).getByRole("radio", { name: "Abstand" })).toBeChecked();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl" }), {
    target: { value: "3" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Multiplizieren" })).toBeNull());

  expect(statusbar).toHaveTextContent("Bezugspunkt klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ABOVE_END, PLAN_CENTRE), pointerId: 1 });
  const outlines = (viewportContent(plan)?.preview ?? []).filter(
    (shape) => shape.kind === "outlines",
  );
  expect(outlines).toEqual([
    { kind: "outlines", entityIds: ["wall-002"], offset: { x: 0, y: 1 } },
    { kind: "outlines", entityIds: ["wall-002"], offset: { x: 0, y: 2 } },
    { kind: "outlines", entityIds: ["wall-002"], offset: { x: 0, y: 3 } },
  ]);
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));

  expect(transformObjects).not.toHaveBeenCalled();
  expect(multiplyObjects).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["wall-002"],
    transformation: { kind: "move", offset: [0, 1] },
    copies: 3,
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Multiplizieren (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003", "wall-004", "wall-005"]);
  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(await wallsOf(backend)).toEqual({
    "wall-001": [
      [0, 0],
      [2, 0],
    ],
    "wall-002": [
      [2, 0],
      [4, 0],
    ],
    "wall-003": [
      [2, 1],
      [4, 1],
    ],
    "wall-004": [
      [2, 2],
      [4, 2],
    ],
    "wall-005": [
      [2, 3],
      [4, 3],
    ],
  });
});

test("„dreimal im Abstand 3 m“: Strg+U, Anzahl 3, OK, the reference point, then 3 typed in the field „Länge“ and Enter lay three copies at 3, 6 and 9 m", async () => {
  const backend = musterhausBackend();
  const multiplyObjects = vi.spyOn(backend, "multiplyObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  await multiplyWall002(plan, { count: "3" });
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ABOVE_END, PLAN_CENTRE), pointerId: 1 });
  fireEvent.keyDown(plan, { key: "3" });
  const length = screen.getByRole("textbox", { name: "Länge" });
  expect(length).toHaveValue("3");
  expect(statusbar).toHaveTextContent(
    "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld.",
  );
  expect(previewOffsets(plan)).toEqual([
    { x: 0, y: 3 },
    { x: 0, y: 6 },
    { x: 0, y: 9 },
  ]);
  fireEvent.keyDown(length, { key: "Enter" });

  expect(multiplyObjects).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["wall-002"],
    transformation: { kind: "move", offset: [0, 3] },
    copies: 3,
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Multiplizieren (Strg+Z)"));
  const walls = await wallsOf(backend);
  expect([walls["wall-003"], walls["wall-004"], walls["wall-005"]]).toEqual([
    [
      [2, 3],
      [4, 3],
    ],
    [
      [2, 6],
      [4, 6],
    ],
    [
      [2, 9],
      [4, 9],
    ],
  ]);
});

test("the Pet Palette on the body offers „Multiplizieren“ with Strg+U; with „Drehen“ the click on the body is the centre, and the copies turn by once, twice and three times the angle", async () => {
  const backend = musterhausBackend();
  const multiplyObjects = vi.spyOn(backend, "multiplyObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  // The click on the body snaps to the middle of wall-002, (3, 0).
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  const palette = screen.getByRole("toolbar", { name: "Pet Palette" });
  const entry = within(palette).getByRole("button", { name: "Multiplizieren" });
  expect(entry).toHaveAttribute("title", "Multiplizieren (Strg+U)");

  fireEvent.click(entry);
  const dialog = await screen.findByRole("dialog", { name: "Multiplizieren" });
  fireEvent.click(within(dialog).getByRole("radio", { name: "Drehen" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl" }), {
    target: { value: "3" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Multiplizieren" })).toBeNull());

  expect(statusbar).toHaveTextContent("Startrichtung klicken, Escape bricht ab.");
  // Start towards (3, 1), target towards (2, 0), the start of wall-002: a quarter turn.
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 1 }, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 0 }, PLAN_CENTRE), pointerId: 1 });
  expect(
    (viewportContent(plan)?.preview ?? []).flatMap((shape) =>
      shape.kind === "outlines" ? [shape.rotation] : [],
    ),
  ).toEqual([
    { centre: { x: 3, y: 0 }, angle: 90 },
    { centre: { x: 3, y: 0 }, angle: 180 },
    { centre: { x: 3, y: 0 }, angle: 270 },
  ]);
  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0 }, PLAN_CENTRE));

  expect(multiplyObjects).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["wall-002"],
    transformation: { kind: "rotate", centre: [3, 0], angle: 90 },
    copies: 3,
  });
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Multiplizieren (Strg+Z)"));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003", "wall-004", "wall-005"]);
});

test("with „Spiegeln“ the two clicks of the axis make one mirrored copy; with „Erhöhen“ the height difference typed in the tracker is the way of the row", async () => {
  const backend = musterhausBackend();
  const multiplyObjects = vi.spyOn(backend, "multiplyObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");

  await multiplyWall002(plan, { action: "Spiegeln" });
  expect(statusbar).toHaveTextContent("Ersten Punkt der Spiegelachse klicken, Escape bricht ab.");
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ABOVE_END, PLAN_CENTRE), pointerId: 1 });
  expect(
    (viewportContent(plan)?.preview ?? []).flatMap((shape) =>
      shape.kind === "outlines" ? [shape.mirror] : [],
    ),
  ).toEqual([{ start: { x: 4, y: 0 }, end: { x: 4, y: 1 } }]);
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Multiplizieren (Strg+Z)"));

  // Two copies distributed up to 3 m higher: at 1.5 m and 3 m.
  await multiplyWall002(plan, { action: "Erhöhen", method: "Verteilen", count: "2" });
  expect(statusbar).toHaveTextContent("Höhenunterschied tippen, Enter erhöht, Escape bricht ab.");
  const field = screen.getByRole("textbox", { name: "Höhenunterschied" });
  fireEvent.change(field, { target: { value: "3" } });
  fireEvent.keyDown(field, { key: "Enter" });

  expect(multiplyObjects.mock.calls).toEqual([
    [
      {
        entityIds: ["wall-002"],
        transformation: {
          kind: "mirror",
          axis: [
            [4, 0],
            [4, 1],
          ],
        },
        copies: 1,
      },
    ],
    [{ entityIds: ["wall-002"], transformation: { kind: "raise", difference: 1.5 }, copies: 2 }],
  ]);
  await waitFor(async () => expect(Object.keys(await wallsOf(backend))).toHaveLength(5));
});

/** Opens the dialog for wall-002, sets `values` and confirms; the clicks go on in the plan. */
async function multiplyWall002(
  plan: HTMLElement,
  values: { action?: string; method?: string; count?: string; spacing?: [string, string] },
): Promise<void> {
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  const dialog = await pressCtrlU();
  if (values.action !== undefined) {
    fireEvent.click(within(dialog).getByRole("radio", { name: values.action }));
  }
  if (values.method !== undefined) {
    fireEvent.click(within(dialog).getByRole("radio", { name: values.method }));
  }
  if (values.count !== undefined) {
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Anzahl" }), {
      target: { value: values.count },
    });
  }
  if (values.spacing !== undefined) {
    const [label, value] = values.spacing;
    fireEvent.change(within(dialog).getByRole("textbox", { name: label }), {
      target: { value },
    });
  }
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Multiplizieren" })).toBeNull());
}

/** The offsets of the outlines in the preview, the copies of a row. */
function previewOffsets(plan: HTMLElement): unknown[] {
  return (viewportContent(plan)?.preview ?? []).flatMap((shape) =>
    shape.kind === "outlines" ? [shape.offset] : [],
  );
}

test("„Verteilen“ lays the copies evenly up to the target, the last on it; „Füllen“ takes as many at the spacing typed as fit up to the target", async () => {
  const backend = musterhausBackend();
  const multiplyObjects = vi.spyOn(backend, "multiplyObjects");
  const plan = await openPlan(backend);

  await multiplyWall002(plan, { method: "Verteilen", count: "4" });
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ABOVE_END, PLAN_CENTRE), pointerId: 1 });
  expect(previewOffsets(plan)).toEqual([
    { x: 0, y: 0.25 },
    { x: 0, y: 0.5 },
    { x: 0, y: 0.75 },
    { x: 0, y: 1 },
  ]);
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Multiplizieren (Strg+Z)"));

  // 1 m up to the target at 0.3 m each: three copies, the last at 0.9 m.
  await multiplyWall002(plan, { method: "Füllen", spacing: ["Abstand je Kopie", "0,3"] });
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));

  expect(multiplyObjects.mock.calls).toEqual([
    [{ entityIds: ["wall-002"], transformation: { kind: "move", offset: [0, 0.25] }, copies: 4 }],
    [{ entityIds: ["wall-002"], transformation: { kind: "move", offset: [0, 0.3] }, copies: 3 }],
  ]);
  await waitFor(async () => expect(Object.keys(await wallsOf(backend))).toHaveLength(9));
});

test("values that are not valid are marked with their reason and grey out OK; „Spiegeln“ takes neither method nor number; the dialog keeps its values for the session", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  let dialog = await pressCtrlU();
  const count = within(dialog).getByRole("textbox", { name: "Anzahl" });
  const ok = within(dialog).getByRole("button", { name: "OK" });

  for (const value of ["0", "2,5", "drei", ""]) {
    fireEvent.change(count, { target: { value } });
    expect(count).toHaveAttribute("aria-invalid", "true");
    expect(dialog).toHaveTextContent("Die Anzahl muss eine ganze Zahl ab 1 sein.");
    expect(ok).toBeDisabled();
  }
  fireEvent.change(count, { target: { value: "2 + 3" } });
  expect(count).toHaveAttribute("aria-invalid", "false");
  expect(ok).toBeEnabled();

  // Füllen takes the spacing instead of the number, greater than 0.
  fireEvent.click(within(dialog).getByRole("radio", { name: "Füllen" }));
  const spacing = within(dialog).getByRole("textbox", { name: "Abstand je Kopie" });
  expect(count).toBeDisabled();
  expect(spacing).toBeEnabled();
  expect(spacing).toHaveAttribute("aria-invalid", "true");
  expect(ok).toBeDisabled();
  fireEvent.change(spacing, { target: { value: "0" } });
  expect(dialog).toHaveTextContent("Der Abstand muss größer als 0 sein.");
  expect(ok).toBeDisabled();
  fireEvent.change(spacing, { target: { value: "1,5" } });
  expect(ok).toBeEnabled();
  // With Drehen it is an angle.
  fireEvent.click(within(dialog).getByRole("radio", { name: "Drehen" }));
  expect(within(dialog).getByRole("textbox", { name: "Winkel je Kopie" })).toHaveValue("1,5");

  // Spiegeln makes one copy: no method, no number, nothing to mark.
  fireEvent.click(within(dialog).getByRole("radio", { name: "Spiegeln" }));
  expect(within(dialog).getByRole("radio", { name: "Abstand" })).toBeDisabled();
  expect(count).toBeDisabled();
  expect(dialog).toHaveTextContent("Spiegeln macht genau eine Kopie.");
  expect(ok).toBeEnabled();

  // OK keeps the values for the session; the next Strg+U shows them again.
  fireEvent.click(within(dialog).getByRole("radio", { name: "Verschieben" }));
  fireEvent.click(within(dialog).getByRole("radio", { name: "Abstand" }));
  fireEvent.click(ok);
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Multiplizieren" })).toBeNull());
  fireEvent.keyDown(document.body, { key: "Escape" });
  dialog = await pressCtrlU();
  expect(within(dialog).getByRole("radio", { name: "Verschieben" })).toBeChecked();
  expect(within(dialog).getByRole("radio", { name: "Abstand" })).toBeChecked();
  expect(within(dialog).getByRole("textbox", { name: "Anzahl" })).toHaveValue("2 + 3");
  expect(within(dialog).getByRole("textbox", { name: "Abstand je Kopie" })).toHaveValue("1,5");
});
