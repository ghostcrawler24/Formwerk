import { act, fireEvent, render, screen } from "@testing-library/react";
import { StrictMode } from "react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, type MockBackendState } from "../src/backend/MockBackendClient";
import { chooseFromMenu } from "./shellButtons";

/** A backend with one recently used project, „Musterhaus“, and the update source `update`. */
function backendWith(update?: MockBackendState["update"]) {
  const folder = "C:\\Projekte\\Musterhaus";
  const backend = new MockBackendClient({
    recentProjects: [{ folder, name: "Musterhaus", lastOpened: "2026-12-28T09:30:00Z" }],
    folders: { [folder]: { project: mockProject(folder, "Musterhaus") } },
    update,
  });
  return { backend, check: vi.spyOn(backend, "checkForUpdate") };
}

const newVersion = { available: { version: "0.1.1", notes: null } };
const notice = "Neue Version verfügbar: 0.1.1";

/** Lets the answer of the check arrive, so that „nothing is shown“ means something. */
async function checked(check: ReturnType<typeof backendWith>["check"]) {
  await act(async () => {
    await check.mock.results[0]?.value;
  });
}

async function openProject() {
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("heading", { name: "Musterhaus" });
}

async function closeProject() {
  await chooseFromMenu("Projekt", "Projekt schließen");
  await screen.findByRole("heading", { name: "Zuletzt verwendet" });
}

test("a new version shows the bar on the start screen and in the open project, asked once", async () => {
  const { backend, check } = backendWith(newVersion);
  // StrictMode runs effects twice, like `npm run dev`.
  render(
    <StrictMode>
      <App backend={backend} />
    </StrictMode>,
  );

  expect(await screen.findByText(notice)).toBeInTheDocument();
  await openProject();
  expect(screen.getByText(notice)).toBeInTheDocument();
  await closeProject();
  expect(screen.getByText(notice)).toBeInTheDocument();
  expect(check).toHaveBeenCalledTimes(1);
});

test("without a new version there is no bar", async () => {
  const { backend, check } = backendWith();
  render(<App backend={backend} />);

  await checked(check);

  expect(check).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("region", { name: "Update" })).not.toBeInTheDocument();
});

test("a check that fails at start stays silent", async () => {
  const { backend, check } = backendWith({ error: "Keine Verbindung zum Update-Server." });
  render(<App backend={backend} />);

  await checked(check);

  expect(check).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("region", { name: "Update" })).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("„Später“ hides the bar for this run, on the start screen and in a project", async () => {
  const { backend } = backendWith(newVersion);
  render(<App backend={backend} />);
  await screen.findByText(notice);

  fireEvent.click(screen.getByRole("button", { name: "Später" }));

  expect(screen.queryByText(notice)).not.toBeInTheDocument();
  await openProject();
  expect(screen.queryByText(notice)).not.toBeInTheDocument();
  await closeProject();
  expect(screen.queryByText(notice)).not.toBeInTheDocument();
});

test("„Später“ in the open project also hides the bar on the start screen", async () => {
  const { backend } = backendWith(newVersion);
  render(<App backend={backend} />);
  await openProject();

  fireEvent.click(await screen.findByRole("button", { name: "Später" }));
  await closeProject();

  expect(screen.queryByText(notice)).not.toBeInTheDocument();
});

test("the start does not wait for the check", async () => {
  const { backend, check } = backendWith();
  check.mockReturnValue(new Promise(() => {}));
  render(<App backend={backend} />);

  await openProject();

  expect(screen.queryByRole("region", { name: "Update" })).not.toBeInTheDocument();
});

/** *Installieren und neu starten* in the bar of a new version (#530). */
async function installFromTheBar() {
  fireEvent.click(await screen.findByRole("button", { name: "Installieren und neu starten" }));
}

test("„Installieren und neu starten“ installs and says that the update is loading", async () => {
  const { backend } = backendWith(newVersion);
  const install = vi.spyOn(backend, "installUpdate").mockReturnValue(new Promise(() => {}));
  render(<App backend={backend} />);

  await installFromTheBar();

  expect(install).toHaveBeenCalledTimes(1);
  expect(screen.getByRole("status")).toHaveTextContent("Update wird geladen…");
  expect(screen.getByRole("button", { name: "Installieren und neu starten" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Später" })).toBeDisabled();
  // The bar of the open project says the same.
  await openProject();
  expect(screen.getByText("Update wird geladen…")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Installieren und neu starten" })).toBeDisabled();
});

test("until the restart the bar keeps saying that the update is loading", async () => {
  const { backend } = backendWith(newVersion);
  const install = vi.spyOn(backend, "installUpdate");
  render(<App backend={backend} />);

  await installFromTheBar();
  await act(async () => {
    await install.mock.results[0]?.value;
  });

  expect(screen.getByText("Update wird geladen…")).toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test.each([
  "Das Update ist nicht von Formwerk signiert und wurde nicht installiert.",
  "Das Update konnte nicht installiert werden: Zugriff verweigert",
])("a failed installing says „%s“ and the bar stays usable", async (message) => {
  const { backend } = backendWith({ ...newVersion, installError: message });
  const install = vi.spyOn(backend, "installUpdate");
  render(<App backend={backend} />);

  await installFromTheBar();

  expect(await screen.findByRole("alert")).toHaveTextContent(message);
  expect(screen.getByText(notice)).toBeInTheDocument();
  expect(screen.queryByText("Update wird geladen…")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Später" })).toBeEnabled();
  await installFromTheBar();
  expect(install).toHaveBeenCalledTimes(2);
  await screen.findByRole("alert");
});
