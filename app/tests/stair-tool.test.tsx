import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { stairOfRectangle } from "../src/workspace/StairTool";
import { selectInPanel } from "./branchSupport";
import { expectAskedAgain, expectNoOldValue } from "./lateValues";
import { clientPoint } from "./planSupport";
import { chooseMethod, findMethodGroup, findToolButton } from "./shellButtons";

// Das Werkzeug *Treppe* (#609): „Einzeln“ zeichnet die Lauflinie Punkt für Punkt, jeder Knick
// ergibt ein Podest; „Rechteck“ macht aus zwei Ecken eine gerade Treppe. Die Vorschau zeigt Läufe,
// Stufen und Podeste, der Hinweis die Steigungen oder warum dort keine Treppe möglich ist. Infobox
// und Einstellungsdialog zeigen die Voreinstellung und die Werte einer gewählten Treppe.

const FOLDER = "C:\\Projekte\\Musterhaus";

// The plan shows the project origin in its middle at 50 px per metre.

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with the Erdgeschoss, 3 m high, and the Storeys of `above`. */
function stairBackend(above: readonly string[] = ["Obergeschoss"]): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  above.forEach((name, index) => {
    const id = `storey-00${index + 1}`;
    project.storeys.push({ id, name, elevation: 3 * (index + 1), height: 3 });
    project.scenes.push(mockStoreyScene(id));
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-29T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus and its floor plan of the Erdgeschoss, with the tool *Treppe* on. */
async function openStairTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Treppe"));
  await within(infobox()).findByRole("textbox", { name: /Laufbreite/ });
  return plan;
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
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

/** The value of `key` of the component `id`. */
async function valueOf(backend: MockBackendClient, id: string, key: string): Promise<unknown> {
  const values = await backend.objectParameters([id]);
  return values.status === "ok" ? values.data.find((value) => value.key === key)?.value : values;
}

test("the tool „Treppe“ is a symbol in the toolbar with the key T and the methods „Einzeln“ and „Rechteck“", async () => {
  await openStairTool(stairBackend());

  const tool = await findToolButton("Treppe");
  expect(tool).toHaveTextContent("");
  expect(tool.querySelector("svg")).not.toBeNull();
  expect(tool).toHaveAttribute("title", "Treppe (T)");
  const methods = within(await findMethodGroup()).getAllByRole("button");
  expect(methods.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Einzeln",
    "Rechteck",
  ]);

  press("Escape");
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "false"));
  press("t");
  await waitFor(() => expect(tool).toHaveAttribute("aria-pressed", "true"));
});

test("„Einzeln“ draws the Walking Line; a turn makes a landing, and Enter creates the stair to the next Storey", async () => {
  const backend = stairBackend(["Obergeschoss", "Dachgeschoss"]);
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);
  expect(screen.getByText(/Treppe bis Obergeschoss: Laufbreite 1.00 m. Antritt klicken/)).toBeVisible();

  click(plan, -3, 0);
  move(plan, 1, 0);
  // One run, straight, with the 17 treads of 18 risers.
  expect(preview(plan, "polygon")).toEqual([
    {
      kind: "polygon",
      points: [
        { x: -3, y: -0.5 },
        { x: 1, y: -0.5 },
        { x: 1, y: 0.5 },
        { x: -3, y: 0.5 },
      ],
    },
  ]);
  expect(screen.getByText(/18 × 0.167 m, Auftritt 0.235 m/)).toBeVisible();

  click(plan, 1, 0);
  click(plan, 1, 3);
  // Two runs and the landing between them.
  expect(preview(plan, "polygon")).toHaveLength(3);
  expect(createStair).not.toHaveBeenCalled();
  press("Enter");

  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
  expect(createStair.mock.calls[0][0]).toMatchObject({
    baseStorey: "storey-ground",
    topStorey: "storey-001",
    walkingLine: [
      [-3, 0],
      [1, 0],
      [1, 3],
    ],
  });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  expect(preview(plan, "polygon")).toEqual([]);
  expect(
    within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
  ).toHaveAttribute("title", "Rückgängig: Treppe anlegen (Strg+Z)");
});

test("a double click ends the line at its last point; Backspace takes back a point and Escape the whole line", async () => {
  const backend = stairBackend();
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);

  click(plan, -3, 0);
  click(plan, 3, 3);
  press("Backspace");
  click(plan, 1, 0);
  click(plan, 1, 0);
  fireEvent.dblClick(plan, clientPoint(plan, { x: 1, y: 0 }));
  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
  expect(createStair.mock.calls[0][0].walkingLine).toEqual([
    [-3, 0],
    [1, 0],
  ]);

  click(plan, -3, 3);
  click(plan, 1, 3);
  press("Escape");
  press("Enter");
  expect(preview(plan, "line")).toEqual([]);
  expect(createStair).toHaveBeenCalledOnce();
});

test("where no stair is possible the hint says why, nothing is created and the line stays", async () => {
  const backend = stairBackend();
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);

  click(plan, -3, 0);
  click(plan, 1, 0);
  // The landing of 1.00 m does not fit into 0.40 m.
  click(plan, 1, 0.4);
  press("Enter");

  expect(screen.getByText(/Hier ist keine Treppe möglich: .*zu kurz für das Podest/)).toBeVisible();
  expect(createStair).not.toHaveBeenCalled();
  expect(preview(plan, "polygon")).toEqual([]);
  expect(preview(plan, "line")).toHaveLength(2);

  press("Backspace");
  click(plan, 1, 3);
  press("Enter");
  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
});

test("„Rechteck“ makes a straight stair along its longer side, as wide as the shorter one", async () => {
  const backend = stairBackend();
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);
  await chooseMethod("Rechteck");

  click(plan, 3, 1);
  move(plan, -1, 2.2);
  expect(preview(plan, "polygon")).toHaveLength(1);
  click(plan, -1, 2.2);

  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
  const [{ walkingLine, parameters }] = createStair.mock.calls[0];
  expect(walkingLine).toEqual([
    [3, 1.6],
    [-1, 1.6],
  ]);
  expect(parameters.filter(({ key }) => key === "width")).toEqual([{ key: "width", value: 1.2 }]);
});

test("the Walking Line of a rectangle lies on the edge the side names, seen upwards", () => {
  const lineOf = (to: { x: number; y: number }, side: string) =>
    stairOfRectangle({ x: 0, y: 0 }, to, side)?.walkingLine;

  // To the right: left is above.
  expect(lineOf({ x: 4, y: 1 }, "left")).toEqual([[0, 1], [4, 1]]);
  expect(lineOf({ x: 4, y: 1 }, "right")).toEqual([[0, 0], [4, 0]]);
  // To the left: left is below.
  expect(lineOf({ x: -4, y: 1 }, "left")).toEqual([[0, 0], [-4, 0]]);
  // Upwards: left is on the left; downwards on the right.
  expect(lineOf({ x: 1, y: 4 }, "left")).toEqual([[0, 0], [0, 4]]);
  expect(lineOf({ x: 1, y: -4 }, "left")).toEqual([[1, 0], [1, -4]]);
  expect(lineOf({ x: 1, y: -4 }, "right")).toEqual([[0, 0], [0, -4]]);
  expect(lineOf({ x: 4, y: 0 }, "center")).toBeUndefined();
});

test("without a Storey above the tool says so and takes no click", async () => {
  const backend = stairBackend([]);
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);

  expect(screen.getByText(/Über „Erdgeschoss“ gibt es kein Geschoss/)).toBeVisible();
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");

  expect(viewportContent(plan)?.preview).toEqual([]);
  expect(createStair).not.toHaveBeenCalled();
});

test("the infobox of the tool sets the presets and the Top Storey of the next stair", async () => {
  const backend = stairBackend(["Obergeschoss", "Dachgeschoss"]);
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);
  const fields = within(infobox());

  fireEvent.change(fields.getByRole("combobox", { name: "Lage der Lauflinie" }), {
    target: { value: "left" },
  });
  await waitFor(async () =>
    expect(await backend.toolPresets("stair")).toMatchObject({
      data: expect.arrayContaining([{ key: "walkingLineSide", value: "left" }]),
    }),
  );
  const top = fields.getByRole("combobox", { name: "Oberes Geschoss" });
  expect(within(top).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Obergeschoss",
    "Dachgeschoss",
  ]);
  fireEvent.change(top, { target: { value: "storey-002" } });
  await screen.findByText(/Treppe bis Dachgeschoss/);

  click(plan, -4, 0);
  move(plan, 3, 0);
  // Left of the line, seen upwards, there is nothing of the stair.
  await waitFor(() =>
    expect(preview(plan, "polygon")).toEqual([
      {
        kind: "polygon",
        points: [
          { x: -4, y: -1 },
          { x: 3, y: -1 },
          { x: 3, y: 0 },
          { x: -4, y: 0 },
        ],
      },
    ]),
  );
  click(plan, 3, 0);
  press("Enter");

  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
  expect(createStair.mock.calls[0][0]).toMatchObject({
    topStorey: "storey-002",
    parameters: expect.arrayContaining([{ key: "walkingLineSide", value: "left" }]),
  });
});

test("the dialog of the presets saves without a Storey, and the next stair starts with its values", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);

  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = within(await screen.findByRole("dialog", { name: "Werkzeug-Voreinstellungen" }));
  fireEvent.change(await dialog.findByRole("textbox", { name: /^Laufbreite/ }), {
    target: { value: "1.20" },
  });
  expect(dialog.queryByRole("combobox", { name: "Oberes Geschoss" })).toBeNull();
  fireEvent.click(dialog.getByRole("button", { name: "OK" }));
  await screen.findByText(/Laufbreite 1.20 m/);

  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(async () => expect(await valueOf(backend, "stair-001", "width")).toBe(1.2));
});

test("the infobox of a selected stair shows and changes its values, computed ones only to read", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  await selectInPanel("Treppe");

  const fields = within(infobox());
  const side = await fields.findByRole("combobox", { name: "Lage der Lauflinie" });
  expect(infobox()).toHaveTextContent(/Steigungen\s*18 × 0.167 m/);
  expect(infobox()).toHaveTextContent(/Auftritt\s*0.235 m/);
  expect(infobox()).toHaveTextContent(/Gesamthöhe\s*3.000 m/);
  expect(infobox()).toHaveTextContent(/Lauflänge\s*4.000 m/);

  fireEvent.change(side, { target: { value: "right" } });
  await waitFor(async () =>
    expect(await valueOf(backend, "stair-001", "walkingLineSide")).toBe("right"),
  );
});

test("the infobox of a stair also follows a value its scene does not have (#627)", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  click(plan, -1.1, 0.3);
  const construction = () =>
    within(infobox()).findByRole("combobox", { name: "Konstruktionsart" });
  await waitFor(async () => expect(await construction()).toHaveValue("solid"));

  fireEvent.change(await construction(), { target: { value: "stringer" } });
  await waitFor(async () => expect(await construction()).toHaveValue("stringer"));

  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }));
  await waitFor(async () => expect(await construction()).toHaveValue("solid"));
});

test("the infobox turns the landing of a stair into winders, marked as experimental (#611)", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  const form = within(infobox()).getByRole("combobox", { name: "Form" });
  expect(within(form).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Mit Podest",
    "Gewendelt (experimentell)",
    "Spindel (experimentell)",
  ]);
  click(plan, -4, -2);
  click(plan, 0, -2);
  click(plan, 0, 2);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  await selectInPanel("Treppe");
  await waitFor(() => expect(infobox()).toHaveTextContent(/Lauflänge\s*7.000 m/));

  fireEvent.change(await within(infobox()).findByRole("combobox", { name: "Form" }), {
    target: { value: "winder" },
  });

  await waitFor(() => expect(infobox()).toHaveTextContent(/Lauflänge\s*8.000 m/));
  expect(infobox()).toHaveTextContent(/Auftritt\s*0.471 m/);
});

test("the tool draws winders with their steps in the preview, and says so in the hint (#611)", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  fireEvent.change(within(infobox()).getByRole("combobox", { name: "Form" }), {
    target: { value: "winder" },
  });
  click(plan, -4, -2);
  move(plan, 0, -2);
  await screen.findByText(/an einem Knick liegen gewendelte Stufen \(experimentell\)/);
  click(plan, 0, -2);
  move(plan, 0, 2);
  // 3 m in 18 risers: 17 steps.
  await waitFor(() => expect(preview(plan, "polygon")).toHaveLength(17));
  move(plan, 0, -1.6);
  await screen.findByText(/Für die gewendelten Stufen muss das Stück der Lauflinie mindestens/);
});

test("the settings dialog overrides number and going of the risers, and an empty field takes it back", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  await selectInPanel("Treppe");

  const override = async (value: string) => {
    fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
    const dialog = within(await screen.findByRole("dialog", { name: "Einstellungen" }));
    fireEvent.change(await dialog.findByRole("textbox", { name: "Steigungen überschreiben" }), {
      target: { value },
    });
    fireEvent.click(dialog.getByRole("button", { name: "OK" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  };
  await override("20");
  await waitFor(() =>
    expect(infobox()).toHaveTextContent(/Steigungen\s*20 × 0.150 m \(überschrieben\)/),
  );
  await override("");
  await waitFor(() => expect(infobox()).toHaveTextContent(/Steigungen\s*18 × 0.167 m/));
  expect(infobox()).not.toHaveTextContent("überschrieben");
});

test("a click on a selected stair offers what the core can do with stairs, and nothing of walls and slabs", async () => {
  const backend = stairBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");

  click(plan, -1.1, 0.3);
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["stair-001"]));
  click(plan, -1.1, 0.3);
  const palette = within(await screen.findByRole("toolbar", { name: "Pet Palette" }));
  expect(
    palette.getAllByRole("button").map((entry) => [
      entry.getAttribute("aria-label"),
      entry.getAttribute("aria-disabled") === "true",
    ]),
  ).toEqual([
    ["Verschieben", false],
    ["Drehen", false],
    ["Spiegeln", false],
    ["Erhöhen", false],
    ["Multiplizieren", false],
  ]);
  // „Verschieben“ is on already: the next click is where the point goes.
  click(plan, -1.1, 1.3);
  await waitFor(() => expect(moveObjects).toHaveBeenCalledWith(["stair-001"], [0, 1]));
});

test("Alt+click on a stair takes its values into the presets and turns the tool on", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  await backend.changeObjectParameters(["stair-001"], [{ key: "width", value: 1.4 }]);

  fireEvent.click(plan, { ...clientPoint(plan, { x: -1.1, y: 0.3 }), altKey: true });

  await waitFor(async () =>
    expect(await findToolButton("Treppe")).toHaveAttribute("aria-pressed", "true"),
  );
  await screen.findByText(/Laufbreite 1.40 m/);
});

test("a spiral stair takes two clicks, the Antritt and the centre, with its own fields (#611)", async () => {
  const backend = stairBackend();
  const createStair = vi.spyOn(backend, "createStair");
  const plan = await openStairTool(backend);
  const fields = within(infobox());
  expect(fields.queryByRole("textbox", { name: /Drehwinkel/ })).toBeNull();
  fireEvent.change(fields.getByRole("combobox", { name: "Form" }), { target: { value: "spiral" } });

  const angle = await fields.findByRole("textbox", { name: /Drehwinkel/ });
  fireEvent.change(angle, { target: { value: "270" } });
  fireEvent.keyDown(angle, { key: "Enter" });
  await waitFor(async () =>
    expect(await backend.toolPresets("stair")).toMatchObject({
      data: expect.arrayContaining([{ key: "spiral.angle", value: 270 }]),
    }),
  );
  await screen.findByText(/Antritt klicken\./);

  click(plan, 0, -1);
  move(plan, 0, -0.6);
  await screen.findByText(/für Laufbreite und Säule mindestens 0.550 m sein/);
  await screen.findByText(/Mitte der Spindeltreppe \(experimentell\) klicken/);
  move(plan, 0, 0);
  // 17 steps and the column.
  await waitFor(() => expect(preview(plan, "polygon")).toHaveLength(18));
  click(plan, 0, 0);

  await waitFor(() => expect(createStair).toHaveBeenCalledOnce());
  expect(createStair.mock.calls[0][0]).toMatchObject({
    walkingLine: [
      [0, -1],
      [0, 0],
    ],
    parameters: expect.arrayContaining([
      { key: "form", value: "spiral" },
      { key: "spiral.angle", value: 270 },
    ]),
  });
});

test("after Enter the field of a stair keeps what was typed until the new values are there, without the old one in between (#652)", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  await selectInPanel("Treppe");
  // Only the selected stair has computed values, the tool shows the next one without.
  await waitFor(() => expect(infobox()).toHaveTextContent(/Steigungen/));
  const width = within(infobox()).getByRole("textbox", { name: /Laufbreite/ });

  await expectNoOldValue(backend, width, "1.20", () => {
    fireEvent.change(width, { target: { value: "1.20" } });
    fireEvent.keyDown(width, { key: "Enter" });
  });
});

test("the infobox of a stair, whose values the core could not give, shows them after the next state", async () => {
  const backend = stairBackend();
  const plan = await openStairTool(backend);
  click(plan, -3, 0);
  click(plan, 1, 0);
  press("Enter");
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["stair-001"]));
  press("Escape");
  fireEvent.click(await findToolButton("Auswahl"));

  await expectAskedAgain(backend, "stair-001", () => selectInPanel("Treppe"), infobox, "Laufbreite");
});
