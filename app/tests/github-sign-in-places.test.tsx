import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { gitPanel } from "./branchSupport";
import { MockAppWindow } from "../src/window/MockAppWindow";
import { findToolButton } from "./shellButtons";

/*
 * Anmelden dort, wo GitHub gebraucht wird (#420, Stories 11, 12): *Mit GitHub anmelden* steht
 * im Panel *Git* ohne Remote (siehe github-connect), in *Von GitHub öffnen…* (Menü und
 * Startbildschirm) und im Tab *Issues*. Nach der Anmeldung zeigt die Stelle ihren Inhalt ohne
 * weiteren Klick; *Abbrechen* lässt sie mit dem Knopf stehen. Nach 401 gilt dasselbe, und die
 * Meldung verschwindet.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";
const SIGN_IN = "Mit GitHub anmelden";
const REPOSITORIES = [
  { name: "octocat/musterhaus", private: true },
  { name: "octocat/rathaus", private: false },
];
const ISSUES = { [ADDRESS]: [{ number: 1, title: "Dach" }] };

afterEach(() => {
  vi.restoreAllMocks();
});

function backendWith(github: MockGithubState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    github: { repositories: REPOSITORIES, ...github },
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

/** Connects Musterhaus with its repository by the address field of the debug build. */
async function connect(): Promise<void> {
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  // Only a connected Remote shows its repository as a link; the list of „Mit GitHub verbinden“ does not.
  await within(gitPanel()).findByRole("link", { name: "octocat/musterhaus" });
}

async function issuesPanel(): Promise<HTMLElement> {
  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  return screen.getByRole("region", { name: "Issues" });
}

test("im Tab Issues ohne Anmeldung zeigt der Knopf, und danach lädt die Liste ohne Klick", async () => {
  await openProject(backendWith({ answers: ["confirmed"], interval: 0, issues: ISSUES }));
  await connect();
  const panel = await issuesPanel();

  fireEvent.click(await within(panel).findByRole("button", { name: SIGN_IN }));

  expect(await within(panel).findByRole("list", { name: "Issues" })).toHaveTextContent("Dach");
  expect(within(panel).queryByRole("alert")).toBeNull();
  expect(within(panel).queryByRole("button", { name: SIGN_IN })).toBeNull();
});

test("nach der Anmeldung im Tab Issues kommt das Fenster nach vorn", async () => {
  const appWindow = new MockAppWindow();
  const focus = vi.spyOn(appWindow, "focus");
  await openProject(backendWith({ answers: ["confirmed"], interval: 0, issues: ISSUES }), appWindow);
  await connect();
  const panel = await issuesPanel();

  fireEvent.click(await within(panel).findByRole("button", { name: SIGN_IN }));

  await within(panel).findByRole("list", { name: "Issues" });
  expect(focus).toHaveBeenCalledTimes(1);
});

test("Abbrechen im Tab Issues lässt den Knopf stehen", async () => {
  await openProject(backendWith({ interval: 60, issues: ISSUES }));
  await connect();
  const panel = await issuesPanel();

  fireEvent.click(await within(panel).findByRole("button", { name: SIGN_IN }));
  const dialog = await screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Bei GitHub anmelden" })).toBeNull(),
  );
  expect(within(panel).getByRole("button", { name: SIGN_IN })).toBeInTheDocument();
  expect(within(panel).queryByRole("list", { name: "Issues" })).toBeNull();
});

test("Abbrechen im Panel Git ohne Remote lässt den Knopf stehen", async () => {
  await openProject(backendWith({ interval: 60 }));

  fireEvent.click(await within(gitPanel()).findByRole("button", { name: SIGN_IN }));
  const dialog = await screen.findByRole("dialog", { name: "Bei GitHub anmelden" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Bei GitHub anmelden" })).toBeNull(),
  );
  expect(within(gitPanel()).getByRole("button", { name: SIGN_IN })).toBeInTheDocument();
});

test("nach 401 im Panel Git meldet der Knopf neu an, und die Meldung verschwindet", async () => {
  const backend = backendWith({ signedIn: true, answers: ["confirmed"], interval: 0 });
  await openProject(backend);
  await connect();
  backend.expireGithubToken();
  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Push" }));
  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent("abgelaufen");

  fireEvent.click(within(gitPanel()).getByRole("button", { name: SIGN_IN }));

  await waitFor(() => expect(within(gitPanel()).queryByRole("alert")).toBeNull());
  expect(within(gitPanel()).queryByRole("button", { name: SIGN_IN })).toBeNull();
});

test("nach 401 im Tab Issues meldet der Knopf neu an, und die Liste lädt wieder", async () => {
  const backend = backendWith({
    signedIn: true,
    answers: ["confirmed"],
    interval: 0,
    issues: ISSUES,
  });
  await openProject(backend);
  await connect();
  const panel = await issuesPanel();
  await within(panel).findByRole("list", { name: "Issues" });
  backend.expireGithubToken();
  fireEvent.click(within(panel).getByRole("button", { name: "Neu laden" }));
  expect(await within(panel).findByRole("alert")).toHaveTextContent("abgelaufen");

  fireEvent.click(within(panel).getByRole("button", { name: SIGN_IN }));

  await waitFor(() => expect(within(panel).queryByRole("alert")).toBeNull());
  expect(await within(panel).findByRole("list", { name: "Issues" })).toHaveTextContent("Dach");
});

/** Opens „Von GitHub öffnen“ from the menu „Projekt“ or the start screen. */
async function openClone(from: "menu" | "start", backend: MockBackendClient): Promise<HTMLElement> {
  if (from === "menu") {
    await openProject(backend);
    fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Von GitHub öffnen…" }));
  } else {
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: "Von GitHub öffnen…" }));
  }
  return screen.findByRole("dialog", { name: "Von GitHub öffnen" });
}

for (const from of ["menu", "start"] as const) {
  test(`Von GitHub öffnen (${from}): Knopf statt Meldung, danach die Liste ohne Klick`, async () => {
    const dialog = await openClone(from, backendWith({ answers: ["confirmed"], interval: 0 }));

    fireEvent.click(await within(dialog).findByRole("button", { name: SIGN_IN }));

    const list = await within(dialog).findByRole("list", { name: "Repositorys" });
    await waitFor(() => expect(list).toHaveTextContent("octocat/rathaus"));
    expect(within(dialog).queryByRole("button", { name: SIGN_IN })).toBeNull();
  });

  test(`Von GitHub öffnen (${from}): Abbrechen lässt den Knopf stehen`, async () => {
    const dialog = await openClone(from, backendWith({ interval: 60 }));

    fireEvent.click(await within(dialog).findByRole("button", { name: SIGN_IN }));
    const waiting = await within(dialog).findByRole("group", { name: "Anmeldung bei GitHub" });
    expect(waiting).toHaveTextContent("Bestätige die Anmeldung im Browser.");
    fireEvent.click(within(waiting).getByRole("button", { name: "Abbrechen" }));

    expect(await within(dialog).findByRole("button", { name: SIGN_IN })).toBeInTheDocument();
    expect(within(dialog).queryByRole("group", { name: "Anmeldung bei GitHub" })).toBeNull();
    expect(within(dialog).queryByRole("list", { name: "Repositorys" })).toBeNull();
  });
}
