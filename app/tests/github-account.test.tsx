import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { GITHUB_SIGN_IN_PAGE, type MockGithubState } from "../src/backend/mock/Github";
import { MockAppWindow } from "../src/window/MockAppWindow";
import { gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

/*
 * Das GitHub-Konto (#409), Anmeldung im Browser (#419): *Einstellungen › Konten* hat die
 * Gruppe *GitHub*. *Mit GitHub anmelden* öffnet die Seite von GitHub im Browser und den Dialog
 * „Bestätige die Anmeldung im Browser.“ mit *Browser erneut öffnen* und *Abbrechen*; nach der
 * Bestätigung im Browser kommt das Fenster in den Vordergrund, und in *Konten* steht
 * „Angemeldet als <login>“, *Abmelden* löscht den Zugang. Abgelehnt, abgelaufen oder ohne
 * Client-ID gibt es eine Meldung. Nimmt GitHub den Zugang bei Push, Fetch, Pull oder im Tab
 * *Issues* nicht mehr (401, Story 7), steht neben der Meldung *Mit GitHub anmelden*, das die
 * Anmeldung im Browser startet.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(github?: MockGithubState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    github,
  });
}

async function openProject(
  backend: MockBackendClient,
  appWindow = new MockAppWindow(),
): Promise<void> {
  render(<App backend={backend} appWindow={appWindow} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

async function openAccounts(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Konten" }));
  return screen.findByRole("dialog", { name: "Konten" });
}

async function githubGroup(): Promise<HTMLElement> {
  return within(await screen.findByRole("dialog", { name: "Konten" })).findByRole("group", {
    name: "GitHub",
  });
}

async function signIn(): Promise<HTMLElement> {
  const github = await githubGroup();
  fireEvent.click(await within(github).findByRole("button", { name: "Mit GitHub anmelden" }));
  return screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
}

test("Mit GitHub anmelden opens GitHub's page in the browser and waits for the sign-in there", async () => {
  // The browser has not come back yet: the next poll comes only after a minute.
  const backend = musterhausBackend({ interval: 60 });
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();
  expect(within(github).getByText("Nicht angemeldet")).toBeInTheDocument();
  const dialog = await signIn();

  expect(backend.openedGithubPages()).toEqual([GITHUB_SIGN_IN_PAGE]);
  expect(within(dialog).getByRole("status")).toHaveTextContent(
    "Bestätige die Anmeldung im Browser.",
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Browser erneut öffnen" }));
  await waitFor(() =>
    expect(backend.openedGithubPages()).toEqual([GITHUB_SIGN_IN_PAGE, GITHUB_SIGN_IN_PAGE]),
  );
  expect(within(dialog).getByRole("button", { name: "Abbrechen" })).toBeInTheDocument();
});

test("after the sign-in in the browser, the window comes to the front, Konten says as whom and Abmelden removes the access", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["pending", "confirmed"] });
  const appWindow = new MockAppWindow();
  const focus = vi.spyOn(appWindow, "focus");
  await openProject(backend, appWindow);
  await openAccounts();
  await signIn();

  const github = await githubGroup();
  expect(await within(github).findByText("Angemeldet als octocat (The Octocat)")).toBeInTheDocument();
  expect(focus).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("dialog", { name: "Bei GitHub anmelden" })).not.toBeInTheDocument();

  fireEvent.click(within(github).getByRole("button", { name: "Abmelden" }));

  expect(await within(github).findByText("Nicht angemeldet")).toBeInTheDocument();
  expect(within(github).getByRole("button", { name: "Mit GitHub anmelden" })).toBeInTheDocument();
  expect(await backend.githubAccount()).toEqual({ status: "ok", data: null });
});

test("a sign-in refused on GitHub says so, and Abbrechen goes back to Konten", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["denied"] });
  await openProject(backend);
  await openAccounts();

  const dialog = await signIn();

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Anmeldung wurde auf GitHub abgelehnt.",
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  expect(await within(await githubGroup()).findByText("Nicht angemeldet")).toBeInTheDocument();
});

test("a sign-in that took too long in the browser says to try anew", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["expired"] });
  await openProject(backend);
  await openAccounts();

  const dialog = await signIn();

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Die Anmeldung im Browser ist abgelaufen. Versuche es neu.",
  );
});

test("Abbrechen while waiting cancels the sign-in", async () => {
  const backend = musterhausBackend({ interval: 60 });
  const cancel = vi.spyOn(backend, "cancelGithubSignIn");
  await openProject(backend);
  await openAccounts();

  const dialog = await signIn();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  expect(cancel).toHaveBeenCalledTimes(1);
  expect(await within(await githubGroup()).findByText("Nicht angemeldet")).toBeInTheDocument();
});

test("a token GitHub no longer takes says the access expired and offers Mit GitHub anmelden", async () => {
  const backend = musterhausBackend({ signedIn: true, tokenExpired: true });
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();

  expect(await within(github).findByRole("alert")).toHaveTextContent(
    "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.",
  );
  expect(within(github).getByRole("button", { name: "Mit GitHub anmelden" })).toBeInTheDocument();
});

test("without the Client-ID in the build, Mit GitHub anmelden says the sign-in is not set up", async () => {
  const backend = musterhausBackend();
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();
  fireEvent.click(await within(github).findByRole("button", { name: "Mit GitHub anmelden" }));

  expect(await within(github).findByRole("alert")).toHaveTextContent(
    "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet.",
  );
  expect(screen.getByRole("dialog", { name: "Konten" })).toBeInTheDocument();
  expect(backend.openedGithubPages()).toEqual([]);
});

/** Connects Musterhaus with its repository on GitHub in the panel Git, signed in. */
async function connectOnGithub(backend: MockBackendClient): Promise<void> {
  await openProject(backend);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: "https://github.com/octocat/musterhaus.git" },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  // Only a connected Remote shows its repository as a link; the list of „Mit GitHub verbinden“ does not.
  await within(gitPanel()).findByRole("link", { name: "octocat/musterhaus" });
}

test("a token GitHub refuses on Push offers Mit GitHub anmelden beside the message", async () => {
  const backend = musterhausBackend({ signedIn: true, interval: 60 });
  await connectOnGithub(backend);
  backend.expireGithubToken();

  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Push" }));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.",
  );
  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Mit GitHub anmelden" }));
  const dialog = await screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
  expect(within(dialog).getByRole("status")).toHaveTextContent(
    "Bestätige die Anmeldung im Browser.",
  );
  expect(backend.openedGithubPages()).toEqual([GITHUB_SIGN_IN_PAGE]);
});

test("a token GitHub refuses in the tab Issues offers Mit GitHub anmelden there as well", async () => {
  const backend = musterhausBackend({
    signedIn: true,
    interval: 60,
    issues: { "https://github.com/octocat/musterhaus.git": [{ number: 1, title: "Dach" }] },
  });
  await connectOnGithub(backend);
  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  const panel = screen.getByRole("region", { name: "Issues" });
  await within(panel).findByRole("list", { name: "Issues" });
  backend.expireGithubToken();

  fireEvent.click(within(panel).getByRole("button", { name: "Neu laden" }));

  expect(await within(panel).findByRole("alert")).toHaveTextContent(
    "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.",
  );
  fireEvent.click(within(panel).getByRole("button", { name: "Mit GitHub anmelden" }));
  expect(await screen.findByRole("dialog", { name: "Bei GitHub anmelden" })).toBeInTheDocument();
});
