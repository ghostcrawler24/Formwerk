import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { choiceAtPlan } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with two walls, both on the mock's Layer „Wand“. */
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

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** Opens Musterhaus, then *Attribute › Layer*; the editor once its list is there. */
async function openLayerEditor(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const banner = screen.getByRole("banner");
  fireEvent.click(await within(banner).findByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Layer" }));
  const dialog = await screen.findByRole("dialog", { name: "Layer" });
  await within(dialog).findByRole("option", { name: /Wand/ });
  return dialog;
}

test("the layer editor lists the layers with how often each is used and greys out deleting a used one", async () => {
  const dialog = await openLayerEditor(musterhausBackend());

  const wand = within(dialog).getByRole("option", { name: /Wand/ });
  expect(wand).toHaveAttribute("aria-selected", "true");
  expect(within(wand).getByTitle("Verwendet von 2 Bauteilen, Attributen oder Saved Views")).toHaveTextContent(
    "2",
  );
  expect(within(dialog).getByRole("button", { name: "Löschen" })).toBeDisabled();
  expect(within(dialog).getByRole("textbox", { name: "Name" })).toHaveValue("Wand");
  expect(within(dialog).getByRole("checkbox", { name: "Sichtbar" })).toBeChecked();
});

test("Neu, Duplizieren and changes go to the core as one change on OK", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openLayerEditor(backend);

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Sichtbar" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Duplizieren" }));
  expect(within(dialog).getByRole("option", { name: /Wand Kopie/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  expect(name).toHaveValue("Neuer Layer");
  fireEvent.change(name, { target: { value: "Möbel" } });
  expect(within(dialog).getByRole("button", { name: "Löschen" })).toBeEnabled();
  expect(change).not.toHaveBeenCalled();

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
  expect(change).toHaveBeenCalledTimes(1);
  expect(change).toHaveBeenCalledWith([
    { action: "change", id: "layer-001", settings: [{ key: "visible", value: false }] },
    {
      action: "create",
      kind: "layer",
      settings: [
        { key: "name", value: "Wand Kopie" },
        { key: "visible", value: false },
        { key: "wireframe", value: false },
        { key: "intersectionGroup", value: 1 },
        { key: "locked", value: false },
        { key: "folder", value: null },
      ],
    },
    {
      action: "create",
      kind: "layer",
      settings: [
        { key: "name", value: "Möbel" },
        { key: "visible", value: true },
        { key: "wireframe", value: false },
        { key: "intersectionGroup", value: 1 },
        { key: "locked", value: false },
        { key: "folder", value: null },
      ],
    },
  ]);
  // The action offers its new title in an effect after the dialog has closed.
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toHaveAttribute("title", expect.stringContaining("Attribute ändern")),
  );
});

test("a new layer can be deleted again, the search filters the list, and Abbrechen sends nothing", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openLayerEditor(backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));
  expect(within(dialog).queryByRole("option", { name: /Neuer Layer/ })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.change(within(dialog).getByRole("searchbox", { name: "Suchen" }), {
    target: { value: "wa" },
  });
  expect(within(dialog).getAllByRole("option").map((option) => option.textContent)).toEqual([
    expect.stringContaining("Wand"),
  ]);

  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
  expect(change).not.toHaveBeenCalled();
});

test("a change the core blocks keeps the editor open with its message", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "changeCadAttributes").mockResolvedValue({
    status: "ok",
    data: {
      status: "blocked",
      report: [],
      message: "Die Attribute wurden nicht geändert: Layer layer-002 must contain name.",
      state: musterhaus(),
      entries: [],
    },
  });
  const dialog = await openLayerEditor(backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Attribute wurden nicht geändert: Layer layer-002 must contain name.",
  );
  expect(screen.getByRole("dialog", { name: "Layer" })).toBeInTheDocument();
});

test("the intersection group starts at 1, takes whole numbers from 0, and an invalid one greys out OK", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  const dialog = await openLayerEditor(backend);
  const group = within(dialog).getByRole("textbox", { name: "Verschneidungsgruppe" });
  const ok = within(dialog).getByRole("button", { name: "OK" });
  expect(group).toHaveValue("1");

  for (const invalid of ["-1", "1.5", ""]) {
    fireEvent.change(group, { target: { value: invalid } });
    expect(group).toHaveAttribute("aria-invalid", "true");
    expect(ok).toBeDisabled();
  }
  fireEvent.change(group, { target: { value: "0" } });
  expect(ok).toBeEnabled();
  fireEvent.click(ok);

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Layer" })).toBeNull());
  expect(change).toHaveBeenCalledWith([
    { action: "change", id: "layer-001", settings: [{ key: "intersectionGroup", value: 0 }] },
  ]);
});

test("what is typed stays when the project changes meanwhile", async () => {
  const dialog = await openLayerEditor(musterhausBackend());
  const name = () => within(dialog).getByRole("textbox", { name: "Name" });
  fireEvent.change(name(), { target: { value: "Tragwand" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));

  fireEvent.change(choiceAtPlan("Umbau-Filter"), { target: { value: "renovation-filter-002" } });
  await waitFor(() =>
    expect(choiceAtPlan("Umbau-Filter")).toHaveDisplayValue("Neu und Bestand"),
  );
  await act(async () => {});

  expect(within(dialog).getByRole("option", { name: /Tragwand/ })).toBeInTheDocument();
  expect(name()).toHaveValue("Neuer Layer");
});

test("the arrow keys, Pos1 and Ende choose an entry of the list", async () => {
  const dialog = await openLayerEditor(musterhausBackend());
  // Two more; the last one is chosen.
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  const list = within(dialog).getByRole("listbox", { name: "Einträge" });
  expect(list).toHaveAttribute("tabindex", "0");
  const options = () => within(list).getAllByRole("option");
  const chosen = () => options().findIndex((o) => o.getAttribute("aria-selected") === "true");
  const last = options().length - 1;
  expect(last).toBeGreaterThan(1);

  fireEvent.keyDown(list, { key: "Home" });
  expect(chosen()).toBe(0);
  fireEvent.keyDown(list, { key: "ArrowUp" });
  expect(chosen()).toBe(0);
  fireEvent.keyDown(list, { key: "ArrowDown" });
  expect(chosen()).toBe(1);
  expect(list).toHaveAttribute("aria-activedescendant", options()[1].id);
  fireEvent.keyDown(list, { key: "End" });
  fireEvent.keyDown(list, { key: "ArrowDown" });
  expect(chosen()).toBe(last);
  fireEvent.keyDown(list, { key: "ArrowUp" });
  expect(chosen()).toBe(last - 1);
});
