import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { gitPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

// Comment Thread mit Issue verknüpfen (#414, Seam C): Am Thread im Panel „Kommentare“ hat das
// Menü „Issue-Menü“ die Einträge „Als Issue anlegen“, „Mit Issue verknüpfen…“ und
// „Verknüpfung lösen“; der Kopf des Threads zeigt das Issue als Link „#<n> <Titel>“. Jede
// Verknüpfung ist ein Undo Step. Ohne Remote auf GitHub gibt es das Menü nicht.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";

const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
];

const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const CENTRE: Metres = { x: 2, y: 1.5 };

/** GitHub with the closed issue #12, signed in. */
const GITHUB: MockGithubState = {
  signedIn: true,
  issues: { [ADDRESS]: [{ number: 12, title: "Dach dämmen", open: false }] },
};

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project, components: COMPONENTS } },
    github: GITHUB,
  });
}

/** Opens Musterhaus, connects it to GitHub if `connected`, comments on the wall; the thread. */
async function openThread(backend: MockBackendClient, connected = true): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  if (connected) {
    const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
    fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
      target: { value: ADDRESS },
    });
    fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
    await within(gitPanel()).findByText("octocat/musterhaus");
    await screen.findByRole("tab", { name: "Issues" });
  }
  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, ON_WALL_001, CENTRE) });
  fireEvent.click(
    within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Kommentar…" }),
  );
  const dialog = await screen.findByRole("dialog", { name: "Kommentar" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Kommentar" }), {
    target: { value: "Brüstung prüfen" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Kommentar" })).toBeNull());
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const panel = within(right).getByRole("region", { name: "Kommentare" });
  return within(panel).findByRole("listitem", { name: "comment-001" });
}

/** Chooses `entry` in the menu „Issue-Menü“ of the thread. */
async function choose(thread: HTMLElement, entry: string): Promise<void> {
  fireEvent.click(within(thread).getByRole("button", { name: "Issue-Menü" }));
  fireEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: entry }));
}

function undoButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
}

test("„Als Issue anlegen“ makes the issue of the thread and shows it as a link in the head, one Undo Step", async () => {
  const backend = musterhausBackend();
  const create = vi.spyOn(backend, "createIssueFromComment");
  const thread = await openThread(backend);

  await choose(thread, "Als Issue anlegen");

  const link = await within(thread).findByRole("link", { name: "#13 Brüstung prüfen" });
  expect(create).toHaveBeenCalledExactlyOnceWith("comment-001");
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Mit Issue verknüpfen (Strg+Z)"),
  );
  fireEvent.click(link);
  expect(backend.openedGithubPages()).toEqual(["https://github.com/octocat/musterhaus/issues/13"]);

  fireEvent.click(undoButton());
  await waitFor(() => expect(within(thread).queryByRole("link")).toBeNull());
});

test("„Mit Issue verknüpfen…“ lists the issues of GitHub; a click links one, „Verknüpfung lösen“ takes it back", async () => {
  const backend = musterhausBackend();
  const link = vi.spyOn(backend, "linkCommentToIssue");
  const unlink = vi.spyOn(backend, "unlinkCommentFromIssue");
  const thread = await openThread(backend);

  await choose(thread, "Mit Issue verknüpfen…");
  const list = await within(thread).findByRole("group", { name: "Issue wählen" });
  fireEvent.click(await within(list).findByRole("button", { name: "#12 Dach dämmen" }));

  await within(thread).findByRole("link", { name: "#12 Dach dämmen" });
  expect(link).toHaveBeenCalledExactlyOnceWith("comment-001", 12);
  expect(within(thread).queryByRole("group", { name: "Issue wählen" })).toBeNull();
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Mit Issue verknüpfen (Strg+Z)"),
  );

  await choose(thread, "Verknüpfung lösen");

  await waitFor(() => expect(within(thread).queryByRole("link")).toBeNull());
  expect(unlink).toHaveBeenCalledExactlyOnceWith("comment-001");
  await waitFor(() =>
    expect(undoButton()).toHaveAttribute("title", "Rückgängig: Verknüpfung lösen (Strg+Z)"),
  );
});

test("a project whose Remote is not on GitHub has no menu at the thread", async () => {
  const backend = musterhausBackend();
  const thread = await openThread(backend, false);

  expect(within(thread).queryByRole("button", { name: "Issue-Menü" })).toBeNull();
});
