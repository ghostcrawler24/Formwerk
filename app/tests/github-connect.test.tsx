import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { findBranchButton, gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

/*
 * Mit GitHub verbinden und aus der Liste klonen (#410): Angemeldet zeigt das Panel Git ohne
 * Remote den Abschnitt „Mit GitHub verbinden“: ein neues Repository unter dem Konto (Name =
 * Projektname, privat vorbelegt) oder ein bestehendes leeres aus der Liste. Ohne Anmeldung
 * steht dort „Mit GitHub anmelden“. Verbunden steht der Name des Repositorys als Link zur Seite
 * auf GitHub im Panel. „Von GitHub öffnen…“ listet die Repositorys des Kontos mit Suche. Das
 * Adressfeld „Mit Remote verbinden“ gibt es nur im Debug-Build (für Tests und den E2E-Test).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const RATHAUS = "C:\\Projekte\\Rathaus";
const TARGET = "C:\\Projekte\\Zweiter Rechner";

afterEach(() => {
  vi.restoreAllMocks();
});

function backendWith(github: MockGithubState, debugBuild = true): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project },
      [RATHAUS]: { project: mockProject(RATHAUS, "Rathaus") },
      [TARGET]: { files: [] },
    },
    folderDialog: () => TARGET,
    github,
    debugBuild,
  });
}

/** Opens Musterhaus from the start screen. */
async function open(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
}

/** The section „Mit GitHub verbinden“ of the panel Git. */
function githubSection(): Promise<HTMLElement> {
  return within(gitPanel()).findByRole("region", { name: "Mit GitHub verbinden" });
}

/** The repository `address` holds a commit of the project Rathaus, so it is not empty. */
async function pushRathausTo(backend: MockBackendClient, address: string): Promise<void> {
  await backend.openProject(RATHAUS);
  expect((await backend.connectRemote(address)).status).toBe("ok");
  expect((await backend.pushRemote()).status).toBe("ok");
  await backend.closeProject();
}

test("ohne Anmeldung zeigt das Panel Mit GitHub anmelden statt Mit GitHub verbinden", async () => {
  await open(backendWith({ answers: ["confirmed"], interval: 0 }));

  const signIn = await within(gitPanel()).findByRole("button", { name: "Mit GitHub anmelden" });
  expect(within(gitPanel()).queryByRole("region", { name: "Mit GitHub verbinden" })).toBeNull();
  fireEvent.click(signIn);

  expect(await screen.findByRole("dialog", { name: "Bei GitHub anmelden" })).toHaveTextContent(
    "Bestätige die Anmeldung im Browser.",
  );
  expect(await githubSection()).toBeInTheDocument();
  expect(within(gitPanel()).queryByRole("button", { name: "Mit GitHub anmelden" })).toBeNull();
});

test("ein neues Repository heißt wie das Projekt, ist privat, wird angelegt, verbunden und gepusht", async () => {
  const backend = backendWith({ signedIn: true });
  await open(backend);
  const section = await githubSection();
  expect(within(section).getByRole("textbox", { name: "Name" })).toHaveValue("Musterhaus");
  expect(within(section).getByRole("checkbox", { name: "Privat" })).toBeChecked();

  fireEvent.click(within(section).getByRole("button", { name: "Anlegen und verbinden" }));

  const link = await within(gitPanel()).findByRole("link", { name: "octocat/Musterhaus" });
  expect(within(gitPanel()).queryByRole("region", { name: "Mit GitHub verbinden" })).toBeNull();
  expect(await backend.githubRepositories()).toEqual({
    status: "ok",
    data: [
      {
        name: "octocat/Musterhaus",
        address: "https://github.com/octocat/Musterhaus.git",
        page: "https://github.com/octocat/Musterhaus",
        private: true,
      },
    ],
  });
  // Pushed: the branch is neither ahead nor behind its Upstream.
  await waitFor(async () =>
    expect(await findBranchButton()).toHaveAccessibleDescription("Branch wechseln oder anlegen"),
  );
  fireEvent.click(link);
  await waitFor(() =>
    expect(backend.openedGithubPages()).toEqual(["https://github.com/octocat/Musterhaus"]),
  );
});

test("ein Name, den das Konto schon hat, wird abgelehnt, und das Projekt bleibt ohne Remote", async () => {
  const backend = backendWith({
    signedIn: true,
    repositories: [{ name: "octocat/Musterhaus", private: false }],
  });
  await open(backend);
  const section = await githubSection();

  fireEvent.click(within(section).getByRole("button", { name: "Anlegen und verbinden" }));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Ein Repository „Musterhaus“ gibt es unter deinem Konto schon. Wähle einen anderen Namen.",
  );
  expect(await backend.remote()).toEqual({ status: "ok", data: null });
});

test("ein bestehendes leeres Repository aus der Liste geht, ein nicht leeres wird abgelehnt", async () => {
  const backend = backendWith({
    signedIn: true,
    repositories: [
      { name: "octocat/voll", private: true },
      { name: "octocat/leer", private: true },
    ],
  });
  await pushRathausTo(backend, "https://github.com/octocat/voll.git");
  await open(backend);
  const section = await githubSection();
  const list = within(section).getByRole("combobox", { name: "Repository" });
  await within(list).findByRole("option", { name: "octocat/voll" });

  fireEvent.change(list, { target: { value: "https://github.com/octocat/voll.git" } });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Das Repository ist nicht leer. Wähle ein leeres oder lege ein neues an.",
  );

  fireEvent.change(list, { target: { value: "https://github.com/octocat/leer.git" } });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));

  expect(await within(gitPanel()).findByRole("link", { name: "octocat/leer" })).toBeInTheDocument();
});

test("Von GitHub öffnen… listet die Repositorys des Kontos, die Suche filtert, ein Klick nimmt die Adresse", async () => {
  const backend = backendWith({
    signedIn: true,
    repositories: [
      { name: "octocat/rathaus", private: true },
      { name: "octocat/anbau", private: false },
    ],
  });
  await pushRathausTo(backend, "https://github.com/octocat/rathaus.git");
  await open(backend);
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Von GitHub öffnen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Von GitHub öffnen" });
  const repositories = await within(dialog).findByRole("list", { name: "Repositorys" });
  expect(
    (await within(repositories).findAllByRole("button")).map((button) => button.textContent),
  ).toEqual(["octocat/rathaus", "octocat/anbau"]);

  fireEvent.change(within(dialog).getByRole("searchbox", { name: "Repositorys durchsuchen" }), {
    target: { value: "RAT" },
  });

  expect(
    within(repositories)
      .getAllByRole("button")
      .map((button) => button.textContent),
  ).toEqual(["octocat/rathaus"]);
  fireEvent.click(within(repositories).getByRole("button", { name: "octocat/rathaus" }));
  expect(within(dialog).getByRole("textbox", { name: "Adresse" })).toHaveValue(
    "https://github.com/octocat/rathaus.git",
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Ordner wählen…" }));
  await waitFor(() => expect(within(dialog).getByRole("button", { name: "Öffnen" })).toBeEnabled());
  fireEvent.click(within(dialog).getByRole("button", { name: "Öffnen" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Von GitHub öffnen" })).toBeNull(),
  );
  expect(await within(gitPanel()).findByRole("link", { name: "octocat/rathaus" })).toBeInTheDocument();
});

test("im Release-Build gibt es ohne Remote nur Mit GitHub verbinden, kein Adressfeld", async () => {
  await open(backendWith({ signedIn: true }, false));

  expect(await githubSection()).toBeInTheDocument();
  expect(within(gitPanel()).queryByRole("region", { name: "Mit Remote verbinden" })).toBeNull();
  expect(within(gitPanel()).queryByRole("textbox", { name: "Adresse" })).toBeNull();
});

test("im Release-Build zeigt das Panel abgemeldet nur Mit GitHub anmelden", async () => {
  await open(backendWith({}, false));

  expect(
    await within(gitPanel()).findByRole("button", { name: "Mit GitHub anmelden" }),
  ).toBeInTheDocument();
  expect(within(gitPanel()).queryByRole("region", { name: "Mit Remote verbinden" })).toBeNull();
});

test("im Debug-Build steht unter Mit GitHub verbinden das Adressfeld Mit Remote verbinden", async () => {
  await open(backendWith({ signedIn: true }));

  expect(await githubSection()).toBeInTheDocument();
  expect(
    await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" }),
  ).toBeInTheDocument();
});
