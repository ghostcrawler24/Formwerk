import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Topbar nur mit Symbolen (#207): jeder Befehl zeigt sein Symbol statt Text, mit dem Namen
 * als zugänglichem Namen und dem Namen samt Kürzel als Tooltip; ein Befehl ohne `icon` zeigt
 * seinen Text und fällt hier auf. Dass die Topbar bei 1280 px eine Zeile ist, sieht nur das
 * E2E (`demo-m3`).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

async function openProject(): Promise<HTMLElement> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  return screen.getByRole("banner");
}

/** The buttons of the commands in the topbar and the panel switches in the title bar. */
function commandButtons(banner: HTMLElement): HTMLButtonElement[] {
  return [
    ...banner.querySelectorAll<HTMLButtonElement>(
      ".shell-commands button, .shell-panel-toggles button",
    ),
  ];
}

test("every command of the topbar is a symbol without visible text", async () => {
  const banner = await openProject();
  const buttons = commandButtons(banner);

  expect(buttons.length).toBeGreaterThanOrEqual(12);
  for (const button of buttons) {
    const name = button.getAttribute("aria-label") ?? button.textContent;
    expect(button.textContent, `${name} shows text`).toBe("");
    expect(button.querySelector("svg"), `${name} has no symbol`).not.toBeNull();
  }
});

test("the symbols keep the names of the commands and carry the key in the tooltip", async () => {
  const banner = await openProject();

  for (const name of [
    "Rückgängig",
    "Wiederholen",
    "Model Commit",
    "3D",
    "Suchen & Auswählen",
    "Auf Geschoss",
    "Anpassen",
    "Teilen",
    "Schnittpunkt",
    "Löschen",
    "Bezugsseite",
  ]) {
    expect(within(banner).getByRole("button", { name })).toBeInTheDocument();
  }
  expect(within(banner).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
    "title",
    expect.stringContaining("Strg+Z"),
  );
  expect(within(banner).getByRole("button", { name: "Löschen" })).toHaveAttribute(
    "title",
    "Löschen (Entf)",
  );
});

test("the switches of the panels stand in the title bar, not among the commands (#235)", async () => {
  const banner = await openProject();
  const titleBar = within(banner).getByRole("group", { name: "Titelleiste" });

  const switches = [...titleBar.querySelectorAll(".shell-panel-toggles button")].map((button) =>
    button.getAttribute("aria-label"),
  );
  expect(switches).toEqual([
    "Linkes Panel",
    "Git",
    // #580
    "Navigator",
    "Ebenen",
    "Prüfung",
    "Suchen & Auswählen",
    // #383
    "Kommentare",
    "Notizblock",
    "Oberflächen-Katalog",
    "Bauteile",
    "KI",
    "Rechtes Panel",
  ]);
  expect(banner.querySelectorAll(".shell-commands .shell-panel-switch")).toHaveLength(0);
  for (const name of ["Navigator", "Ebenen", "Prüfung", "Suchen & Auswählen", "Kommentare", "Oberflächen-Katalog", "Bauteile", "KI"]) {
    expect(within(titleBar).getByRole("button", { name })).toHaveAttribute("aria-pressed", "true");
    expect(within(banner.querySelector(".shell-commands") as HTMLElement).queryByRole("button", { name })).toBeNull();
  }
});

test("a button with a key announces it as aria-keyshortcuts, its name stays without it (#215)", async () => {
  const banner = await openProject();

  const keys: Record<string, string> = {
    Rückgängig: "Control+Z",
    Wiederholen: "Control+Shift+Z",
    Löschen: "Delete",
    "3D": "F3",
  };
  for (const [name, shortcut] of Object.entries(keys)) {
    expect(within(banner).getByRole("button", { name })).toHaveAttribute(
      "aria-keyshortcuts",
      shortcut,
    );
  }
  // Without a key in its title there is no attribute.
  for (const name of ["Model Commit", "Schnittpunkt", "Linkes Panel"]) {
    expect(within(banner).getByRole("button", { name })).not.toHaveAttribute("aria-keyshortcuts");
  }
});
