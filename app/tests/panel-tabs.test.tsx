import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton, showLeftPanels } from "./shellButtons";

/*
 * Panels ein- und ausblendbar, KI als eigener Tab rechts (#235): jedes Panel links und
 * rechts hat in der Titelleiste einen Schalter (`aria-pressed` = sichtbar); die rechte Seite
 * hat die Tabs „KI“ (Chat und Bauteil-Liste) und „Panels“ (die übrigen); der Chat nimmt die
 * Bauteil-Liste mit, wenn er aus- oder eingeblendet wird.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

async function openProject(): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

/** The switch of the panel `name` in the title bar. */
function panelSwitch(name: string): HTMLElement {
  return within(screen.getByRole("group", { name: "Titelleiste" })).getByRole("button", { name });
}

/** The panel `name` if it is shown, else `null`. */
function panel(name: string): HTMLElement | null {
  return screen.queryByRole("region", { name });
}

function rightTab(name: string): HTMLElement {
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  return within(right).getByRole("tab", { name });
}

test("every panel has a switch in the title bar that hides and shows it", async () => {
  await openProject();
  fireEvent.click(rightTab("Panels"));
  // The Ebenen stand in the tab „Panels“ of the left side, behind „Git“ (#357).
  await showLeftPanels();

  for (const name of ["Ebenen", "Prüfung", "Suchen & Auswählen", "Oberflächen-Katalog"]) {
    expect(panel(name), `${name} shown`).toBeInTheDocument();
    expect(panelSwitch(name)).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(panelSwitch(name));
    expect(panelSwitch(name)).toHaveAttribute("aria-pressed", "false");
    expect(panel(name), `${name} hidden`).not.toBeInTheDocument();

    fireEvent.click(panelSwitch(name));
    expect(panelSwitch(name)).toHaveAttribute("aria-pressed", "true");
    expect(panel(name), `${name} shown again`).toBeInTheDocument();
  }
});

test("the right side has the tabs KI and Panels, each showing only its panels", async () => {
  await openProject();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });

  expect(within(right).getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["KI", "Panels"]);

  // „KI“ is shown first, with the chat and the Bauteil-Liste.
  expect(rightTab("KI")).toHaveAttribute("aria-selected", "true");
  expect(panel("KI")).toBeInTheDocument();
  expect(panel("Bauteile")).toBeInTheDocument();
  expect(panel("Prüfung")).not.toBeInTheDocument();
  expect(panel("Suchen & Auswählen")).not.toBeInTheDocument();
  expect(panel("Oberflächen-Katalog")).not.toBeInTheDocument();

  fireEvent.click(rightTab("Panels"));

  expect(rightTab("Panels")).toHaveAttribute("aria-selected", "true");
  expect(panel("Prüfung")).toBeInTheDocument();
  expect(panel("Suchen & Auswählen")).toBeInTheDocument();
  expect(panel("Oberflächen-Katalog")).toBeInTheDocument();
  expect(panel("KI")).not.toBeInTheDocument();
  expect(panel("Bauteile")).not.toBeInTheDocument();
});

test("hiding the chat hides the Bauteil-Liste with it, other panels stay; showing it brings both back", async () => {
  await openProject();

  fireEvent.click(panelSwitch("KI"));

  expect(panelSwitch("KI")).toHaveAttribute("aria-pressed", "false");
  expect(panelSwitch("Bauteile")).toHaveAttribute("aria-pressed", "false");
  expect(panel("KI")).not.toBeInTheDocument();
  expect(panel("Bauteile")).not.toBeInTheDocument();
  for (const name of ["Prüfung", "Suchen & Auswählen", "Oberflächen-Katalog"]) {
    expect(panelSwitch(name)).toHaveAttribute("aria-pressed", "true");
  }

  fireEvent.click(panelSwitch("KI"));

  expect(panel("KI")).toBeInTheDocument();
  expect(panel("Bauteile")).toBeInTheDocument();
});

test("the Bauteil-Liste alone can be hidden, the chat stays", async () => {
  await openProject();

  fireEvent.click(panelSwitch("Bauteile"));

  expect(panel("Bauteile")).not.toBeInTheDocument();
  expect(panel("KI")).toBeInTheDocument();
  expect(panelSwitch("KI")).toHaveAttribute("aria-pressed", "true");
});

test("showing a panel of the other tab goes to that tab", async () => {
  await openProject();
  fireEvent.click(rightTab("Panels"));
  fireEvent.click(panelSwitch("Prüfung"));
  fireEvent.click(panelSwitch("KI"));
  fireEvent.click(panelSwitch("Bauteile"));
  fireEvent.click(panelSwitch("Prüfung"));
  expect(rightTab("Panels")).toHaveAttribute("aria-selected", "true");

  fireEvent.click(panelSwitch("KI"));

  expect(rightTab("KI")).toHaveAttribute("aria-selected", "true");
  expect(panel("KI")).toBeInTheDocument();
});
