import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { StrictMode } from "react";
import { describe, expect, test, vi } from "vitest";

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

test("after a failed installing, „Später“ and a new search bring the bar back without the old error", async () => {
  const { backend, check } = backendWith({ ...newVersion, installError: "Zugriff verweigert" });
  render(<App backend={backend} />);
  await installFromTheBar();
  await screen.findByRole("alert");
  fireEvent.click(screen.getByRole("button", { name: "Später" }));
  check.mockResolvedValueOnce({ status: "ok", data: { version: "0.1.2", notes: null } });

  fireEvent.click(startButton());

  expect(await screen.findByText("Neue Version verfügbar: 0.1.2")).toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("a new search takes the error of a failed installing away", async () => {
  const { backend } = backendWith({ ...newVersion, installError: "Zugriff verweigert" });
  render(<App backend={backend} />);
  await installFromTheBar();
  await screen.findByRole("alert");

  fireEvent.click(startButton());

  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(await screen.findByText(notice)).toBeInTheDocument();
});

/** *Nach Updates suchen…* (#531): a button of the start screen and an entry of a menu. */
const checkLabel = "Nach Updates suchen…";

function startButton() {
  return screen.getByRole("button", { name: checkLabel });
}

/** Opens the menu „Einstellungen“ of the open project and returns the entry of the check. */
async function menuEntry() {
  fireEvent.click(await screen.findByRole("button", { name: "Einstellungen" }));
  const menu = screen.getByRole("menu", { name: "Einstellungen" });
  return within(menu).getByRole("menuitem", { name: checkLabel });
}

const places = [
  {
    place: "on the start screen",
    choose: async () => fireEvent.click(startButton()),
  },
  {
    place: "in the menu „Einstellungen“",
    choose: async () => {
      await openProject();
      await chooseFromMenu("Einstellungen", checkLabel);
    },
  },
];

describe.each(places)("„Nach Updates suchen…“ $place", ({ choose }) => {
  test("says that Formwerk is up to date, with its version", async () => {
    const { backend, check } = backendWith();
    render(<App backend={backend} />);
    await checked(check);

    await choose();

    expect(await screen.findByRole("alert")).toHaveTextContent("Formwerk ist aktuell (0.0.0).");
    expect(check).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("region", { name: "Update" })).not.toBeInTheDocument();
  });

  test("shows the bar for a new version", async () => {
    const { backend, check } = backendWith(newVersion);
    check.mockResolvedValueOnce({ status: "ok", data: null });
    render(<App backend={backend} />);
    await checked(check);

    await choose();

    expect(await screen.findByText(notice)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  test("shows the bar again after „Später“", async () => {
    const { backend } = backendWith(newVersion);
    render(<App backend={backend} />);
    await screen.findByText(notice);
    fireEvent.click(screen.getByRole("button", { name: "Später" }));

    await choose();

    expect(await screen.findByText(notice)).toBeInTheDocument();
  });

  test.each([
    "Keine Verbindung zum Update-Server.",
    "Die Update-Informationen sind ungültig und wurden nicht verwendet.",
    "Diese Version von Formwerk sucht nicht nach Updates.",
  ])("says why there is no answer: „%s“", async (message) => {
    const { backend, check } = backendWith({ error: message });
    render(<App backend={backend} />);
    await checked(check);

    await choose();

    expect(await screen.findByRole("alert")).toHaveTextContent(message);
    expect(screen.queryByRole("region", { name: "Update" })).not.toBeInTheDocument();
  });
});

test("while the check at start runs, „Nach Updates suchen…“ is disabled at both places", async () => {
  const { backend, check } = backendWith();
  check.mockReturnValue(new Promise(() => {}));
  render(<App backend={backend} />);

  expect(startButton()).toBeDisabled();
  await openProject();
  expect(await menuEntry()).toBeDisabled();
  expect(check).toHaveBeenCalledTimes(1);
});

test("while a check runs, no second one can be asked for at either place", async () => {
  const { backend, check } = backendWith();
  render(<App backend={backend} />);
  await checked(check);
  check.mockReturnValue(new Promise(() => {}));

  fireEvent.click(startButton());

  expect(startButton()).toBeDisabled();
  await openProject();
  expect(await menuEntry()).toBeDisabled();
  expect(check).toHaveBeenCalledTimes(2);
});

test("after an answer „Nach Updates suchen…“ can be asked again", async () => {
  const { backend, check } = backendWith();
  render(<App backend={backend} />);
  await checked(check);

  fireEvent.click(startButton());
  await screen.findByRole("alert");

  expect(startButton()).toBeEnabled();
});

test("while an update is installed, „Nach Updates suchen…“ is disabled at both places", async () => {
  const { backend } = backendWith(newVersion);
  vi.spyOn(backend, "installUpdate").mockReturnValue(new Promise(() => {}));
  render(<App backend={backend} />);

  await installFromTheBar();

  expect(startButton()).toBeDisabled();
  await openProject();
  expect(await menuEntry()).toBeDisabled();
});

test("a new version shows the bar while a project is still being opened (#614)", async () => {
  const { backend, check } = backendWith(newVersion);
  type Check = Awaited<ReturnType<typeof backend.checkForUpdate>>;
  let answer: (result: Check) => void = () => {};
  check.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  vi.spyOn(backend, "openProject").mockReturnValue(new Promise(() => {}));
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("progressbar");

  await act(async () => answer({ status: "ok", data: newVersion.available }));

  expect(screen.getByText(notice)).toBeInTheDocument();
  expect(screen.getByRole("progressbar")).toBeInTheDocument();
  // The lock of the opening does not hold for a search on demand either.
  fireEvent.click(startButton());
  await waitFor(() => expect(startButton()).toBeEnabled());
  expect(check).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});
