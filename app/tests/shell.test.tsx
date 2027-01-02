import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { StrictMode, useState } from "react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import {
  useAction,
  useActions,
  useLayoutContract,
  useTabLifetime,
  type Place,
  type Registration,
} from "../src/layout/contract";
import { Shell } from "../src/layout/Shell";
import {
  chooseFromMenu,
  findToolButton,
  showLeftPanels,
  showOtherPanels,
  toolButton,
} from "./shellButtons";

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
  await showOtherPanels();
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
  await screen.findByRole("banner");

  await chooseFromMenu("Projekt", "Projekt schließen");

  expect(await screen.findByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
  expect(closeProject).toHaveBeenCalledExactlyOnceWith();
  expect(screen.queryByRole("banner")).not.toBeInTheDocument();
  expect(await screen.findByRole("button", { name: /Musterhaus/ })).toBeInTheDocument();
});

test("the left panel of the open project holds the panel „Ebenen“ (#174), so its toggle is no longer greyed out", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");

  const left = await screen.findByRole("complementary", { name: "Linkes Panel" });
  // Behind the tab „Git“, which comes first (#357).
  await showLeftPanels();
  expect(within(left).getByRole("heading", { name: "Ebenen" })).toBeInTheDocument();
  expect(within(topbar).getByRole("button", { name: "Linkes Panel" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(within(topbar).getByRole("button", { name: "Rechtes Panel" })).toBeEnabled();
});

test("the toggle at the top right hides the panel „Prüfung“ and shows it again", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");
  await showOtherPanels();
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

test("the infobox shows only with fields (#430): a surface of its own at the end of the topbar, after the panel toggles, with „Wand“ on, and empty, so without room (see `Infobox.css`), with „Auswahl“ and nothing selected", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const topbar = await screen.findByRole("banner");
  const infobox = within(topbar).getByRole("group", { name: "Infobox" });
  const rightToggle = within(topbar).getByRole("button", { name: "Rechtes Panel" });
  expect(infobox).toHaveClass("infobox", "shell-surface");
  expect(topbar.lastElementChild).toBe(infobox);
  expect(rightToggle.compareDocumentPosition(infobox) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  // „Auswahl“ on, nothing selected: no fields; the Auswahlmethode is a button in the row of
  // the commands.
  expect(
    await within(topbar).findByRole("button", { name: "Auswahlmethode: berührt" }),
  ).toBeInTheDocument();
  expect(infobox).toBeEmptyDOMElement();

  // „Wand“ fills it in the same place.
  fireEvent.click(await findToolButton("Wand"));
  expect(await within(infobox).findByRole("textbox", { name: "Höhe" })).toBeInTheDocument();
  expect(within(topbar).getByRole("group", { name: "Infobox" })).toBe(infobox);

  // Back at „Auswahl“, and in the 3D view, which offers no field, it is empty again.
  fireEvent.click(toolButton("Auswahl"));
  await waitFor(() => expect(infobox).toBeEmptyDOMElement());
  fireEvent.click(within(topbar).getByRole("button", { name: "3D" }));
  await waitFor(() => expect(infobox).toBeEmptyDOMElement());
  expect(topbar.lastElementChild).toBe(infobox);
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

test("the tools „Auswahl“, „Wand“ and „Messen“ stand as symbols in the toolbar left of the middle, not in the topbar", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  const toolbar = await screen.findByRole("toolbar", { name: "Werkzeuge" });
  expect(within(screen.getByRole("main")).getByRole("toolbar", { name: "Werkzeuge" })).toBe(toolbar);
  expect(toolbar).toHaveAttribute("aria-orientation", "vertical");
  const selection = await findToolButton("Auswahl");
  const wall = toolButton("Wand");
  const measure = toolButton("Messen");
  expect(selection).toHaveAttribute("title", "Auswahl (Q)");
  expect(wall).toHaveAttribute("title", "Wand (W)");
  expect(measure).toHaveAttribute("title", "Messen (M)");
  for (const tool of [selection, wall, measure]) {
    // A symbol, not the label as text.
    expect(tool.textContent).toBe("");
    expect(tool.querySelector("svg")).not.toBeNull();
  }
  expect(selection).toHaveAttribute("aria-pressed", "true");
  expect(wall).toHaveAttribute("aria-pressed", "false");
  const topbar = screen.getByRole("banner");
  for (const name of ["Auswahl", "Wand", "Messen"]) {
    expect(within(topbar).queryByRole("button", { name })).not.toBeInTheDocument();
  }
  // Commands and menus stay in the topbar.
  expect(within(topbar).getByRole("button", { name: "Rückgängig" })).toBeInTheDocument();
  expect(within(topbar).getByRole("button", { name: "Projekt" })).toHaveAttribute("aria-haspopup", "menu");

  fireEvent.click(wall);
  expect(wall).toHaveAttribute("aria-pressed", "true");
  expect(selection).toHaveAttribute("aria-pressed", "false");

  // A second click on „Wand“ leads back to „Auswahl“.
  fireEvent.click(wall);
  expect(wall).toHaveAttribute("aria-pressed", "false");
  expect(selection).toHaveAttribute("aria-pressed", "true");

  // Q, W and Escape work as before.
  fireEvent.keyDown(document.body, { key: "w" });
  expect(wall).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "q" });
  expect(selection).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "w" });
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(selection).toHaveAttribute("aria-pressed", "true");
  expect(wall).toHaveAttribute("aria-pressed", "false");
});

test("the input aids stand as symbols in the snap palette below the tools, not in the topbar", async () => {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Auswahl");

  const palette = screen.getByRole("toolbar", { name: "Fang-Palette" });
  expect(within(screen.getByRole("main")).getByRole("toolbar", { name: "Fang-Palette" })).toBe(palette);
  expect(palette).toHaveAttribute("aria-orientation", "vertical");
  // Below the tools, in the same column.
  const tools = screen.getByRole("toolbar", { name: "Werkzeuge" });
  expect(tools.compareDocumentPosition(palette) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  const names = [
    "Fang",
    "Raster",
    "Rasterfang",
    "Sonderfang",
    "Benutzerursprung setzen",
    "Benutzerursprung zurücksetzen",
  ];
  expect(within(palette).getAllByRole("button").map((button) => button.getAttribute("aria-label"))).toEqual(
    names,
  );
  const topbar = screen.getByRole("banner");
  for (const name of names) {
    const button = within(palette).getByRole("button", { name });
    // A symbol, not the label as text.
    expect(button.textContent).toBe("");
    expect(button.querySelector("svg")).not.toBeNull();
    expect(within(topbar).queryByRole("button", { name })).not.toBeInTheDocument();
    expect(within(tools).queryByRole("button", { name })).not.toBeInTheDocument();
  }

  const snapping = within(palette).getByRole("button", { name: "Fang" });
  expect(snapping).toHaveAttribute("aria-pressed", "true");
  expect(snapping.getAttribute("title")).toMatch(/^Punktfang:/);
  fireEvent.click(snapping);
  expect(snapping).toHaveAttribute("aria-pressed", "false");
  expect(within(palette).getByRole("button", { name: "Raster" })).toHaveAttribute(
    "title",
    "Raster: Konstruktionsraster im Grundriss zeigen",
  );
  expect(within(palette).getByRole("button", { name: "Sonderfang" })).toHaveAttribute("aria-pressed", "false");
  expect(within(palette).getByRole("button", { name: "Benutzerursprung zurücksetzen" })).toBeDisabled();
  const setOrigin = within(palette).getByRole("button", { name: "Benutzerursprung setzen" });
  fireEvent.click(setOrigin);
  expect(setOrigin).toHaveAttribute("aria-pressed", "true");
  // Escape leaves it, as in M3.2.
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(setOrigin).toHaveAttribute("aria-pressed", "false");
});

/**
 * Offers a tool without a symbol, a tool with a double click, a command and an entry of
 * the menu „Projekt“, as later components would.
 */
function TestActions({
  onTool,
  onDouble,
  onCommand,
}: {
  onTool: () => void;
  onDouble: () => void;
  onCommand: () => void;
}) {
  useAction({
    id: "test-tool",
    label: "Decke",
    title: "Decke (D)",
    icon: "wall",
    group: "tool",
    pressed: true,
    run: onTool,
  });
  useAction({ id: "test-double", label: "Stütze", icon: "wall", group: "tool", run: () => {}, doubleRun: onDouble });
  useAction({ id: "test-command", label: "Prüfen", icon: "wall", title: "Prüfen (P)", run: onCommand });
  useAction({ id: "test-entry", label: "Exportieren", menu: "project", run: () => {} });
  return <span>{useActions().length} Aktionen</span>;
}

test("the shell places the actions: tools in the toolbar (a symbol, no text), commands and menus in the topbar", () => {
  const onTool = vi.fn();
  const onDouble = vi.fn();
  const onCommand = vi.fn();
  render(
    <Shell
      registrations={[
        {
          id: "actions",
          title: "Aktionen",
          place: "left",
          component: <TestActions onTool={onTool} onDouble={onDouble} onCommand={onCommand} />,
        },
      ]}
    />,
  );

  const toolbar = screen.getByRole("toolbar", { name: "Werkzeuge" });
  const tool = within(toolbar).getByRole("button", { name: "Decke" });
  expect(tool).toHaveTextContent("");
  expect(tool).toHaveAttribute("title", "Decke (D)");
  expect(tool).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(tool);
  expect(onTool).toHaveBeenCalledOnce();
  fireEvent.doubleClick(within(toolbar).getByRole("button", { name: "Stütze" }));
  expect(onDouble).toHaveBeenCalledOnce();
  expect(within(toolbar).queryByRole("button", { name: "Prüfen" })).not.toBeInTheDocument();

  const topbar = screen.getByRole("banner");
  expect(within(topbar).queryByRole("button", { name: "Decke" })).not.toBeInTheDocument();
  const command = within(topbar).getByRole("button", { name: "Prüfen" });
  expect(command).toHaveAttribute("title", "Prüfen (P)");
  fireEvent.click(command);
  expect(onCommand).toHaveBeenCalledOnce();
  fireEvent.click(within(topbar).getByRole("button", { name: "Projekt" }));
  const menu = screen.getByRole("menu", { name: "Projekt" });
  expect(within(menu).getByRole("menuitem", { name: "Exportieren" })).toBeInTheDocument();
});

test("without tools there is no toolbar", () => {
  render(<Shell registrations={[testPanelAt("left", "Panel A")]} />);

  expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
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

test("a tab with an accent shows a mark of its colour before its title, which stays its name (#385)", () => {
  render(
    <Shell
      registrations={[tabAt("EG"), { ...tabAt("EG · variante"), id: "EG:variante", accent: "#00897b" }]}
    />,
  );

  const marked = screen.getByRole("tab", { name: "Grundriss EG · variante" });
  const mark = marked.querySelector<HTMLElement>(".shell-tab-accent");
  expect(mark?.style.getPropertyValue("--tab-accent")).toBe("#00897b");
  expect(marked).toHaveTextContent("Grundriss EG · variante");
  expect(screen.getByRole("tab", { name: "Grundriss EG" }).querySelector(".shell-tab-accent")).toBeNull();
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

function closedViewsButton(): HTMLElement {
  return screen.getByRole("button", { name: "Geschlossene Views" });
}

test("„Geschlossene Views“ is greyed out while no tab is closed", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG")]} />);

  expect(closedViewsButton()).toBeDisabled();
});

test("„Geschlossene Views“ lists the closed tabs in the order of their registration; an entry opens the tab and makes it active", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);
  fireEvent.click(screen.getByRole("button", { name: "Grundriss DG schließen" }));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));

  fireEvent.click(closedViewsButton());
  const entries = within(screen.getByRole("menu", { name: "Geschlossene Views" })).getAllByRole("menuitem");
  expect(entries.map((entry) => entry.textContent)).toEqual(["Grundriss EG", "Grundriss DG"]);

  fireEvent.click(entries[1]);

  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(tabTitles()).toEqual(["Grundriss OG", "Grundriss DG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss DG");
  expect(closedViewsButton()).toBeEnabled();
});

test("with no open tab the list stands under „Keine View geöffnet.“", () => {
  render(<Shell registrations={[tabAt("EG")]} />);
  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));
  const main = within(screen.getByRole("main"));
  expect(main.getByText("Keine View geöffnet.")).toBeInTheDocument();

  // The entries stand there themselves, without the menu (US 43).
  const list = main.getByRole("list", { name: "Geschlossene Views" });
  expect(within(list).getAllByRole("button").map((entry) => entry.textContent)).toEqual([
    "Grundriss EG",
  ]);
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  fireEvent.click(within(list).getByRole("button", { name: "Grundriss EG" }));

  expect(tabTitles()).toEqual(["Grundriss EG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss EG");
});

test("the list of closed views is operated with arrow keys, Enter and Escape, which gives the focus back to its button", () => {
  render(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);
  fireEvent.click(screen.getByRole("button", { name: "Grundriss EG schließen" }));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss OG schließen" }));

  fireEvent.click(closedViewsButton());
  const menu = screen.getByRole("menu", { name: "Geschlossene Views" });
  const [first, second] = within(menu).getAllByRole("menuitem");
  expect(first).toHaveFocus();
  fireEvent.keyDown(first, { key: "ArrowDown" });
  expect(second).toHaveFocus();

  fireEvent.keyDown(second, { key: "Escape" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(closedViewsButton()).toHaveFocus();

  fireEvent.click(closedViewsButton());
  const [again, next] = within(screen.getByRole("menu")).getAllByRole("menuitem");
  fireEvent.keyDown(again, { key: "ArrowDown" });
  expect(next).toHaveFocus();
  // Enter on the focused entry is the browser's click on a button.
  fireEvent.click(next);

  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss OG");
});

test("tabs that get another id stay active or closed (#579)", () => {
  const renamed = (name: string): Registration => ({
    ...tabAt(name),
    id: `view-${name}`,
    formerIds: [tabAt(name).id],
  });
  const view = render(<Shell registrations={[tabAt("EG"), tabAt("OG"), tabAt("DG")]} />);
  fireEvent.click(screen.getByRole("tab", { name: "Grundriss OG" }));
  fireEvent.click(screen.getByRole("button", { name: "Grundriss DG schließen" }));

  view.rerender(<Shell registrations={[renamed("EG"), renamed("OG"), renamed("DG")]} />);

  expect(tabTitles()).toEqual(["Grundriss EG", "Grundriss OG"]);
  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("Grundriss OG");
});

test("a tab whose old id another tab gets stays active with its component, and once only (#579)", () => {
  const plan = (id: string, title: string, formerIds: string[] = []): Registration => ({
    id,
    title,
    formerIds,
    place: "center",
    component: <input aria-label={title} />,
  });
  const view = render(<Shell registrations={[plan("view-001", "EG"), plan("view-002", "OG")]} />);
  fireEvent.click(screen.getByRole("tab", { name: "OG" }));
  const component = screen.getByRole("textbox", { name: "OG" });

  const moved = [
    plan("view-001", "EG"),
    plan("view-002", "Dach"),
    plan("view-003", "OG", ["view-002"]),
  ];
  view.rerender(<Shell registrations={moved} />);

  expect(screen.getByRole("tab", { selected: true })).toHaveTextContent("OG");
  expect(screen.getByRole("textbox", { name: "OG" })).toBe(component);

  // The other tab is one of its own from then on, also when it goes.
  fireEvent.click(screen.getByRole("tab", { name: "Dach" }));
  expect(screen.getByRole("textbox", { name: "Dach" })).not.toBe(component);
  fireEvent.click(screen.getByRole("button", { name: "Dach schließen" }));
  view.rerender(<Shell registrations={[moved[0], moved[2]]} />);

  expect(tabTitles()).toEqual(["EG", "OG"]);
});

/** Registers tabs that note, by title, the lifetime they last got (#665). */
function lifetimeTabs() {
  const lifetimes = new Map<string, AbortSignal | null>();
  function Noting({ title }: { title: string }) {
    lifetimes.set(title, useTabLifetime());
    return <p>{title}</p>;
  }
  const tab = (id: string, title: string, formerIds: string[] = []): Registration => ({
    id,
    title,
    formerIds,
    place: "center",
    component: <Noting title={title} />,
  });
  return { tab, lifetimeOf: (title: string) => lifetimes.get(title)! };
}

const bringToFront = (title: string) => fireEvent.click(screen.getByRole("tab", { name: title }));

test("the lifetime of a tab lasts while another one is in front, and ends with its × or its registration (#665)", () => {
  const { tab, lifetimeOf } = lifetimeTabs();
  const [ground, upper, attic] = [tab("a", "EG"), tab("b", "OG"), tab("c", "DG")];
  const view = render(<Shell registrations={[ground, upper, attic]} />);
  const first = lifetimeOf("EG");
  bringToFront("OG");
  bringToFront("DG");
  expect(first.aborted).toBe(false);
  expect(lifetimeOf("OG")).not.toBe(first);
  bringToFront("EG");
  expect(lifetimeOf("EG")).toBe(first);

  const second = lifetimeOf("OG");
  fireEvent.click(screen.getByRole("button", { name: "OG schließen" }));
  expect(second.aborted).toBe(true);
  // Closed while it is shown, and gone with its registration.
  fireEvent.click(screen.getByRole("button", { name: "EG schließen" }));
  expect(first.aborted).toBe(true);
  const third = lifetimeOf("DG");
  expect(third.aborted).toBe(false);
  view.rerender(<Shell registrations={[upper]} />);
  expect(third.aborted).toBe(true);
});

test("a tab that gets another id keeps its lifetime, the tab with its old id gets a new one (#665)", () => {
  const { tab, lifetimeOf } = lifetimeTabs();
  const view = render(<Shell registrations={[tab("view-001", "EG"), tab("view-002", "OG")]} />);
  const ground = lifetimeOf("EG");
  bringToFront("OG");
  const upper = lifetimeOf("OG");

  view.rerender(
    <Shell
      registrations={[
        tab("view-001", "EG"),
        tab("view-002", "Dach"),
        tab("view-003", "OG", ["view-002"]),
      ]}
    />,
  );

  expect(lifetimeOf("OG")).toBe(upper);
  bringToFront("Dach");
  expect(lifetimeOf("Dach")).not.toBe(upper);
  bringToFront("EG");
  expect(lifetimeOf("EG")).toBe(ground);
  expect([upper, ground, lifetimeOf("Dach")].map(({ aborted }) => aborted)).toEqual([
    false,
    false,
    false,
  ]);
});

test("the lifetimes end with the shell, also in StrictMode, which starts it twice (#665)", () => {
  const { tab, lifetimeOf } = lifetimeTabs();
  const view = render(
    <StrictMode>
      <Shell registrations={[tab("a", "EG"), tab("b", "OG")]} />
    </StrictMode>,
  );
  const first = lifetimeOf("EG");
  expect(first.aborted).toBe(false);
  bringToFront("OG");
  bringToFront("EG");
  expect(lifetimeOf("EG")).toBe(first);

  view.unmount();
  expect(first.aborted).toBe(true);
});
