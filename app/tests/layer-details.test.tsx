import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ParameterDefinition, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { MOCK_ATTRIBUTE_KINDS, mockAttributeParameters } from "../src/backend/mock/Attributes";

// The detail columns of the layers (#275): the Aufbau-Editor shows in each row only Baustoff,
// Dicke and Schichtart; the lines and the hatch of the chosen layer stand below the table.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The five columns of the layers that stand below the table, in their order. */
const DETAIL = [
  "boundaryPen",
  "boundaryLineTypeRef",
  "endPen",
  "endLineTypeRef",
  "hatchOrientation",
];

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with one wall and „Außenwand verputzt“ of four layers, 15, 300, 50 and 20 mm. */
function musterhausBackend(): MockBackendClient {
  const project: ProjectState = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const layer = (thickness: number, kind: string) => [
    { key: "materialRef", value: "material-001" },
    { key: "thickness", value: thickness },
    { key: "kind", value: kind },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    attributes: {
      assembly: [
        {
          id: "assembly-001",
          values: {
            name: "Außenwand verputzt",
            layers: [
              layer(0.015, "finish"),
              layer(0.3, "core"),
              layer(0.05, "other"),
              layer(0.02, "finish"),
            ],
          },
        },
      ],
    },
  });
}

/** Opens Musterhaus and *Attribute › Aufbauten*, once its entries are listed. */
async function openAssemblies(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Attribute" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Aufbauten" }));
  const dialog = await screen.findByRole("dialog", { name: "Aufbauten" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Außenwand verputzt/,
  });
  return dialog;
}

/** The names of the fields of `element`: lists to choose from and text fields. */
function fieldNames(element: HTMLElement): string[] {
  return [
    ...within(element).queryAllByRole("combobox"),
    ...within(element).queryAllByRole("textbox"),
  ].map((field) => field.getAttribute("aria-label") ?? "");
}

/** Which button „Schicht n wählen“ of `dialog` is pressed, by its n. */
function chosen(dialog: HTMLElement): number[] {
  return within(dialog)
    .getAllByRole("button", { name: /^Schicht \d+ wählen$/ })
    .filter((button) => button.getAttribute("aria-pressed") === "true")
    .map((button) => Number(/\d+/.exec(button.getAttribute("aria-label") ?? "")?.[0]));
}

test("the mock marks the five line and hatch columns of the layers as detail of a row called Schicht", () => {
  const layers = mockAttributeParameters("assembly").find(({ key }) => key === "layers")!;

  expect(layers.columns.filter((column) => column.detail === true).map(({ key }) => key)).toEqual(
    DETAIL,
  );
  expect(layers.rowLabel).toBe("Schicht");
  // No other parameter or column is detail, and no other table names its rows.
  const detail = (parameter: ParameterDefinition) => parameter.detail === true;
  for (const { kind } of MOCK_ATTRIBUTE_KINDS) {
    for (const parameter of mockAttributeParameters(kind)) {
      expect(detail(parameter), `${kind} ${parameter.key}`).toBe(false);
      if (kind !== "assembly" || parameter.key !== "layers") {
        expect(parameter.rowLabel ?? null, `${kind} ${parameter.key}`).toBeNull();
        expect(parameter.columns.some(detail), `${kind} ${parameter.key}`).toBe(false);
      }
    }
  }
});

test("each row of the layers shows Baustoff, Dicke and Schichtart; the lines of the chosen layer stand below and change only it", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openAssemblies(backend);
  const layers = within(dialog).getByRole("table", { name: "Schichten" });

  const [, ...rows] = within(layers).getAllByRole("row");
  expect(rows.map(fieldNames)).toEqual(
    [1, 2, 3, 4].map((row) => [
      `Baustoff in Zeile ${row}`,
      `Schichtart in Zeile ${row}`,
      `Dicke (m) in Zeile ${row}`,
    ]),
  );
  // At the start the first layer is chosen.
  expect(chosen(dialog)).toEqual([1]);
  expect(within(dialog).getByRole("group", { name: "Schicht 1" })).toBeInTheDocument();

  fireEvent.click(within(layers).getByRole("button", { name: "Schicht 3 wählen" }));
  expect(chosen(dialog)).toEqual([3]);
  expect(within(dialog).queryByRole("group", { name: "Schicht 1" })).toBeNull();
  const third = within(dialog).getByRole("group", { name: "Schicht 3" });
  expect(fieldNames(third)).toEqual([
    "Stift der Schichtlinie",
    "Linientyp der Schichtlinie",
    "Stift der Endlinie",
    "Linientyp der Endlinie",
    "Ausrichtung der Schnittschraffur",
  ]);
  fireEvent.change(within(third).getByRole("combobox", { name: "Linientyp der Endlinie" }), {
    target: { value: "line-type-002" },
  });
  fireEvent.change(within(third).getByRole("combobox", { name: "Stift der Schichtlinie" }), {
    target: { value: "3" },
  });
  // The focus in a field of a row chooses it, too.
  fireEvent.focusIn(within(layers).getByRole("textbox", { name: "Dicke (m) in Zeile 2" }));
  expect(chosen(dialog)).toEqual([2]);
  expect(
    within(within(dialog).getByRole("group", { name: "Schicht 2" })).getByRole("combobox", {
      name: "Linientyp der Endlinie",
    }),
  ).toHaveValue("");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Aufbauten" })).toBeNull());
  const [[edits]] = change.mock.calls as unknown as [[{ settings: { value: unknown }[] }[]]];
  const sent = edits[0]!.settings[0]!.value as { key: string; value: unknown }[][];
  const cells = (key: string) => sent.map((row) => row.find((cell) => cell.key === key)?.value);
  expect(cells("endLineTypeRef")).toEqual([null, null, "line-type-002", null]);
  expect(cells("boundaryPen")).toEqual([null, null, 3, null]);
  expect(cells("thickness")).toEqual([0.015, 0.3, 0.05, 0.02]);
});

test("a new layer is chosen, a moved one stays chosen, and after removing the chosen one its neighbour is", async () => {
  const dialog = await openAssemblies(musterhausBackend());
  const layers = within(dialog).getByRole("table", { name: "Schichten" });
  const thickness = (row: number) =>
    within(layers).getByRole("textbox", { name: `Dicke (m) in Zeile ${row}` });
  const group = () => within(dialog).queryAllByRole("group", { name: /^Schicht \d+$/ });

  fireEvent.click(within(dialog).getByRole("button", { name: "Zeile hinzufügen" }));
  expect(chosen(dialog)).toEqual([5]);
  expect(group().map((element) => element.getAttribute("aria-label"))).toEqual(["Schicht 5"]);

  // Moved down and up, the layer of 300 mm stays chosen.
  fireEvent.click(within(layers).getByRole("button", { name: "Schicht 2 wählen" }));
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 2 nach unten" }));
  expect(thickness(3)).toHaveValue("0.30");
  expect(chosen(dialog)).toEqual([3]);
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 3 nach oben" }));
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 2 nach oben" }));
  expect(thickness(1)).toHaveValue("0.30");
  expect(chosen(dialog)).toEqual([1]);
  // Moving another layer past it keeps it chosen, too.
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 2 nach oben" }));
  expect(thickness(2)).toHaveValue("0.30");
  expect(chosen(dialog)).toEqual([2]);

  // Removing the chosen layer chooses the one after it, the last one the one before it.
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 2 entfernen" }));
  expect(chosen(dialog)).toEqual([2]);
  expect(thickness(2)).toHaveValue("0.05");
  fireEvent.click(within(layers).getByRole("button", { name: "Schicht 4 wählen" }));
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 4 entfernen" }));
  expect(chosen(dialog)).toEqual([3]);
  // Removing a layer before the chosen one keeps that chosen.
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 1 entfernen" }));
  expect(chosen(dialog)).toEqual([2]);
  expect(thickness(2)).toHaveValue("0.02");

  // Without layers there is no group.
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 2 entfernen" }));
  fireEvent.click(within(layers).getByRole("button", { name: "Zeile 1 entfernen" }));
  expect(within(layers).queryAllByRole("button", { name: /wählen$/ })).toEqual([]);
  expect(group()).toEqual([]);
});
