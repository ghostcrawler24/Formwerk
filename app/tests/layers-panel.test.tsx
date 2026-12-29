import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockAttributeEntry,
} from "../src/backend/MockBackendClient";
import { showLeftPanels } from "./shellButtons";
import { typeWhenShown } from "./typeWhenShown";

/**
 * Ebenen-Panel mit Ordnern (#174) at Seam C: the panel „Ebenen“ registers on the left
 * through the layout contract and shows the Layers in their folders as a tree; each switch
 * and the Verschneidungsgruppe change their Layer at once as the Undo Step „Layer ändern“,
 * a folder switches all its Layers in one change, „Alle Layer einblenden“ is a step of its
 * own, and a double click opens the Layer editor on its Layer.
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

/**
 * „Wand“ at the top, „Stützen“ in „Tragwerk“, „Innenwände“ and the hidden „Außenwände“ in
 * „Tragwerk/Wände“, „Möbel“ as wireframe in „Möblierung“.
 */
const LAYERS: MockAttributeEntry[] = [
  { id: "layer-001", values: { name: "Wand", visible: true } },
  { id: "layer-002", values: { name: "Stützen", visible: true, folder: "Tragwerk" } },
  { id: "layer-003", values: { name: "Innenwände", visible: true, folder: "Tragwerk/Wände" } },
  { id: "layer-004", values: { name: "Außenwände", visible: false, folder: "Tragwerk/Wände" } },
  {
    id: "layer-005",
    values: { name: "Möbel", visible: true, wireframe: true, folder: "Möblierung" },
  },
];

function musterhausBackend(layers: MockAttributeEntry[] = LAYERS): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    attributes: { layer: layers },
  });
}

/** Opens Musterhaus; the tree of the panel „Ebenen“ once it lists „Wand“. */
async function openPanel(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  // The Ebenen stand in the tab „Panels“ of the left side, behind „Git“ (#357).
  await showLeftPanels();
  const left = await screen.findByRole("complementary", { name: "Linkes Panel" });
  const tree = await within(left).findByRole("tree", { name: "Layer" });
  await within(tree).findByRole("treeitem", { name: "Wand" });
  return tree;
}

function banner(): HTMLElement {
  return screen.getByRole("banner");
}

/** The switch `label` of the Layer or folder `name`, e.g. „Sichtbar: Wand“. */
function switchOf(tree: HTMLElement, label: string): HTMLElement {
  return within(tree).getByRole("button", { name: label });
}

test("the panel Ebenen registers on the left; its command in the menu Attribute shows it", async () => {
  await openPanel(musterhausBackend());

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  expect(within(left).getByRole("heading", { name: "Ebenen" })).toBeInTheDocument();
  const toggle = within(banner()).getByRole("button", { name: "Linkes Panel" });
  expect(toggle).toBeEnabled();
  fireEvent.click(toggle);
  expect(screen.queryByRole("complementary", { name: "Linkes Panel" })).toBeNull();

  fireEvent.click(within(banner()).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Ebenen" }));

  const shown = await screen.findByRole("complementary", { name: "Linkes Panel" });
  // The first button of the panel: the first folder of the tree.
  await waitFor(() =>
    expect(within(shown).getByRole("button", { name: "Ordner Möblierung" })).toHaveFocus(),
  );
});

test("the layers stand in their folders as a tree, folders first and each by name; a folder folds in and out", async () => {
  const tree = await openPanel(musterhausBackend());

  const names = within(tree)
    .getAllByRole("treeitem")
    .map((item) => item.getAttribute("aria-label"));
  expect(names).toEqual([
    "Möblierung",
    "Möbel",
    "Tragwerk",
    "Wände",
    "Außenwände",
    "Innenwände",
    "Stützen",
    "Wand",
  ]);
  const tragwerk = within(tree).getByRole("treeitem", { name: "Tragwerk" });
  expect(tragwerk).toHaveAttribute("aria-expanded", "true");

  fireEvent.click(switchOf(tree, "Ordner Tragwerk"));

  expect(tragwerk).toHaveAttribute("aria-expanded", "false");
  expect(within(tree).queryByRole("treeitem", { name: "Stützen" })).toBeNull();
  expect(within(tree).queryByRole("treeitem", { name: "Innenwände" })).toBeNull();
  fireEvent.click(switchOf(tree, "Ordner Tragwerk"));
  expect(within(tree).getByRole("treeitem", { name: "Stützen" })).toBeInTheDocument();
});

test("what is typed into a Verschneidungsgruppe the moment it appears stays", async () => {
  const name = "Verschneidungsgruppe: Wand";
  typeWhenShown(() => screen.queryByRole("textbox", { name, hidden: true }), "7");

  const tree = await openPanel(musterhausBackend());

  const group = within(tree).getByRole("textbox", { name });
  await waitFor(() => expect(group).toHaveValue("7"), { timeout: 1000 });
});

test("a refused Verschneidungsgruppe stays as typed, and a later try succeeds (#502)", async () => {
  const backend = musterhausBackend();
  const tree = await openPanel(backend);
  const group = within(tree).getByRole("textbox", { name: "Verschneidungsgruppe: Wand" });
  const change = vi.spyOn(backend, "changeCadAttributes").mockResolvedValueOnce({
    status: "error",
    error: { message: "Der Ordner ist gesperrt." },
  });

  fireEvent.change(group, { target: { value: "7" } });
  fireEvent.blur(group);

  expect(await screen.findByText("Der Ordner ist gesperrt.")).toBeVisible();
  expect(group).toHaveValue("7");
  fireEvent.blur(group);
  await waitFor(() => expect(change).toHaveBeenCalledTimes(2));
  await waitFor(() =>
    expect(within(banner()).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Layer ändern (Strg+Z)",
    ),
  );
  expect(group).toHaveValue("7");
});

test("each switch and the Verschneidungsgruppe show their layer and change it at once as „Layer ändern“", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const tree = await openPanel(backend);
  expect(switchOf(tree, "Sichtbar: Wand")).toHaveAttribute("aria-pressed", "true");
  expect(switchOf(tree, "Sichtbar: Außenwände")).toHaveAttribute("aria-pressed", "false");
  expect(switchOf(tree, "Gesperrt: Wand")).toHaveAttribute("aria-pressed", "false");
  expect(switchOf(tree, "Drahtmodell: Möbel")).toHaveAttribute("aria-pressed", "true");
  const group = within(tree).getByRole("textbox", { name: "Verschneidungsgruppe: Wand" });
  expect(group).toHaveValue("1");

  fireEvent.click(switchOf(tree, "Gesperrt: Wand"));

  await waitFor(() =>
    expect(switchOf(tree, "Gesperrt: Wand")).toHaveAttribute("aria-pressed", "true"),
  );
  expect(change).toHaveBeenLastCalledWith(
    [{ action: "change", id: "layer-001", settings: [{ key: "locked", value: true }] }],
    "Layer ändern",
  );
  await waitFor(() =>
    expect(within(banner()).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Layer ändern (Strg+Z)",
    ),
  );

  fireEvent.change(group, { target: { value: "x" } });
  fireEvent.keyDown(group, { key: "Enter" });
  expect(group).toHaveAttribute("aria-invalid", "true");
  expect(change).toHaveBeenCalledTimes(1);
  fireEvent.change(group, { target: { value: "0" } });
  fireEvent.keyDown(group, { key: "Enter" });

  await waitFor(() => expect(change).toHaveBeenCalledTimes(2));
  expect(change).toHaveBeenLastCalledWith(
    [{ action: "change", id: "layer-001", settings: [{ key: "intersectionGroup", value: 0 }] }],
    "Layer ändern",
  );
  await waitFor(() =>
    expect(within(tree).getByRole("textbox", { name: "Verschneidungsgruppe: Wand" })).toHaveValue(
      "0",
    ),
  );
});

test("a folder shows whether its layers are mixed and switches all of them, those of its subfolders too, in one change", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const tree = await openPanel(backend);
  expect(switchOf(tree, "Sichtbar: Ordner Tragwerk")).toHaveAttribute("aria-pressed", "mixed");
  expect(switchOf(tree, "Sichtbar: Ordner Wände")).toHaveAttribute("aria-pressed", "mixed");
  expect(switchOf(tree, "Sichtbar: Ordner Möblierung")).toHaveAttribute("aria-pressed", "true");
  expect(switchOf(tree, "Gesperrt: Ordner Tragwerk")).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(switchOf(tree, "Gesperrt: Ordner Tragwerk"));

  await waitFor(() =>
    expect(switchOf(tree, "Gesperrt: Ordner Tragwerk")).toHaveAttribute("aria-pressed", "true"),
  );
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      { action: "change", id: "layer-002", settings: [{ key: "locked", value: true }] },
      { action: "change", id: "layer-003", settings: [{ key: "locked", value: true }] },
      { action: "change", id: "layer-004", settings: [{ key: "locked", value: true }] },
    ],
    "Layer ändern",
  );
  expect(switchOf(tree, "Gesperrt: Innenwände")).toHaveAttribute("aria-pressed", "true");
  expect(switchOf(tree, "Gesperrt: Wand")).toHaveAttribute("aria-pressed", "false");

  // Mixed, a click shows all of them: only the hidden one changes.
  fireEvent.click(switchOf(tree, "Sichtbar: Ordner Tragwerk"));

  await waitFor(() =>
    expect(switchOf(tree, "Sichtbar: Ordner Tragwerk")).toHaveAttribute("aria-pressed", "true"),
  );
  expect(change).toHaveBeenLastCalledWith(
    [{ action: "change", id: "layer-004", settings: [{ key: "visible", value: true }] }],
    "Layer ändern",
  );
});

test("„Alle Layer einblenden“ shows every hidden layer as a step of its own and is greyed out while all are shown", async () => {
  const backend = musterhausBackend([
    ...LAYERS.slice(0, 4),
    { id: "layer-005", values: { name: "Möbel", visible: false, folder: "Möblierung" } },
  ]);
  const change = vi.spyOn(backend, "changeCadAttributes");
  const tree = await openPanel(backend);
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  const showAll = within(left).getByRole("button", { name: "Alle Layer einblenden" });

  fireEvent.click(showAll);

  await waitFor(() => expect(showAll).toBeDisabled());
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      { action: "change", id: "layer-004", settings: [{ key: "visible", value: true }] },
      { action: "change", id: "layer-005", settings: [{ key: "visible", value: true }] },
    ],
    "Alle Layer einblenden",
  );
  expect(switchOf(tree, "Sichtbar: Möbel")).toHaveAttribute("aria-pressed", "true");
  await waitFor(() =>
    expect(within(banner()).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Alle Layer einblenden (Strg+Z)",
    ),
  );
});

test("after Rückgängig and Wiederholen the panel shows the layers as they are", async () => {
  const tree = await openPanel(musterhausBackend());
  fireEvent.click(switchOf(tree, "Sichtbar: Wand"));
  await waitFor(() =>
    expect(switchOf(tree, "Sichtbar: Wand")).toHaveAttribute("aria-pressed", "false"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  await waitFor(() =>
    expect(switchOf(tree, "Sichtbar: Wand")).toHaveAttribute("aria-pressed", "true"),
  );

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });

  await waitFor(() =>
    expect(switchOf(tree, "Sichtbar: Wand")).toHaveAttribute("aria-pressed", "false"),
  );
});

test("a double click on a layer opens the Layer editor on it, with its folder", async () => {
  const tree = await openPanel(musterhausBackend());

  fireEvent.doubleClick(within(tree).getByText("Stützen"));

  const dialog = await screen.findByRole("dialog", { name: "Layer" });
  expect(await within(dialog).findByRole("option", { name: /Stützen/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(within(dialog).getByRole("textbox", { name: "Ordner" })).toHaveValue("Tragwerk");
});
