import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { MockAppWindow } from "../src/window/MockAppWindow";
import { chooseFromMenu, titleBar } from "./shellButtons";

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      { folder: "C:\\Projekte\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
    ],
    folders: {
      "C:\\Projekte\\Musterhaus": { project: mockProject("C:\\Projekte\\Musterhaus", "Musterhaus") },
    },
  });
}

async function openMusterhaus(backend: MockBackendClient, appWindow = new MockAppWindow()) {
  render(<App backend={backend} appWindow={appWindow} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("banner");
}

/** The names of the buttons in `element`, in their order. */
function buttonNames(element: HTMLElement): (string | null)[] {
  return within(element)
    .getAllByRole("button")
    .map((button) => button.getAttribute("aria-label") ?? button.textContent);
}

test("the title bar holds the logo, the menus in their order, the project name and the window buttons, not the topbar row", async () => {
  await openMusterhaus(musterhausBackend());

  const bar = titleBar();
  // The menus come with the actions that the open project offers.
  await within(bar).findByRole("button", { name: "Einstellungen" });
  expect(within(bar).getByText("FORMWERK")).toBeInTheDocument();
  expect(within(bar).getByRole("heading", { name: "Musterhaus" })).toBeInTheDocument();
  expect(buttonNames(bar)).toEqual([
    "Projekt",
    "Bearbeiten",
    "Attribute",
    "Einstellungen",
    // The switches of the panels (#235), in the order of the panels.
    "Linkes Panel",
    "Git",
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
    "Minimieren",
    "Maximieren",
    "Schließen",
  ]);
  // The menus stand only there; the commands stay in the topbar below it.
  const banner = screen.getByRole("banner");
  expect(within(banner).getAllByRole("button", { name: "Projekt" })).toHaveLength(1);
  expect(within(bar).queryByRole("button", { name: "Rückgängig" })).toBeNull();
  expect(within(banner).getByRole("button", { name: "Rückgängig" })).toBeInTheDocument();
});

test("the window buttons go to the window adapter, and once it reports „maximiert“ the button is „Wiederherstellen“", async () => {
  const appWindow = new MockAppWindow();
  const minimize = vi.spyOn(appWindow, "minimize");
  const toggleMaximize = vi.spyOn(appWindow, "toggleMaximize");
  const close = vi.spyOn(appWindow, "close");
  await openMusterhaus(musterhausBackend(), appWindow);
  const bar = titleBar();

  fireEvent.click(within(bar).getByRole("button", { name: "Minimieren" }));
  expect(minimize).toHaveBeenCalledExactlyOnceWith();

  // E.g. a double click on the drag area or Windows itself maximises the window.
  act(() => appWindow.reportMaximized(true));
  const restore = await within(bar).findByRole("button", { name: "Wiederherstellen" });
  expect(within(bar).queryByRole("button", { name: "Maximieren" })).toBeNull();
  fireEvent.click(restore);
  expect(toggleMaximize).toHaveBeenCalledExactlyOnceWith();
  expect(await within(bar).findByRole("button", { name: "Maximieren" })).toBeInTheDocument();

  fireEvent.click(within(bar).getByRole("button", { name: "Schließen" }));
  expect(close).toHaveBeenCalledExactlyOnceWith();
});

test("a late answer to the first question does not undo what the window has reported since", async () => {
  const appWindow = new MockAppWindow();
  let answer: (maximized: boolean) => void = () => {};
  const asked = vi
    .spyOn(appWindow, "isMaximized")
    .mockReturnValue(new Promise((resolve) => (answer = resolve)));
  await openMusterhaus(musterhausBackend(), appWindow);
  const bar = titleBar();
  await waitFor(() => expect(asked).toHaveBeenCalled());

  act(() => appWindow.reportMaximized(true));
  await act(async () => answer(false));

  expect(within(bar).getByRole("button", { name: "Wiederherstellen" })).toBeInTheDocument();
});

test("a window that is maximised from the start shows „Wiederherstellen“", async () => {
  await openMusterhaus(musterhausBackend(), new MockAppWindow({ maximized: true }));

  expect(
    await within(titleBar()).findByRole("button", { name: "Wiederherstellen" }),
  ).toBeInTheDocument();
});

test("„Projekt schließen“ in the menu „Projekt“ closes the project and leads to the start screen", async () => {
  const backend = musterhausBackend();
  const closeProject = vi.spyOn(backend, "closeProject");
  await openMusterhaus(backend);

  await chooseFromMenu("Projekt", "Projekt schließen");

  expect(await screen.findByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
  expect(closeProject).toHaveBeenCalledExactlyOnceWith();
  expect(screen.queryByRole("banner")).toBeNull();
});

test("the start screen has the same title bar with the window buttons, without the menus of a project", async () => {
  const appWindow = new MockAppWindow();
  const close = vi.spyOn(appWindow, "close");
  render(<App backend={musterhausBackend()} appWindow={appWindow} />);
  await screen.findByRole("heading", { name: "Zuletzt verwendet" });

  const bar = titleBar();
  expect(within(bar).getByText("FORMWERK")).toBeInTheDocument();
  expect(buttonNames(bar)).toEqual(["Minimieren", "Maximieren", "Schließen"]);
  expect(within(bar).queryByRole("heading")).toBeNull();
  expect(screen.queryByRole("banner")).toBeNull();

  fireEvent.click(within(bar).getByRole("button", { name: "Schließen" }));
  expect(close).toHaveBeenCalledExactlyOnceWith();
});
