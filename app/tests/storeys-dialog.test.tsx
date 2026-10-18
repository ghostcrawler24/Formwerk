import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ChangeResult, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus with its Erdgeschoss at 0.00 m and, with `upper`, an Obergeschoss at 3.00 m. */
function musterhaus({ upper = false } = {}): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  if (!upper) {
    return project;
  }
  return {
    ...project,
    storeys: [...project.storeys, { id: "storey-001", name: "Obergeschoss", elevation: 3 }],
    scenes: [...project.scenes, { storeyId: "storey-001", meshes: [] }],
  };
}

/** The mock with `project` among the recently used projects. */
function backendWith(project: ProjectState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen and then the popup „Geschosse“ from the topbar. */
async function openStoreys(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");
  fireEvent.click(await within(topbar).findByRole("button", { name: "Geschosse" }));
  return screen.getByRole("dialog", { name: "Geschosse" });
}

/** Name and elevation of each row of the popup, from top to bottom. */
function rows(dialog: HTMLElement): string[][] {
  return within(dialog)
    .getAllByRole("row")
    .slice(1)
    .map((row) => within(row).getAllByRole("cell").map((cell) => cell.textContent ?? ""));
}

/** The name of the marked row. */
function marked(dialog: HTMLElement): string | undefined {
  const selected = within(dialog)
    .getAllByRole("row")
    .filter((row) => row.getAttribute("aria-selected") === "true");
  expect(selected).toHaveLength(1);
  return within(selected[0]).getAllByRole("cell")[0].textContent ?? undefined;
}

/** The row named `name`. */
function row(dialog: HTMLElement, name: string): HTMLElement {
  const found = within(dialog)
    .getAllByRole("row")
    .find((candidate) => within(candidate).queryAllByRole("cell")[0]?.textContent === name);
  if (found === undefined) {
    throw new Error(`no row ${name}`);
  }
  return found;
}

function click(dialog: HTMLElement, button: string): void {
  fireEvent.click(within(dialog).getByRole("button", { name: button }));
}

/** The titles of the tabs, in their order. */
function tabs(): string[] {
  return screen.getAllByRole("tab").map((tab) => tab.textContent ?? "");
}

test("the popup lists the Storeys with the highest on top and elevations in metres with three decimals; the top row is marked, a click marks another", async () => {
  const dialog = await openStoreys(backendWith(musterhaus({ upper: true })));

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "3.000"],
    ["Erdgeschoss", "0.000"],
  ]);
  expect(marked(dialog)).toBe("Obergeschoss");

  fireEvent.click(row(dialog, "Erdgeschoss"));

  expect(marked(dialog)).toBe("Erdgeschoss");
});

test("„Darüber einfügen“ over the top Storey puts „Neues Geschoss“ 3.00 m higher and marks it", async () => {
  const dialog = await openStoreys(backendWith(musterhaus()));

  click(dialog, "Darüber einfügen");

  expect(rows(dialog)).toEqual([
    ["Neues Geschoss", "3.000"],
    ["Erdgeschoss", "0.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
});

test("„Darüber einfügen“ over the Erdgeschoss with a Storey at 3.00 m puts the new one at 3.00 m and moves that one to 6.00 m before OK", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));

  click(dialog, "Darüber einfügen");

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "6.000"],
    ["Neues Geschoss", "3.000"],
    ["Erdgeschoss", "0.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("„Darunter einfügen“ works the other way round: under the lowest Storey 3.00 m lower, under the Obergeschoss the Storeys below move down", async () => {
  const single = await openStoreys(backendWith(musterhaus()));
  click(single, "Darunter einfügen");
  expect(rows(single)).toEqual([
    ["Erdgeschoss", "0.000"],
    ["Neues Geschoss", "-3.000"],
  ]);
  expect(marked(single)).toBe("Neues Geschoss");
  // A new start of the app for the second project.
  cleanup();

  const dialog = await openStoreys(backendWith(musterhaus({ upper: true })));
  expect(marked(dialog)).toBe("Obergeschoss");
  click(dialog, "Darunter einfügen");

  expect(rows(dialog)).toEqual([
    ["Obergeschoss", "3.000"],
    ["Neues Geschoss", "0.000"],
    ["Erdgeschoss", "-3.000"],
  ]);
  expect(marked(dialog)).toBe("Neues Geschoss");
});

test("OK without a difference only closes the popup", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));

  click(dialog, "OK");

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(changeStoreys).not.toHaveBeenCalled();
});

test("OK hands the list from bottom to top to changeStoreys; accepted, the popup closes and the new Storey gets its tab", async () => {
  const backend = backendWith(musterhaus({ upper: true }));
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  fireEvent.click(row(dialog, "Erdgeschoss"));
  click(dialog, "Darüber einfügen");

  click(dialog, "OK");

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(changeStoreys).toHaveBeenCalledExactlyOnceWith([
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0 },
    { id: null, name: "Neues Geschoss", elevation: 3 },
    { id: "storey-001", name: "Obergeschoss", elevation: 6 },
  ]);
  expect(tabs()).toEqual([
    "Grundriss Erdgeschoss",
    "Grundriss Neues Geschoss",
    "Grundriss Obergeschoss",
  ]);
});

test("a blocked result keeps the popup open with the message and its list", async () => {
  const backend = backendWith(musterhaus());
  const message = "Die Geschosse wurden nicht geändert: Storey storey-002 must have a name that is not blank.";
  vi.spyOn(backend, "changeStoreys").mockImplementation(async () => {
    const state = await backend.projectState();
    if (state.status === "error") {
      throw new Error(state.error.message);
    }
    const blocked: ChangeResult = { status: "blocked", report: [], message, state: state.data };
    return { status: "ok", data: blocked };
  });
  const dialog = await openStoreys(backend);
  click(dialog, "Darüber einfügen");

  click(dialog, "OK");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(message);
  expect(screen.getByRole("dialog", { name: "Geschosse" })).toBe(dialog);
  expect(rows(dialog)).toEqual([
    ["Neues Geschoss", "3.000"],
    ["Erdgeschoss", "0.000"],
  ]);
  expect(tabs()).toEqual(["Grundriss Erdgeschoss"]);
});

test("„Abbrechen“ and Escape close the popup without a change", async () => {
  const backend = backendWith(musterhaus());
  const changeStoreys = vi.spyOn(backend, "changeStoreys");
  const dialog = await openStoreys(backend);
  click(dialog, "Darüber einfügen");

  click(dialog, "Abbrechen");

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  fireEvent.click(
    within(screen.getByRole("banner")).getByRole("button", { name: "Geschosse" }),
  );
  const again = screen.getByRole("dialog", { name: "Geschosse" });
  expect(rows(again)).toEqual([["Erdgeschoss", "0.000"]]);
  click(again, "Darunter einfügen");
  // jsdom does not close a dialog on Escape; the browser closes it like this.
  act(() => (again as HTMLDialogElement).close());

  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(changeStoreys).not.toHaveBeenCalled();
  expect(tabs()).toEqual(["Grundriss Erdgeschoss"]);
});
