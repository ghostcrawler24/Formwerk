import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

// The editor „Baustoffe“ (#183): the view by priority, in which dragging a Building Material
// gives it a new priority, and the fields of the environmental values.

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/**
 * Opens Musterhaus, adds `materials` (name and priority) after its Beton (900) and Mauerwerk
 * (800), as material-003 and on, and opens the editor „Baustoffe“; the editor once it lists
 * Beton.
 */
async function openMaterials(
  backend: MockBackendClient,
  materials: readonly (readonly [string, number])[] = [],
): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  if (materials.length > 0) {
    const created = await backend.changeCadAttributes(
      materials.map(([name, priority]) => ({
        action: "create",
        kind: "buildingMaterial",
        settings: [
          { key: "name", value: name },
          { key: "cutHatchRef", value: "hatch-002" },
          { key: "cutForegroundPen", value: 1 },
          { key: "cutBackgroundPen", value: 9 },
          { key: "surfaceRef", value: "surface-001" },
          { key: "priority", value: priority },
        ],
      })),
    );
    expect(created.status === "ok" && created.data.status).toBe("accepted");
  }
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Baustoffe" }));
  const dialog = await screen.findByRole("dialog", { name: "Baustoffe" });
  await within(within(dialog).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: /Beton/,
  });
  return dialog;
}

/** The levels of the view „Nach Priorität“ of `dialog`, from the top, as their text. */
function levels(dialog: HTMLElement): string[] {
  const view = within(dialog).getByRole("list", { name: "Nach Priorität" });
  return within(view)
    .getAllByRole("listitem")
    .map((level) => level.textContent ?? "");
}

test("the materials show by priority, equal priorities on one level, and back as list", async () => {
  const dialog = await openMaterials(musterhausBackend(), [
    ["Putz", 200],
    ["Holz", 600],
    ["Gips", 200],
  ]);
  expect(within(dialog).getByRole("radio", { name: "Liste" })).toBeChecked();

  fireEvent.click(within(dialog).getByRole("radio", { name: "Nach Priorität" }));

  expect(within(dialog).getByRole("radio", { name: "Nach Priorität" })).toBeChecked();
  expect(within(dialog).queryByRole("textbox", { name: "Verschneidungspriorität" })).toBeNull();
  expect(levels(dialog)).toEqual(["900Beton", "800Mauerwerk", "600Holz", "200PutzGips"]);
  expect(
    within(within(dialog).getByRole("listitem", { name: "Priorität 200" })).getAllByRole("button"),
  ).toHaveLength(2);

  fireEvent.click(within(dialog).getByRole("button", { name: "Holz" }));
  fireEvent.click(within(dialog).getByRole("radio", { name: "Liste" }));

  expect(
    within(within(dialog).getByRole("listbox", { name: "Einträge" })).getByRole("option", {
      name: /Holz/,
    }),
  ).toHaveAttribute("aria-selected", "true");
  expect(within(dialog).getByRole("textbox", { name: "Verschneidungspriorität" })).toHaveValue(
    "600",
  );
});

// Beside Beton (900, material-001) and Mauerwerk (800, material-002) of the mock.
const MATERIALS = [
  ["Kalk", 601], // material-003
  ["Holz", 600], // material-004
  ["Lehm", 599], // material-005
  ["Dämmung", 400], // material-006
  ["Putz", 200], // material-007
  ["Gips", 200], // material-008
] as const;

test.each<{
  name: string;
  material: string;
  target: ["separator" | "listitem", string];
  priorities: [string, number][];
}>([
  {
    name: "into a gap with a free number, it gets the middle between its new neighbours",
    material: "Putz",
    target: ["separator", "Zwischen 800 und 601"],
    priorities: [["material-007", 700]],
  },
  {
    name: "up into a gap without a free number, the neighbours above make room",
    material: "Dämmung",
    target: ["separator", "Zwischen 600 und 599"],
    priorities: [
      ["material-003", 602],
      ["material-004", 601],
      ["material-006", 600],
    ],
  },
  {
    name: "down into a gap without a free number, the neighbours below make room",
    material: "Beton",
    target: ["separator", "Zwischen 601 und 600"],
    priorities: [
      ["material-001", 600],
      ["material-004", 599],
      ["material-005", 598],
    ],
  },
  {
    name: "to the start, it gets the middle between the highest and 1000",
    material: "Putz",
    target: ["separator", "Ganz oben"],
    priorities: [["material-007", 950]],
  },
  {
    name: "to the end, it gets the middle between -1 and the lowest, rounded down",
    material: "Beton",
    target: ["separator", "Ganz unten"],
    priorities: [["material-001", 99]],
  },
  {
    name: "onto a level, it gets the same priority",
    material: "Holz",
    target: ["listitem", "Priorität 800"],
    priorities: [["material-004", 800]],
  },
  {
    name: "out of a tie, it leaves the others of its level as they are",
    material: "Gips",
    target: ["separator", "Zwischen 400 und 200"],
    priorities: [["material-008", 300]],
  },
  {
    name: "next to its own level, nothing changes",
    material: "Dämmung",
    target: ["separator", "Zwischen 599 und 400"],
    priorities: [],
  },
])("dragging a building material $name", async ({ material, target, priorities }) => {
  const backend = musterhausBackend();
  const dialog = await openMaterials(backend, MATERIALS);
  const change = vi.spyOn(backend, "changeCadAttributes");
  fireEvent.click(within(dialog).getByRole("radio", { name: "Nach Priorität" }));

  fireEvent.pointerDown(within(dialog).getByRole("button", { name: material }));
  fireEvent.pointerUp(within(dialog).getByRole(target[0], { name: target[1] }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Baustoffe" })).toBeNull());
  if (priorities.length === 0) {
    expect(change).not.toHaveBeenCalled();
  } else {
    expect(change).toHaveBeenCalledWith(
      priorities.map(([id, priority]) => ({
        action: "change",
        id,
        settings: [{ key: "priority", value: priority }],
      })),
    );
  }
});

test("a building material gets environmental values, and an empty field sends none", async () => {
  const backend = musterhausBackend();
  const dialog = await openMaterials(backend);
  const change = vi.spyOn(backend, "changeCadAttributes");
  const energy = within(dialog).getByRole("textbox", { name: "Graue Energie (MJ/kg)" });
  const carbon = within(dialog).getByRole("textbox", {
    name: "CO₂-Äquivalent (kg CO₂-eq/kg)",
  });
  expect(energy).toHaveValue("");
  expect(carbon).toHaveValue("");

  fireEvent.change(carbon, { target: { value: "-0.1" } });
  expect(within(dialog).getByRole("button", { name: "OK" })).toBeDisabled();
  fireEvent.change(carbon, { target: { value: "0.12" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(change).toHaveBeenCalledTimes(1));
  expect(change).toHaveBeenCalledWith([
    {
      action: "change",
      id: "material-001",
      settings: [{ key: "environmental.embodiedCarbon", value: 0.12 }],
    },
  ]);
});
