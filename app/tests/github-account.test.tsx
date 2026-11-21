import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

/*
 * Das GitHub-Konto (#409): *Einstellungen › Konten* hat die Gruppe *GitHub*. *Anmelden* öffnet
 * den Dialog des Device Flow mit dem Code, *Code kopieren und GitHub öffnen* und *Abbrechen*;
 * nach der Bestätigung auf GitHub steht in *Konten* „Angemeldet als <login>“, *Abmelden* löscht
 * den Zugang. Abgelehnt, abgelaufen oder ohne Client-ID gibt es eine Meldung; nach `slow_down`
 * fragt die UI erst nach dem längeren Abstand wieder. Nimmt GitHub den Zugang bei Push, Fetch,
 * Pull oder im Tab *Issues* nicht mehr (401, Story 7), steht neben der Meldung *Bei GitHub
 * anmelden*, das den Device Flow startet.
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

async function openProject(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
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
  fireEvent.click(await within(github).findByRole("button", { name: "Anmelden" }));
  return screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
}

test("Anmelden shows the code and opens GitHub's page with it copied", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
  // GitHub has not answered yet: the next poll comes only after a minute.
  const backend = musterhausBackend({ interval: 60 });
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();
  expect(within(github).getByText("Nicht angemeldet")).toBeInTheDocument();
  const dialog = await signIn();

  expect(within(dialog).getByText("WDJB-MJHT")).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Code kopieren und GitHub öffnen" }));

  await waitFor(() =>
    expect(backend.openedGithubPages()).toEqual(["https://github.com/login/device"]),
  );
  expect(writeText).toHaveBeenCalledWith("WDJB-MJHT");
  expect(within(dialog).getByRole("status")).toHaveTextContent(
    "Warte auf die Bestätigung auf GitHub…",
  );
  vi.unstubAllGlobals();
});

test("after the confirmation on GitHub, Konten says as whom and Abmelden removes the access", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["pending", "confirmed"] });
  await openProject(backend);
  await openAccounts();
  await signIn();

  const github = await githubGroup();
  expect(await within(github).findByText("Angemeldet als octocat (The Octocat)")).toBeInTheDocument();
  expect(screen.queryByRole("dialog", { name: "Bei GitHub anmelden" })).not.toBeInTheDocument();

  fireEvent.click(within(github).getByRole("button", { name: "Abmelden" }));

  expect(await within(github).findByText("Nicht angemeldet")).toBeInTheDocument();
  expect(within(github).getByRole("button", { name: "Anmelden" })).toBeInTheDocument();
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

test("an expired code says to sign in anew", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["expired"] });
  await openProject(backend);
  await openAccounts();

  const dialog = await signIn();

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Der Code ist abgelaufen. Melde dich neu an.",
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

test("after slow_down the next poll waits for the longer interval", async () => {
  const backend = musterhausBackend({ interval: 0, answers: ["slowDown"] });
  const status = vi.spyOn(backend, "githubSignInStatus");
  await openProject(backend);
  await openAccounts();

  await signIn();
  await waitFor(() => expect(status).toHaveBeenCalledTimes(1));
  await new Promise((resolve) => setTimeout(resolve, 100));

  // With the interval 0 of the start, it would have asked again and again by now.
  expect(status).toHaveBeenCalledTimes(1);
});

test("a token GitHub no longer takes says the access expired and offers Anmelden", async () => {
  const backend = musterhausBackend({ signedIn: true, tokenExpired: true });
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();

  expect(await within(github).findByRole("alert")).toHaveTextContent(
    "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.",
  );
  expect(within(github).getByRole("button", { name: "Anmelden" })).toBeInTheDocument();
});

test("without the Client-ID in the build, Anmelden says the sign-in is not set up", async () => {
  const backend = musterhausBackend();
  await openProject(backend);
  await openAccounts();

  const github = await githubGroup();
  fireEvent.click(await within(github).findByRole("button", { name: "Anmelden" }));

  expect(await within(github).findByRole("alert")).toHaveTextContent(
    "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet.",
  );
  expect(screen.getByRole("dialog", { name: "Konten" })).toBeInTheDocument();
});

/** Connects Musterhaus with its repository on GitHub in the panel Git, signed in. */
async function connectOnGithub(backend: MockBackendClient): Promise<void> {
  await openProject(backend);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: "https://github.com/octocat/musterhaus.git" },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await within(gitPanel()).findByText("octocat/musterhaus");
}

test("a token GitHub refuses on Push offers Bei GitHub anmelden beside the message", async () => {
  const backend = musterhausBackend({ signedIn: true, interval: 60 });
  await connectOnGithub(backend);
  backend.expireGithubToken();

  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Push" }));

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.",
  );
  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Bei GitHub anmelden" }));
  const dialog = await screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
  expect(within(dialog).getByText("WDJB-MJHT")).toBeInTheDocument();
});

test("a token GitHub refuses in the tab Issues offers Bei GitHub anmelden there as well", async () => {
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
  fireEvent.click(within(panel).getByRole("button", { name: "Bei GitHub anmelden" }));
  expect(await screen.findByRole("dialog", { name: "Bei GitHub anmelden" })).toBeInTheDocument();
});
