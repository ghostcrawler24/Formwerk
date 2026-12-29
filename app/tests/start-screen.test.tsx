import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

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

test("„Neues Projekt“ creates the project in the folder picked in the dialog and then shows its name", async () => {
  const backend = new MockBackendClient({
    folders: { "C:\\Projekte\\Musterhaus": { files: [] } },
    folderDialog: () => "C:\\Projekte\\Musterhaus",
  });
  const createProject = vi.spyOn(backend, "createProject");
  render(<App backend={backend} />);

  fireEvent.click(screen.getByRole("button", { name: "Neues Projekt" }));

  expect(await screen.findByRole("heading", { name: "Musterhaus" })).toBeInTheDocument();
  expect(createProject).toHaveBeenCalledExactlyOnceWith("C:\\Projekte\\Musterhaus");
  expect(screen.queryByRole("button", { name: "Neues Projekt" })).not.toBeInTheDocument();
});

test("a cancelled folder dialog creates and opens nothing and shows no message", async () => {
  // Without a folder dialog the mock cancels every dialog.
  const backend = new MockBackendClient();
  const pickFolder = vi.spyOn(backend, "pickFolder");
  const createProject = vi.spyOn(backend, "createProject");
  const openProject = vi.spyOn(backend, "openProject");
  render(<App backend={backend} />);

  for (const name of ["Neues Projekt", "Projekt öffnen"]) {
    const button = screen.getByRole("button", { name });
    fireEvent.click(button);
    await waitFor(() => expect(button).toBeEnabled());
  }

  expect(pickFolder).toHaveBeenCalledTimes(2);
  expect(createProject).not.toHaveBeenCalled();
  expect(openProject).not.toHaveBeenCalled();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
});

test("„Neues Projekt“ in a folder that is not empty shows the message of the core, and the start screen stays", async () => {
  const backend = new MockBackendClient({
    folders: { "C:\\Projekte\\Notizen": { files: ["notizen.txt"] } },
    folderDialog: () => "C:\\Projekte\\Notizen",
  });
  render(<App backend={backend} />);

  fireEvent.click(screen.getByRole("button", { name: "Neues Projekt" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Der Ordner „C:\\Projekte\\Notizen“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner.",
  );
  expect(screen.getByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
});

test("„Projekt öffnen“ on a folder without project.json and storeys.json shows „kein Formwerk-Projekt“, and the start screen stays", async () => {
  const backend = new MockBackendClient({
    folders: { "C:\\Projekte\\Notizen": { files: ["notizen.txt"] } },
    folderDialog: () => "C:\\Projekte\\Notizen",
  });
  render(<App backend={backend} />);

  fireEvent.click(screen.getByRole("button", { name: "Projekt öffnen" }));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "„C:\\Projekte\\Notizen“ ist kein Formwerk-Projekt: project.json und storeys.json fehlen.",
  );
  expect(screen.getByRole("heading", { name: "Zuletzt verwendet" })).toBeInTheDocument();
});

test("„Projekt öffnen“ opens the project in the folder picked in the dialog and then shows its name", async () => {
  const backend = new MockBackendClient({
    folders: { "C:\\Projekte\\Garage": { project: mockProject("C:\\Projekte\\Garage", "Garage") } },
    folderDialog: () => "C:\\Projekte\\Garage",
  });
  const openProject = vi.spyOn(backend, "openProject");
  render(<App backend={backend} />);

  fireEvent.click(screen.getByRole("button", { name: "Projekt öffnen" }));

  expect(await screen.findByRole("heading", { name: "Garage" })).toBeInTheDocument();
  expect(openProject).toHaveBeenCalledExactlyOnceWith("C:\\Projekte\\Garage");
});

test("a click on a recently used project opens it and then shows its name", async () => {
  const backend = new MockBackendClient({
    recentProjects: [garageEntry, musterhausEntry],
    folders: {
      "C:\\Projekte\\Garage": { project: mockProject("C:\\Projekte\\Garage", "Garage") },
      "C:\\Projekte\\Musterhaus": { project: mockProject("C:\\Projekte\\Musterhaus", "Musterhaus") },
    },
  });
  const openProject = vi.spyOn(backend, "openProject");
  render(<App backend={backend} />);

  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));

  expect(await screen.findByRole("heading", { name: "Musterhaus" })).toBeInTheDocument();
  expect(openProject).toHaveBeenCalledExactlyOnceWith("C:\\Projekte\\Musterhaus");
});

test("a recently used project whose folder is gone shows a message and leaves the list", async () => {
  const backend = new MockBackendClient({
    recentProjects: [garageEntry, musterhausEntry],
    folders: {
      "C:\\Projekte\\Musterhaus": { project: mockProject("C:\\Projekte\\Musterhaus", "Musterhaus") },
    },
  });
  render(<App backend={backend} />);

  fireEvent.click(await screen.findByRole("button", { name: /Garage/ }));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Der Ordner „C:\\Projekte\\Garage“ existiert nicht.",
  );
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /Garage/ })).not.toBeInTheDocument(),
  );
  const list = screen.getByRole("list", { name: "Zuletzt verwendet" });
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  expect(within(list).getByText("C:\\Projekte\\Musterhaus")).toBeInTheDocument();
});

const garageEntry = {
  folder: "C:\\Projekte\\Garage",
  name: "Garage",
  lastOpened: "2026-10-18T09:30:00Z",
};

const musterhausEntry = {
  folder: "C:\\Projekte\\Musterhaus",
  name: "Musterhaus",
  lastOpened: "2026-10-17T16:05:00Z",
};

test("the start screen shows the version the backend reports", async () => {
  render(<App backend={new MockBackendClient()} />);

  // The fixed version of the mock; the app reports that of its crate.
  expect(await screen.findByText("Formwerk 0.0.0")).toBeInTheDocument();
});
