import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterSetting, ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockAttributeEntry,
} from "../src/backend/MockBackendClient";
import { showLeftPanels } from "./shellButtons";

/**
 * Layer-Kombinationen (#176) at Seam C: below the tree of the panel „Ebenen“ the Layer
 * Combinations of the project, with „Anwenden“ (the Layers it names get its values, the
 * others stay, as the Undo Step „Layer-Kombination anwenden“), „Als Kombination speichern…“
 * and „Aktualisieren“ (both „Layer-Kombination speichern“) and which one fits the Layers as
 * they are; and the editor „Layer-Kombinationen“ of the menu „Attribute“.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** „Wand“, „Möbel“ as wireframe in Verschneidungsgruppe 0, and the locked „Stützen“. */
const LAYERS: MockAttributeEntry[] = [
  { id: "layer-001", values: { name: "Wand", visible: true } },
  {
    id: "layer-002",
    values: { name: "Möbel", visible: true, wireframe: true, intersectionGroup: 0 },
  },
  { id: "layer-003", values: { name: "Stützen", visible: true, locked: true } },
];

/** A Layer of a combination: `layerRef`, `visible`, `locked`, `wireframe`, group. */
type Row = readonly [string, boolean, boolean, boolean, number];

function cells([layer, visible, locked, wireframe, group]: Row): ParameterSetting[] {
  return [
    { key: "layerRef", value: layer },
    { key: "visible", value: visible },
    { key: "locked", value: locked },
    { key: "wireframe", value: wireframe },
    { key: "intersectionGroup", value: group },
  ];
}

function combination(id: string, name: string, rows: readonly Row[]): MockAttributeEntry {
  return { id, values: { name, layers: rows.map(cells) } };
}

/**
 * „Baueingabe“ hides „Wand“, opens „Stützen“ and names the deleted layer-009; „Ist-Stand“
 * fits the Layers as they are.
 */
const COMBINATIONS: MockAttributeEntry[] = [
  combination("layer-combination-001", "Baueingabe", [
    ["layer-001", false, false, false, 1],
    ["layer-003", true, false, false, 2],
    ["layer-009", false, false, false, 1],
  ]),
  combination("layer-combination-002", "Ist-Stand", [
    ["layer-001", true, false, false, 1],
    ["layer-002", true, false, true, 0],
  ]),
];

function musterhausBackend(combinations: MockAttributeEntry[] = COMBINATIONS): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    attributes: { layer: LAYERS, layerCombination: combinations },
  });
}

/** Opens Musterhaus; the part „Layer-Kombinationen“ of the panel once it lists its first. */
async function openCombinations(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  // The Ebenen stand in the tab „Panels“ of the left side, behind „Git“ (#357).
  await showLeftPanels();
  const left = await screen.findByRole("complementary", { name: "Linkes Panel" });
  const part = await within(left).findByRole("region", { name: "Layer-Kombinationen" });
  await within(part).findByRole("option", { name: "Baueingabe" });
  return part;
}

function fitting(part: HTMLElement): HTMLElement {
  return within(part).getByRole("status", { name: "Passende Layer-Kombination" });
}

function tree(): HTMLElement {
  return within(screen.getByRole("complementary", { name: "Linkes Panel" })).getByRole("tree", {
    name: "Layer",
  });
}

function undoTitle(): string | null {
  return within(screen.getByRole("banner"))
    .getByRole("button", { name: "Rückgängig" })
    .getAttribute("title");
}

test("the panel lists the combinations and shows the one that fits the layers as they are, else „keine“", async () => {
  const part = await openCombinations(musterhausBackend());

  const names = within(part)
    .getAllByRole("option")
    .map((option) => option.textContent);
  expect(names).toEqual(["Baueingabe", "Ist-Stand"]);
  // The layer it does not name, „Stützen“, does not count.
  expect(fitting(part)).toHaveTextContent("Ist-Stand");

  fireEvent.click(within(tree()).getByRole("button", { name: "Sichtbar: Wand" }));

  await waitFor(() => expect(fitting(part)).toHaveTextContent("keine"));
});

test("„Anwenden“ gives exactly the layers that differ their values as „Layer-Kombination anwenden“ and leaves the others", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const part = await openCombinations(backend);
  const apply = within(part).getByRole("button", { name: "Anwenden" });
  expect(apply).toBeDisabled();

  fireEvent.click(within(part).getByRole("option", { name: "Baueingabe" }));
  expect(within(part).getByRole("option", { name: "Baueingabe" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  fireEvent.click(apply);

  await waitFor(() => expect(fitting(part)).toHaveTextContent("Baueingabe"));
  // The deleted layer-009 is passed over, „Möbel“ is not named.
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      { action: "change", id: "layer-001", settings: [{ key: "visible", value: false }] },
      {
        action: "change",
        id: "layer-003",
        settings: [
          { key: "locked", value: false },
          { key: "intersectionGroup", value: 2 },
        ],
      },
    ],
    "Layer-Kombination anwenden",
  );
  expect(within(tree()).getByRole("button", { name: "Sichtbar: Wand" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  expect(within(tree()).getByRole("button", { name: "Gesperrt: Stützen" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  expect(within(tree()).getByRole("button", { name: "Drahtmodell: Möbel" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Layer-Kombination anwenden (Strg+Z)"));

  // Applied again, nothing differs: nothing is sent.
  fireEvent.click(apply);
  expect(change).toHaveBeenCalledTimes(1);
});

test("„Als Kombination speichern…“ asks for the name and saves the state of every layer as „Layer-Kombination speichern“", async () => {
  const backend = musterhausBackend([]);
  const change = vi.spyOn(backend, "changeCadAttributes");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  // The Ebenen stand in the tab „Panels“ of the left side, behind „Git“ (#357).
  await showLeftPanels();
  const left = await screen.findByRole("complementary", { name: "Linkes Panel" });
  const part = await within(left).findByRole("region", { name: "Layer-Kombinationen" });
  await within(tree()).findByRole("treeitem", { name: "Wand" });
  expect(within(part).queryAllByRole("option")).toEqual([]);
  expect(fitting(part)).toHaveTextContent("keine");

  fireEvent.click(within(part).getByRole("button", { name: "Als Kombination speichern…" }));
  const name = within(part).getByRole("textbox", { name: "Name der Layer-Kombination" });
  expect(name).toHaveFocus();
  const save = within(part).getByRole("button", { name: "Speichern" });
  expect(save).toBeDisabled();
  // Escape asks no more and sends nothing.
  fireEvent.keyDown(name, { key: "Escape" });
  expect(within(part).queryByRole("textbox", { name: "Name der Layer-Kombination" })).toBeNull();

  fireEvent.click(within(part).getByRole("button", { name: "Als Kombination speichern…" }));
  fireEvent.change(within(part).getByRole("textbox", { name: "Name der Layer-Kombination" }), {
    target: { value: " Möblierung " },
  });
  fireEvent.click(within(part).getByRole("button", { name: "Speichern" }));

  await within(part).findByRole("option", { name: "Möblierung" });
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      {
        action: "create",
        kind: "layerCombination",
        settings: [
          { key: "name", value: "Möblierung" },
          {
            key: "layers",
            value: [
              cells(["layer-001", true, false, false, 1]),
              cells(["layer-002", true, false, true, 0]),
              cells(["layer-003", true, true, false, 1]),
            ],
          },
        ],
      },
    ],
    "Layer-Kombination speichern",
  );
  expect(fitting(part)).toHaveTextContent("Möblierung");
  expect(within(part).queryByRole("textbox", { name: "Name der Layer-Kombination" })).toBeNull();
  await waitFor(() => expect(undoTitle()).toBe("Rückgängig: Layer-Kombination speichern (Strg+Z)"));
});

test("„Aktualisieren“ overwrites the chosen combination with the layers as they are", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const part = await openCombinations(backend);
  const update = within(part).getByRole("button", { name: "Aktualisieren" });
  expect(update).toBeDisabled();

  fireEvent.click(within(part).getByRole("option", { name: "Baueingabe" }));
  fireEvent.click(update);

  await waitFor(() => expect(fitting(part)).toHaveTextContent("Baueingabe"));
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      {
        action: "change",
        id: "layer-combination-001",
        settings: [
          {
            key: "layers",
            value: [
              cells(["layer-001", true, false, false, 1]),
              cells(["layer-002", true, false, true, 0]),
              cells(["layer-003", true, true, false, 1]),
            ],
          },
        ],
      },
    ],
    "Layer-Kombination speichern",
  );
  // The layers stay as they are.
  expect(within(tree()).getByRole("button", { name: "Sichtbar: Wand" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the editor „Layer-Kombinationen“ of the menu Attribute has a table of the layers with their values", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(
    await within(screen.getByRole("banner")).findByRole("button", { name: "Attribute" }),
  );
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer-Kombinationen" }));
  const dialog = await screen.findByRole("dialog", { name: "Layer-Kombinationen" });
  const entries = within(dialog).getByRole("listbox", { name: "Einträge" });
  await within(entries).findByRole("option", { name: /Baueingabe/ });

  const table = within(dialog).getByRole("table", { name: "Layer" });
  expect(within(table).getAllByRole("columnheader").map((header) => header.textContent)).toEqual([
    "Layer",
    "Sichtbar",
    "Gesperrt",
    "Drahtmodell",
    "Verschneidungsgruppe",
    "",
  ]);
  expect(within(table).getByRole("combobox", { name: "Layer in Zeile 2" })).toHaveValue(
    "layer-003",
  );
  expect(within(table).getByRole("checkbox", { name: "Sichtbar in Zeile 1" })).not.toBeChecked();
  expect(
    within(table).getByRole("textbox", { name: "Verschneidungsgruppe in Zeile 2" }),
  ).toHaveValue("2");

  // A new one starts with the state of every layer.
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  const fresh = within(dialog).getByRole("table", { name: "Layer" });
  expect(within(fresh).getAllByRole("row")).toHaveLength(4);
  expect(within(fresh).getByRole("checkbox", { name: "Gesperrt in Zeile 3" })).toBeChecked();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Layer-Kombinationen" })).toBeNull(),
  );
  expect(change).toHaveBeenCalledExactlyOnceWith([
    {
      action: "create",
      kind: "layerCombination",
      settings: [
        { key: "name", value: "Neue Layer-Kombination" },
        {
          key: "layers",
          value: [
            cells(["layer-001", true, false, false, 1]),
            cells(["layer-002", true, false, true, 0]),
            cells(["layer-003", true, true, false, 1]),
          ],
        },
      ],
    },
  ]);
});
