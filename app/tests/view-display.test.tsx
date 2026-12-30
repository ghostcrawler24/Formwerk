import { fireEvent, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { choiceAtPlan, openFloorPlan, openViewDisplay, viewDisplayButton } from "./planSupport";

/*
 * „Darstellung“ at the floor plan (#598) at Seam C: one button instead of five choices in the bar,
 * so that the bar fits beside the Storey switcher with both side panels open. That it does is
 * measured in the real window (`e2e/no-sideways-scroll.e2e.ts`); jsdom has no layout.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

async function openMusterhaus(): Promise<void> {
  await openFloorPlan(
    new MockBackendClient({
      recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
      folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    }),
  );
}

test("the bar holds one button, which folds out every choice of the view", async () => {
  await openMusterhaus();
  const main = within(screen.getByRole("main"));
  expect(main.queryByRole("combobox")).toBeNull();
  expect(viewDisplayButton()).toHaveAttribute("aria-expanded", "false");

  const display = within(openViewDisplay());
  expect(display.getAllByRole("combobox").map((choice) => choice.getAttribute("aria-label"))).toEqual([
    "Stiftset",
    "Umbau-Filter",
    "Modellansichtsoptionen",
    "Darstellungsstil",
  ]);
  expect(display.getByRole("group", { name: "Override-Regeln" })).toBeInTheDocument();
});

test("the button counts what is not the standard and names all of it in its tooltip", async () => {
  await openMusterhaus();
  expect(viewDisplayButton()).toHaveAccessibleName("Darstellung");
  expect(viewDisplayButton().title).toContain("Umbau-Filter: Alle");

  fireEvent.change(choiceAtPlan("Umbau-Filter"), { target: { value: "renovation-filter-002" } });
  expect(await screen.findByRole("button", { name: "Darstellung (1)" })).toBe(viewDisplayButton());
  expect(viewDisplayButton().title).toContain("Umbau-Filter: Neu und Bestand");
  expect(viewDisplayButton().title).toContain("Override-Regeln: keine");
});

test("Escape closes it and gives the focus back to the button, a click elsewhere closes it too", async () => {
  await openMusterhaus();
  const display = openViewDisplay();
  fireEvent.keyDown(within(display).getByRole("combobox", { name: "Stiftset" }), { key: "Escape" });
  expect(display).not.toBeInTheDocument();
  expect(viewDisplayButton()).toHaveFocus();

  const again = openViewDisplay();
  fireEvent.pointerDown(document.body);
  expect(again).not.toBeInTheDocument();
});
