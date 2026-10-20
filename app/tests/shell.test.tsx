import { fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { Place, Registration } from "../src/layout/contract";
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
