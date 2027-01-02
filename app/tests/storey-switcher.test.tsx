import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MOCK_EMPTY_PLAN, MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { selectedCenterTab } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with three Storeys, listed in the project state not by elevation: Obergeschoss
 * at 3.00 m, Erdgeschoss at 0.00 m and Dachgeschoss at 6.00 m.
 */
function threeStoreys(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  return {
    ...project,
    storeys: [
      { id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 },
      { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
      { id: "storey-002", name: "Dachgeschoss", elevation: 6, height: 3 },
    ],
    scenes: ["storey-ground", "storey-001", "storey-002"].map((storeyId) => ({
      storeyId,
      parts: [],
      meshes: [],
      walls: [],
      surfaces: [],
      ...MOCK_EMPTY_PLAN,
    })),
  };
}

/** Opens Musterhaus from the start screen, as far as the plan of its first Storey. */
async function openMusterhaus(): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: threeStoreys() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await within(await screen.findByRole("banner")).findByRole("button", { name: "Projekt" });
}

/** The Storey switcher at the plan that is shown. */
function switcher(): HTMLElement {
  return screen.getByRole("navigation", { name: "Geschoss wechseln" });
}

/** The names in the switcher, from top to bottom. */
function switcherStoreys(): string[] {
  return within(switcher())
    .getAllByRole("button")
    .map((button) => button.textContent ?? "");
}

/** The name of the Storey the switcher marks as the one of its plan. */
function current(): string | undefined {
  const marked = within(switcher())
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-current") === "true");
  expect(marked).toHaveLength(1);
  return marked[0].textContent ?? undefined;
}

test("at the plan the switcher lists the Storeys with the highest on top and marks the plan's own", async () => {
  await openMusterhaus();

  expect(switcherStoreys()).toEqual(["Dachgeschoss", "Obergeschoss", "Erdgeschoss"]);
  expect(selectedCenterTab()).toHaveTextContent("Grundriss Obergeschoss");
  expect(current()).toBe("Obergeschoss");
});

test("a click in the switcher opens the plan of that Storey and makes it active, also a closed one", async () => {
  await openMusterhaus();
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Dachgeschoss · main schließen" }));
  expect(screen.queryByRole("tab", { name: "Grundriss Dachgeschoss · main" })).not.toBeInTheDocument();

  fireEvent.click(within(switcher()).getByRole("button", { name: "Dachgeschoss" }));

  expect(selectedCenterTab()).toHaveTextContent("Grundriss Dachgeschoss");
  expect(screen.getByRole("img", { name: "Grundriss Dachgeschoss" })).toBeInTheDocument();
  expect(current()).toBe("Dachgeschoss");

  fireEvent.click(within(switcher()).getByRole("button", { name: "Erdgeschoss" }));

  expect(selectedCenterTab()).toHaveTextContent("Grundriss Erdgeschoss");
  expect(current()).toBe("Erdgeschoss");
});

test("after a change in the popup „Geschosse“ the switcher shows the new Storeys", async () => {
  await openMusterhaus();
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Geschosse" }));
  const dialog = screen.getByRole("dialog", { name: "Geschosse" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Darüber einfügen" }));

  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() =>
    expect(switcherStoreys()).toEqual([
      "Neues Geschoss",
      "Dachgeschoss",
      "Obergeschoss",
      "Erdgeschoss",
    ]),
  );
  expect(current()).toBe("Obergeschoss");
});
