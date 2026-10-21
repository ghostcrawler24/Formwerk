import { fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import {
  useAction,
  useLayoutContract,
  type Place,
  type Registration,
} from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";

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

test("after opening a project the shell shows its name in the topbar, the panels and the status bar", async () => {
  render(<App backend={musterhausBackend()} />);

  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));

  const topbar = await screen.findByRole("banner");
  expect(within(topbar).getByRole("heading", { name: "Musterhaus" })).toBeInTheDocument();
  expect(screen.getByRole("main")).toBeInTheDocument();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("heading", { name: "Prüfung" })).toBeInTheDocument();
  expect(screen.getByRole("contentinfo")).toHaveTextContent("Bereit.");
  expect(screen.queryByRole("heading", { name: "Zuletzt verwendet" })).not.toBeInTheDocument();
});

test("„Projekt schließen“ closes the project in the backend and shows the start screen", async () => {
  const backend = musterhausBackend();
  const closeProject = vi.spyOn(backend, "closeProject");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");

  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt schließen" }));

  expect(await screen.findByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
  expect(closeProject).toHaveBeenCalledExactlyOnceWith();
  expect(screen.queryByRole("banner")).not.toBeInTheDocument();
  expect(await screen.findByRole("button", { name: /Musterhaus/ })).toBeInTheDocument();
});

test("the left panel of the open project is empty: it takes no space and its toggle is greyed out", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");

  expect(screen.queryByRole("complementary", { name: "Linkes Panel" })).not.toBeInTheDocument();
  expect(within(topbar).getByRole("button", { name: "Linkes Panel" })).toBeDisabled();
  expect(within(topbar).getByRole("button", { name: "Rechtes Panel" })).toBeEnabled();
});

test("the toggle at the top right hides the panel „Prüfung“ and shows it again", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");
  const toggle = within(topbar).getByRole("button", { name: "Rechtes Panel" });
  expect(toggle).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(toggle);

  expect(toggle).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("complementary", { name: "Rechtes Panel" })).not.toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "Prüfung" })).not.toBeInTheDocument();

  fireEvent.click(toggle);

  expect(toggle).toHaveAttribute("aria-pressed", "true");
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("heading", { name: "Prüfung" })).toBeInTheDocument();
});

/** A test panel with a state of its own: a counter that counts up on a click. */
function TestPanel({ name }: { name: string }) {
  const [count, setCount] = useState(0);
  return (
    <button type="button" onClick={() => setCount((value) => value + 1)}>
      {`${name}: ${count}`}
    </button>
  );
}

function testPanelAt(place: Place, name: string): Registration {
  return { id: name, title: `Titel von ${name}`, place, component: <TestPanel name={name} /> };
}

test("test panels register left and right, each under its title, several one below the other", () => {
  render(
    <Shell
      registrations={[
        testPanelAt("left", "Panel A"),
        testPanelAt("left", "Panel B"),
        testPanelAt("right", "Panel C"),
      ]}
    />,
  );

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  const sections = within(left).getAllByRole("region");
  expect(sections).toHaveLength(2);
  expect(within(sections[0]).getByRole("heading", { name: "Titel von Panel A" })).toBeInTheDocument();
  expect(within(sections[0]).getByRole("button", { name: "Panel A: 0" })).toBeInTheDocument();
  expect(within(sections[1]).getByRole("heading", { name: "Titel von Panel B" })).toBeInTheDocument();
  expect(within(sections[1]).getByRole("button", { name: "Panel B: 0" })).toBeInTheDocument();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("heading", { name: "Titel von Panel C" })).toBeInTheDocument();
  const topbar = screen.getByRole("banner");
  expect(within(topbar).getByRole("button", { name: "Linkes Panel" })).toHaveAttribute("aria-pressed", "true");
  expect(within(topbar).getByRole("button", { name: "Rechtes Panel" })).toHaveAttribute("aria-pressed", "true");
});

test("a hidden panel keeps its components mounted: shown again, they have kept their state", () => {
  render(<Shell registrations={[testPanelAt("left", "Panel A"), testPanelAt("right", "Panel C")]} />);
  const topbar = screen.getByRole("banner");
  fireEvent.click(screen.getByRole("button", { name: "Panel A: 0" }));
  fireEvent.click(screen.getByRole("button", { name: "Panel A: 1" }));

  fireEvent.click(within(topbar).getByRole("button", { name: "Linkes Panel" }));

  expect(within(topbar).getByRole("button", { name: "Linkes Panel" })).toHaveAttribute("aria-pressed", "false");
  expect(screen.queryByRole("complementary", { name: "Linkes Panel" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Panel A: 2" })).not.toBeInTheDocument();
  // The other panel stays.
  expect(screen.getByRole("complementary", { name: "Rechtes Panel" })).toBeInTheDocument();

  fireEvent.click(within(topbar).getByRole("button", { name: "Linkes Panel" }));

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  expect(within(left).getByRole("button", { name: "Panel A: 2" })).toBeInTheDocument();
});

test("a side panel without registrations takes no space and its toggle is greyed out", () => {
  render(<Shell registrations={[testPanelAt("left", "Panel A")]} />);
  const topbar = screen.getByRole("banner");

  expect(screen.queryByRole("complementary", { name: "Rechtes Panel" })).not.toBeInTheDocument();
  expect(within(topbar).getByRole("button", { name: "Rechtes Panel" })).toBeDisabled();
  expect(within(topbar).getByRole("button", { name: "Linkes Panel" })).toBeEnabled();
});

test("the tools „Auswahl“ and „Wand“ stand as symbols in the toolbar left of the middle, not in the topbar", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  const toolbar = screen.getByRole("toolbar", { name: "Werkzeuge" });
  expect(within(screen.getByRole("main")).getByRole("toolbar", { name: "Werkzeuge" })).toBe(toolbar);
  const selection = await within(toolbar).findByRole("button", { name: "Auswahl" });
  const wall = within(toolbar).getByRole("button", { name: "Wand" });
  expect(selection).toHaveAttribute("title", "Auswahl (Q)");
  expect(wall).toHaveAttribute("title", "Wand (W)");
  // A symbol, not the label as text.
  expect(wall).not.toHaveTextContent("Wand");
  expect(wall.querySelector("svg")).not.toBeNull();
  expect(selection).toHaveAttribute("aria-pressed", "true");
  expect(wall).toHaveAttribute("aria-pressed", "false");
  const topbar = screen.getByRole("banner");
  expect(within(topbar).queryByRole("button", { name: "Wand" })).not.toBeInTheDocument();
  expect(within(topbar).queryByRole("button", { name: "Auswahl" })).not.toBeInTheDocument();
  // Commands stay in the topbar.
  expect(within(topbar).getByRole("button", { name: "Rückgängig" })).toBeInTheDocument();

  fireEvent.click(wall);
  expect(wall).toHaveAttribute("aria-pressed", "true");
  expect(selection).toHaveAttribute("aria-pressed", "false");

  // A second click on „Wand“ leads back to „Auswahl“.
  fireEvent.click(wall);
  expect(wall).toHaveAttribute("aria-pressed", "false");
  expect(selection).toHaveAttribute("aria-pressed", "true");
});

/**
 * Offers a tool without a symbol and two commands, one of them with a menu, as a later
 * tool of M5 would; it shows none of them itself, the shell places them.
 */
function TestTools({ onTool, onEntry }: { onTool: () => void; onEntry?: () => void }) {
  useAction({ id: "test-tool", label: "Decke", title: "Decke (D)", group: "tool", pressed: true, run: onTool });
  useAction({ id: "test-command", label: "Prüfen", run: () => {} });
  useAction({
    id: "test-menu",
    label: "Zurück",
    title: "Zurück (Strg+Z)",
    run: () => {},
    menu: [{ id: "entry", label: "Erster Schritt", run: onEntry ?? (() => {}) }],
  });
  return <span>Werkzeuge der Probe</span>;
}

test("the shell shows the other actions in the topbar, one with a menu with its fold-out list beside it", () => {
  const onEntry = vi.fn();
  render(
    <Shell
      registrations={[
        { id: "tools", title: "Werkzeuge", place: "center", component: <TestTools onTool={() => {}} onEntry={onEntry} /> },
      ]}
    />,
  );

  const topbar = screen.getByRole("banner");
  expect(within(topbar).getByRole("button", { name: "Prüfen" })).toBeInTheDocument();
  expect(within(topbar).getByRole("button", { name: "Zurück" })).toHaveAttribute("title", "Zurück (Strg+Z)");
  expect(within(topbar).queryByRole("button", { name: "Decke" })).not.toBeInTheDocument();

  fireEvent.click(within(topbar).getByRole("button", { name: "Zurück-Verlauf" }));
  fireEvent.click(within(within(topbar).getByRole("menu", { name: "Zurück-Verlauf" })).getByRole("menuitem"));
  expect(onEntry).toHaveBeenCalledOnce();
});

test("the toolbar shows every action of the group „tool“; one without a symbol shows its label", () => {
  const onTool = vi.fn();
  render(
    <Shell
      registrations={[{ id: "tools", title: "Werkzeuge", place: "topbar", component: <TestTools onTool={onTool} /> }]}
    />,
  );

  const toolbar = screen.getByRole("toolbar", { name: "Werkzeuge" });
  const tool = within(toolbar).getByRole("button", { name: "Decke" });
  expect(tool).toHaveTextContent("Decke");
  expect(tool).toHaveAttribute("title", "Decke (D)");
  expect(tool).toHaveAttribute("aria-pressed", "true");
  expect(within(toolbar).queryByRole("button", { name: "Prüfen" })).not.toBeInTheDocument();

  fireEvent.click(tool);
  expect(onTool).toHaveBeenCalledOnce();
});

function tabAt(name: string): Registration {
  return { id: name, title: `Grundriss ${name}`, place: "center", component: <TestPanel name={name} /> };
}

/** The titles of the tabs, in their order. */
function tabTitles(): string[] {
  return screen.queryAllByRole("tab").map((tab) => tab.textContent ?? "");
}

test("the × of the active tab closes it and the tab to its right becomes active; only the active tab is mounted", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss OG" }));

  fireEvent.click(screen.getByRole("button", { name: "Grundriss OG schließen" }));

  expect(tabTitles()).toEqual(["Grundriss EG", "Grundriss DG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss DG");
  expect(screen.getByRole("tabpanel", { name: "Grundriss DG" })).toHaveTextContent("DG: 0");
  expect(screen.queryByRole("button", { name: /^(EG|OG): / })).not.toBeInTheDocument();
});

test("closing the active tab at the right end makes the tab to its left active; without open tabs the middle says so", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG")]} />);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss OG" }));

  fireEvent.click(screen.getByRole("button", { name: "Grundriss OG schließen" }));

  expect(tabTitles()).toEqual(["Grundriss EG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss EG");

  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));

  expect(tabTitles()).toEqual([]);
  expect(within(screen.getByRole("main")).getByText("Keine View geöffnet.")).toBeInTheDocument();
});

test("closing a tab that is not active keeps the active one", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss DG" }));

  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));

  expect(tabTitles()).toEqual(["Grundriss OG", "Grundriss DG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss DG");
});

/** A test component that opens the tab `id` through the layout contract. */
function TabOpener({ id }: { id: string }) {
  const { openTab } = useLayoutContract();
  return (
    <button type="button" onClick={() => openTab(id)}>
      {`${id} öffnen`}
    </button>
  );
}

test("openTab opens a closed tab again, at its place, and makes it active", () => {
  render(
    <Shell
      registrations={[
        { id: "opener", title: "Öffner", place: "left", component: <TabOpener id="EG" /> },
        tabAt("EG"),
        tabAt("OG"),
      ]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));
  expect(tabTitles()).toEqual(["Grundriss OG"]);

  fireEvent.click(screen.getByRole("button", { name: "EG öffnen" }));

  expect(tabTitles()).toEqual(["Grundriss EG", "Grundriss OG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss EG");
  expect(screen.getByRole("tabpanel", { name: "Grundriss EG" })).toHaveTextContent("EG: 0");
});

test("a new registration comes as an open tab although others are closed; one that goes is gone, closed or not, and comes back open", () => {
  const { rerender } = render(<Shell registrations={[tabAt("EG"), tabAt("OG")]} />);
  fireEvent.click(screen.getByRole("button", { name: "Grundriss OG schließen" }));

  rerender(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);

  expect(tabTitles()).toEqual(["Grundriss EG", "Grundriss DG"]);

  rerender(<Shell registrations={[tabAt("DG")]} />);

  expect(tabTitles()).toEqual(["Grundriss DG"]);

  rerender(<Shell registrations={[tabAt("OG"), tabAt("DG")]} />);

  expect(tabTitles()).toEqual(["Grundriss OG", "Grundriss DG"]);
});
