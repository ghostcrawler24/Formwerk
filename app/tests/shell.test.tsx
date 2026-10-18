import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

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
  expect(screen.getByRole("complementary", { name: "Linkes Panel" })).toBeInTheDocument();
  expect(screen.getByRole("main")).toBeInTheDocument();
  expect(screen.getByRole("complementary", { name: "Rechtes Panel" })).toBeInTheDocument();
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
