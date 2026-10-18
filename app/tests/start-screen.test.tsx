import { render, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient } from "../src/backend/MockBackendClient";

test("the start screen lists the recently used projects from the backend in its order, with name and folder", async () => {
  const backend = new MockBackendClient({
    recentProjects: [
      { folder: "C:\\Projekte\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
      { folder: "C:\\Projekte\\Garage", name: "Garage", lastOpened: "2026-10-17T16:05:00Z" },
      { folder: "D:\\Archiv\\Musterhaus", name: "Musterhaus", lastOpened: "2026-10-12T08:00:00Z" },
    ],
  });

  render(<App backend={backend} />);

  const list = await screen.findByRole("list", { name: "Zuletzt verwendet" });
  const entries = within(list).getAllByRole("listitem");
  expect(entries).toHaveLength(3);
  const expected = [
    ["Musterhaus", "C:\\Projekte\\Musterhaus"],
    ["Garage", "C:\\Projekte\\Garage"],
    ["Musterhaus", "D:\\Archiv\\Musterhaus"],
  ];
  expected.forEach(([name, folder], index) => {
    expect(within(entries[index]).getByText(name)).toBeInTheDocument();
    expect(within(entries[index]).getByText(folder)).toBeInTheDocument();
  });
});

test("the start screen shows a hint instead of the list when no project was used yet", async () => {
  render(<App backend={new MockBackendClient({ recentProjects: [] })} />);

  expect(await screen.findByText("Noch keine Projekte verwendet.")).toBeInTheDocument();
  expect(screen.queryByRole("list", { name: "Zuletzt verwendet" })).not.toBeInTheDocument();
});
