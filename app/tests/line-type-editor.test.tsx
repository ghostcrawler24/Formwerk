import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0, 0.24 m thick, 4 m along x: at y ≈ 300 px in the plan. */
function musterhausBackend(): MockBackendClient {
  const project: ProjectState = mockProject(FOLDER, "Musterhaus");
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

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** Opens the editor „Linientypen“ of the menu „Attribute“, once its entries are listed. */
async function openLineTypes(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Linientypen" }));
  const dialog = await screen.findByRole("dialog", { name: "Linientypen" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Durchgezogen/,
  });
  return dialog;
}

/** The settings dialog of wall-001, opened with a double click, once its fields are there. */
async function wallSettings(plan: HTMLElement): Promise<HTMLElement> {
  const at = { clientX: 400, clientY: 300 };
  fireEvent.click(plan, at);
  fireEvent.click(plan, at);
  fireEvent.dblClick(plan, at);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Höhe (m)" });
  return dialog;
}

test("the editor Linientypen shows name, kind, dashes and scale, and a new dashed line type is one create", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  const dialog = await openLineTypes();
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  expect(within(entries).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Durchgezogen",
    "Gestrichelt",
    "Fein gestrichelt",
    "Strichpunkt",
  ]);
  expect(within(dialog).queryByRole("table", { name: "Striche" })).toBeNull();

  fireEvent.click(within(entries).getByRole("option", { name: "Gestrichelt" }));

  expect(within(dialog).getByRole("combobox", { name: "Art" })).toHaveValue("dashed");
  const dashes = within(dialog).getByRole("table", { name: "Striche" });
  expect(within(dashes).getByRole("textbox", { name: "Strich in Zeile 1" })).toHaveValue("3");
  expect(within(dashes).getByRole("textbox", { name: "Lücke in Zeile 1" })).toHaveValue("1.5");
  expect(within(dialog).getByRole("combobox", { name: "Gebunden an" })).toHaveValue("paper");

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Achse" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Art" }), {
    target: { value: "dashed" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Zeile hinzufügen" }));
  const added = within(dialog).getByRole("table", { name: "Striche" });
  fireEvent.change(within(added).getByRole("textbox", { name: "Strich in Zeile 1" }), {
    target: { value: "0.5" },
  });
  fireEvent.change(within(added).getByRole("textbox", { name: "Lücke in Zeile 1" }), {
    target: { value: "0.25" },
  });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Gebunden an" }), {
    target: { value: "model" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Linientypen" })).toBeNull());
  expect(change).toHaveBeenCalledWith([
    {
      action: "create",
      kind: "lineType",
      settings: [
        { key: "name", value: "Achse" },
        { key: "kind", value: "dashed" },
        {
          key: "dashes",
          value: [
            [
              { key: "dash", value: 0.5 },
              { key: "gap", value: 0.25 },
            ],
          ],
        },
        { key: "scale", value: "model" },
      ],
    },
  ]);
});

test("the wall sets pen and line type of its contour under Darstellung, and a line type in use cannot be deleted", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeObjectParameters");
  const plan = await openPlan(backend);
  const dialog = await wallSettings(plan);
  const display = within(dialog)
    .getAllByRole("group")
    .find((group) => group.querySelector("legend")?.textContent === "Darstellung")!;
  expect(within(display).getByRole("combobox", { name: "Konturstift" })).toHaveValue("1");
  const lineType = within(display).getByRole("combobox", { name: "Linientyp der Kontur" });
  expect(lineType).toHaveValue("");
  expect(within(lineType).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "–",
    "Durchgezogen",
    "Gestrichelt",
    "Fein gestrichelt",
    "Strichpunkt",
  ]);

  fireEvent.change(lineType, { target: { value: "line-type-002" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Einstellungen" })).toBeNull());
  expect(change).toHaveBeenCalledWith(
    ["wall-001"],
    [{ key: "cutContourLineTypeRef", value: "line-type-002" }],
  );
  // „Gestrichelt“: 3 mm dash and 1.5 mm gap on paper, at 1:100 0.3 m and 0.15 m.
  await waitFor(() =>
    expect(viewportContent(plan)?.plan?.lines.map((line) => line.dashes)).toEqual([
      [{ dash: 0.3, gap: 0.15 }],
    ]),
  );

  const editor = await openLineTypes();
  const entries = within(editor).getByRole("listbox", { name: "Einträge" });
  fireEvent.click(within(entries).getByRole("option", { name: /Gestrichelt/ }));
  expect(within(entries).getByRole("option", { name: /Gestrichelt/ })).toHaveTextContent(
    "Gestrichelt1",
  );
  expect(within(editor).getByRole("button", { name: "Löschen" })).toBeDisabled();
});
