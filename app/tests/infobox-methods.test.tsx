import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MOCK_EMPTY_PLAN, MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { useInfobox } from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Die Methoden der Infobox als Symbole (#273): Seam C über `<App backend>` mit dem Mock.

const FOLDER = "C:\\Projekte\\Musterhaus";

const METHODS = [
  "Einzeln",
  "Polywand",
  "Rechteck",
  "Gedrehtes Rechteck",
  "Bogen: Mitte und Radius",
  "Bogen: drei Punkte",
  "Bogen: tangential",
];

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes.push({
    storeyId: "storey-ground",
    parts: [],
    meshes: [],
    walls: [],
    surfaces: [],
    ...MOCK_EMPTY_PLAN,
  });
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus and its floor plan, with the wall tool on; gives the plan and the infobox. */
async function openWallTool(backend: MockBackendClient) {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  return { plan, infobox };
}

function userClick(plan: HTMLElement, x: number, y: number): void {
  const pointer = { ...clientPoint(plan, { x, y }), pointerId: 1, button: 0 };
  fireEvent.pointerMove(plan, pointer);
  fireEvent.pointerDown(plan, { ...pointer, buttons: 1 });
  fireEvent.pointerUp(plan, pointer);
  fireEvent.click(plan, pointer);
}

test("with the wall tool on, the field „Methode“ is a group of seven symbol buttons without text, the chosen one pressed", async () => {
  const { infobox } = await openWallTool(musterhausBackend());

  const group = await within(infobox).findByRole("group", { name: "Methode" });
  const buttons = within(group).getAllByRole("button");
  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual(METHODS);
  for (const button of buttons) {
    expect(button.textContent).toBe("");
    expect(button.querySelector("svg")).not.toBeNull();
    expect(button.getAttribute("title")).toBe(button.getAttribute("aria-label"));
    expect(button.hasAttribute("aria-keyshortcuts")).toBe(false);
  }
  expect(
    buttons
      .filter((button) => button.getAttribute("aria-pressed") === "true")
      .map((button) => button.getAttribute("aria-label")),
  ).toEqual(["Einzeln"]);
});

test("a click on „Rechteck“ chooses the method, and the next rectangle is made", async () => {
  const backend = musterhausBackend();
  const createWalls = vi.spyOn(backend, "createWalls");
  const { plan, infobox } = await openWallTool(backend);
  const group = await within(infobox).findByRole("group", { name: "Methode" });

  fireEvent.click(within(group).getByRole("button", { name: "Rechteck" }));
  await waitFor(() =>
    expect(within(group).getByRole("button", { name: "Rechteck" }).getAttribute("aria-pressed")).toBe(
      "true",
    ),
  );
  expect(within(group).getByRole("button", { name: "Einzeln" }).getAttribute("aria-pressed")).toBe(
    "false",
  );

  userClick(plan, 0, 0);
  userClick(plan, 5, 4);
  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
  expect(createWalls.mock.calls[0]?.[0]).toHaveLength(4);
});

test("every tool that draws a component has the field „Methode“ first in the infobox, as symbol buttons (#555)", async () => {
  const { infobox } = await openWallTool(musterhausBackend());

  for (const [tool, methods] of [
    ["Wand", METHODS],
    ["Decke", ["Polygon", "Rechteck", "Gedrehtes Rechteck", "Kreis", "Zauberstab"]],
    ["Fenster", ["Fenster", "Eckfenster"]],
    ["Tür", ["Tür"]],
    ["Treppe", ["Einzeln", "Rechteck"]],
  ] as const) {
    const button = await findToolButton(tool);
    if (button.getAttribute("aria-pressed") !== "true") {
      fireEvent.click(button);
    }
    await waitFor(() => {
      const [group] = within(infobox).getAllByRole("group");
      expect(group).toHaveAccessibleName("Methode");
      const buttons = within(group).getAllByRole("button");
      expect(buttons.map((method) => method.getAttribute("aria-label"))).toEqual(methods);
      expect(buttons.map((method) => method.getAttribute("aria-pressed"))).toEqual(
        methods.map((_, index) => String(index === 0)),
      );
      for (const method of buttons) {
        expect(method.querySelector("svg")).not.toBeNull();
      }
    });
  }
});

// Dass ein Auswahlfeld ohne Symbole (Layer) eine Liste bleibt, prüft active-layer.test.tsx
// (`combobox` „Layer“ neben der Gruppe „Methode“).

/** A component that offers one choice field with `options` to the infobox. */
function ChoiceProbe({ options }: { options: { value: string; label: string; icon?: "straight" }[] }) {
  useInfobox([{ kind: "choice", id: "probe", label: "Art", value: "a", options, onChoose: () => {} }]);
  return null;
}

test("a choice field of which only some options have a symbol stays a list with the names of all options", () => {
  const options = [
    { value: "a", label: "Mit Symbol", icon: "straight" as const },
    { value: "b", label: "Ohne Symbol" },
  ];
  render(
    <Shell registrations={[{ id: "probe", title: "Probe", place: "left", component: <ChoiceProbe options={options} /> }]} />,
  );

  const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
  expect(within(infobox).queryByRole("group", { name: "Art" })).not.toBeInTheDocument();
  const list = within(infobox).getByRole("combobox", { name: "Art" });
  expect(within(list).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Mit Symbol",
    "Ohne Symbol",
  ]);
});

test("a choice field of which every option has a symbol is a group of symbol buttons", () => {
  const options = [
    { value: "a", label: "Eins", icon: "straight" as const },
    { value: "b", label: "Zwei", icon: "straight" as const },
  ];
  render(
    <Shell registrations={[{ id: "probe", title: "Probe", place: "left", component: <ChoiceProbe options={options} /> }]} />,
  );

  const group = within(screen.getByRole("banner")).getByRole("group", { name: "Art" });
  expect(within(group).getByRole("button", { name: "Eins" })).toHaveAttribute("aria-pressed", "true");
  expect(within(group).getByRole("button", { name: "Zwei" })).toHaveAttribute("aria-pressed", "false");
});
