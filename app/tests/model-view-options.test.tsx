import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
// The entries the kernel supplies, which the mock has too.
import supplied from "../../crates/project-kernel/data/model-view-options.json";
import { chooseFromMenu } from "./shellButtons";

/*
 * Die Modellansichtsoptionen (#588) at Seam C: the choice „Modellansichtsoptionen“ at the floor
 * plan beside „Umbau-Filter“ lists the entries of the project, „Detailliert“ and „Übersicht“ to
 * begin with, and the menu „Attribute“ edits them. The choice holds for the session. What it
 * draws is the core's (Seam B): the walls of the mock have no layers and no hatches.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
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

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

function optionsChoice(): HTMLElement {
  return within(screen.getByRole("main")).getByRole("combobox", {
    name: "Modellansichtsoptionen",
  });
}

/** The names the choice offers. */
function offered(): (string | null)[] {
  return within(optionsChoice())
    .getAllByRole("option")
    .map((option) => option.textContent);
}

async function openEditor(): Promise<HTMLElement> {
  await chooseFromMenu("Attribute", "Modellansichtsoptionen");
  const dialog = await screen.findByRole("dialog", { name: "Modellansichtsoptionen" });
  await within(dialog).findByRole("option", { name: /Detailliert/ });
  return dialog;
}

test("the choice stands at the floor plan with „Detailliert“ chosen and holds another one", async () => {
  const backend = musterhausBackend();
  const choose = vi.spyOn(backend, "chooseModelViewOptions");
  await openPlan(backend);

  expect(offered()).toEqual(["Detailliert", "Übersicht"]);
  expect(optionsChoice()).toHaveDisplayValue("Detailliert");

  fireEvent.change(optionsChoice(), { target: { value: "model-view-options-002" } });
  await waitFor(() => expect(optionsChoice()).toHaveDisplayValue("Übersicht"));
  expect(choose).toHaveBeenLastCalledWith("model-view-options-002");
  // Nothing is written.
  const changes = await backend.workingChanges();
  expect(changes.status === "ok" && changes.data.entries).toEqual([]);

  await chooseFromMenu("Projekt", "Projekt schließen");
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(optionsChoice()).toHaveDisplayValue("Detailliert");
});

test("own options of the editor stand in the choice", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const dialog = await openEditor();
  fireEvent.click(within(dialog).getByRole("button", { name: "Neu" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "Rohbau" },
  });
  expect(within(dialog).getByRole("checkbox", { name: "Schraffuren" })).toBeChecked();
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Aufbauten" }), {
    target: { value: "core" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(offered()).toEqual(["Detailliert", "Übersicht", "Rohbau"]));
});

test("the mock has the entries the backend supplies to a new project", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const lists = await backend.cadAttributes();
  const list = lists.status === "ok" && lists.data.find(({ kind }) => kind === "modelViewOptions");

  expect(
    list &&
      list.entries.map(({ id, values }) => [
        id,
        Object.fromEntries(values.map(({ key, value }) => [key, value])),
      ]),
  ).toEqual(supplied.map((entry, index) => [`model-view-options-00${index + 1}`, entry]));
});
