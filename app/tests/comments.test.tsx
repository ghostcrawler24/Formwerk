import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
  type MockBackendState,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { createBranch, expectCurrentBranch, gitPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Kommentar an Bauteil heften (#383, Seam C): das Kontextmenü am Bauteil hat *Kommentar…*, das
 * einen Dialog mit dem Text öffnet; *Anlegen* schickt den Kommentar mit der Auswahl an den
 * Kern. Das Panel *Kommentare* rechts (Tab Panels) listet die Threads mit ihren Bauteilen und
 * Einträgen; ein Klick auf einen Thread wählt seine Bauteile aus und zeigt sie.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * Musterhaus with wall-001 on y = 0 and wall-002 on y = 3, each 4 m along x; the plan shows
 * them around (2, 1.5).
 */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_WALL_002: Metres = { x: 2, y: 2.96 };
const CENTRE: Metres = { x: 2, y: 1.5 };

function musterhausBackend(state: MockBackendState = {}): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ...state,
  });
}

/** Opens Musterhaus; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function at(plan: HTMLElement, point: Metres): { clientX: number; clientY: number } {
  return clientPoint(plan, point, CENTRE);
}

/** „Aktualisieren“ in the panel Git: the app takes what changed without it. */
async function refresh(): Promise<void> {
  const button = within(gitPanel()).getByRole("button", { name: "Aktualisieren" });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
}

/** „Kommentar…“ in the context menu of the component at `point`: the dialog it opens. */
async function commentDialog(plan: HTMLElement, point: Metres): Promise<HTMLElement> {
  fireEvent.contextMenu(plan, { button: 2, ...at(plan, point) });
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Kommentar…" }));
  return screen.findByRole("dialog", { name: "Kommentar" });
}

/** Types `text` into the dialog and presses „Anlegen“. */
function write(dialog: HTMLElement, text: string): void {
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Kommentar" }), {
    target: { value: text },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
}

/** The panel „Kommentare“ in the tab „Panels“ of the right side. */
async function commentsPanel(): Promise<HTMLElement> {
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  return within(right).getByRole("region", { name: "Kommentare" });
}

test("„Kommentar…“ at a wall opens a dialog; „Anlegen“ attaches the text to the wall as one Undo Step, and the panel „Kommentare“ lists the thread with its wall and entry", async () => {
  const backend = musterhausBackend();
  const createComment = vi.spyOn(backend, "createComment");
  const plan = await openPlan(backend);

  write(await commentDialog(plan, ON_WALL_001), "Brüstung prüfen");

  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Kommentar" })).toBeNull());
  expect(createComment).toHaveBeenCalledExactlyOnceWith(["wall-001"], "Brüstung prüfen");
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  await waitFor(() =>
    expect(undo).toHaveAttribute("title", "Rückgängig: Kommentar anlegen (Strg+Z)"),
  );
  const panel = await commentsPanel();
  const thread = await within(panel).findByRole("listitem", { name: "comment-001" });
  expect(within(thread).getByRole("button", { name: "comment-001 · wall-001" })).toBeVisible();
  const entries = within(thread).getAllByRole("article");
  expect(entries).toHaveLength(1);
  expect(entries[0]).toHaveTextContent("Erika Mustermann");
  expect(entries[0]).toHaveTextContent("Brüstung prüfen");
});

test("a click on a thread in the panel selects its components in the view shown", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  write(await commentDialog(plan, ON_WALL_002), "Höhe?");
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  fireEvent.click(plan, at(plan, ON_WALL_001));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));

  const panel = await commentsPanel();
  fireEvent.click(await within(panel).findByRole("button", { name: "comment-001 · wall-002" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
});

test("without a name in the Git configuration the dialog shows the core's message and stays open", async () => {
  const backend = musterhausBackend({ missingAuthorSettings: ["user.name"] });
  const plan = await openPlan(backend);

  const dialog = await commentDialog(plan, ON_WALL_001);
  write(dialog, "Höhe?");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Für den Autor fehlt in der Git-Konfiguration user.name.",
  );
  expect(screen.getByRole("dialog", { name: "Kommentar" })).toBeInTheDocument();
  expect(await backend.commentThreads()).toEqual({ status: "ok", data: [] });
});

test("without any thread the panel says so", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);

  const panel = await commentsPanel();

  expect(await within(panel).findByText("Keine Kommentare.")).toBeVisible();
});

/** Attaches `text` to the wall at `point` through the context menu and waits for the dialog to close. */
async function commentOn(plan: HTMLElement, point: Metres, text: string): Promise<void> {
  write(await commentDialog(plan, point), text);
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Kommentar" })).toBeNull());
}

/** The thread `id` in the panel. */
async function thread(panel: HTMLElement, id: string): Promise<HTMLElement> {
  return within(panel).findByRole("listitem", { name: id });
}

/** Writes `text` into the field „Antwort“ of `item` and presses „Antworten“. */
function reply(item: HTMLElement, text: string): void {
  fireEvent.change(within(item).getByRole("textbox", { name: "Antwort" }), {
    target: { value: text },
  });
  fireEvent.click(within(item).getByRole("button", { name: "Antworten" }));
}

/*
 * Threads (#387): antworten, erledigt, Filter, mehrere Bauteile, `#`-Verweise, „Bauteil
 * gelöscht“.
 */

test("a reply goes to the core with the thread, stands below the first entry by time and is one Undo Step", async () => {
  const backend = musterhausBackend();
  const replyToComment = vi.spyOn(backend, "replyToComment");
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  const panel = await commentsPanel();
  const item = await thread(panel, "comment-001");

  reply(item, "Ja, 2.60");

  await waitFor(() => expect(within(item).getAllByRole("article")).toHaveLength(2));
  expect(replyToComment).toHaveBeenCalledExactlyOnceWith("comment-001", "Ja, 2.60");
  const [first, second] = within(item).getAllByRole("article");
  expect(first).toHaveTextContent("Höhe?");
  expect(second).toHaveTextContent("Erika Mustermann");
  expect(second).toHaveTextContent("Ja, 2.60");
  expect(within(item).getByRole("textbox", { name: "Antwort" })).toHaveValue("");
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });
  await waitFor(() => expect(undo).toHaveAttribute("title", "Rückgängig: Antworten (Strg+Z)"));

  fireEvent.click(undo);
  await waitFor(() => expect(within(item).getAllByRole("article")).toHaveLength(1));
});

test("a blocked reply stays in the field for another try (#502)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  const item = await thread(await commentsPanel(), "comment-001");
  const before = await backend.projectState();
  if (before.status !== "ok") {
    throw new Error(before.error.message);
  }
  const message = "comments.json wurde außerhalb von Formwerk geändert.";
  vi.spyOn(backend, "replyToComment").mockResolvedValueOnce({
    status: "ok",
    data: { status: "blocked", report: [], message, state: before.data, entries: [] },
  });

  reply(item, "Ja, 2.60");

  expect(await screen.findByText(message)).toBeVisible();
  const button = within(item).getByRole("button", { name: "Antworten" });
  await waitFor(() => expect(button).toBeEnabled());
  fireEvent.click(button);
  await waitFor(() => expect(within(item).getAllByRole("article")).toHaveLength(2));
  expect(within(item).getAllByRole("article")[1]).toHaveTextContent("Ja, 2.60");
});

test("without a text „Antworten“ stays off", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  const item = await thread(await commentsPanel(), "comment-001");

  expect(within(item).getByRole("button", { name: "Antworten" })).toBeDisabled();
});

test("„Erledigt“ marks the thread as done and „Wieder öffnen“ takes it back, each one Undo Step", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  const panel = await commentsPanel();
  const item = await thread(panel, "comment-001");
  const undo = within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" });

  fireEvent.click(within(item).getByRole("button", { name: "Erledigt" }));

  await waitFor(() =>
    expect(within(item).getByRole("button", { name: "Wieder öffnen" })).toBeVisible(),
  );
  expect(within(item).getByText("Erledigt", { selector: "p" })).toBeVisible();
  await waitFor(() =>
    expect(undo).toHaveAttribute("title", "Rückgängig: Kommentar erledigen (Strg+Z)"),
  );

  fireEvent.click(within(item).getByRole("button", { name: "Wieder öffnen" }));

  await waitFor(() => expect(within(item).getByRole("button", { name: "Erledigt" })).toBeVisible());
  expect(within(item).queryByText("Erledigt", { selector: "p" })).toBeNull();
  await waitFor(() =>
    expect(undo).toHaveAttribute("title", "Rückgängig: Kommentar wieder öffnen (Strg+Z)"),
  );
});

test("the filter shows the open, the done or all threads", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  await commentOn(plan, ON_WALL_002, "Farbe?");
  const panel = await commentsPanel();
  fireEvent.click(
    within(await thread(panel, "comment-002")).getByRole("button", { name: "Erledigt" }),
  );
  await waitFor(() => expect(within(panel).getAllByRole("button", { name: "Wieder öffnen" })).toHaveLength(1));
  const filter = within(panel).getByRole("combobox", { name: "Anzeigen" });
  const listed = () => within(panel).queryAllByRole("listitem").map((item) => item.getAttribute("aria-label"));

  expect(listed()).toEqual(["comment-001", "comment-002"]);
  fireEvent.change(filter, { target: { value: "open" } });
  expect(listed()).toEqual(["comment-001"]);
  fireEvent.change(filter, { target: { value: "resolved" } });
  expect(listed()).toEqual(["comment-002"]);
  fireEvent.change(filter, { target: { value: "all" } });
  expect(listed()).toEqual(["comment-001", "comment-002"]);
});

test("„Nur Auswahl“ lists the threads at the selected components", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  await commentOn(plan, ON_WALL_002, "Farbe?");
  const panel = await commentsPanel();
  fireEvent.click(plan, at(plan, ON_WALL_002));
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));

  fireEvent.click(within(panel).getByRole("checkbox", { name: "Nur Auswahl" }));

  await waitFor(() =>
    expect(within(panel).queryAllByRole("listitem").map((item) => item.getAttribute("aria-label"))).toEqual([
      "comment-002",
    ]),
  );
});

test("a comment at two selected walls is one thread at both", async () => {
  const backend = musterhausBackend();
  const createComment = vi.spyOn(backend, "createComment");
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, ON_WALL_001));
  fireEvent.click(plan, { ...at(plan, ON_WALL_002), shiftKey: true });
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]),
  );

  await commentOn(plan, ON_WALL_002, "Beide Wände prüfen");

  expect(createComment).toHaveBeenCalledExactlyOnceWith(["wall-001", "wall-002"], "Beide Wände prüfen");
  const item = await thread(await commentsPanel(), "comment-001");
  expect(within(item).getByRole("button", { name: "comment-001 · wall-001, wall-002" })).toBeVisible();
});

test("a # reference in an entry is a button that selects its component, like in the chat with the AI", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Gleiche Höhe wie #wall-002, nicht wie #wall-077");
  const item = await thread(await commentsPanel(), "comment-001");

  fireEvent.click(await within(item).findByRole("button", { name: "#wall-002" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
  expect(within(item).getByText("#wall-077")).toHaveClass("ai-ref-unknown");
});

test("in a branch a # reference to a Branch ID is a button that selects its component (#456)", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  // In the branch `dachvariante` (Branch Code DA) a new wall and the comment get Branch IDs
  // from the fixed sequence of the mock.
  await createBranch("dachvariante");
  await expectCurrentBranch("dachvariante");
  const created = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 6],
    end: [4, 6],
    parameters: [],
  });
  expect(created.status === "ok" && created.data.entries.map(({ entityId }) => entityId)).toEqual([
    "wall~DA-m23ynw",
  ]);
  await refresh();
  await commentOn(plan, ON_WALL_001, "Gleiche Höhe wie #wall~DA-m23ynw.");
  const item = await thread(await commentsPanel(), "comment~DA-02smkj");

  fireEvent.click(await within(item).findByRole("button", { name: "#wall~DA-m23ynw" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall~DA-m23ynw"]));
});

test("a thread whose wall is deleted stays and says „Bauteil gelöscht“", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await commentOn(plan, ON_WALL_001, "Höhe?");
  const item = await thread(await commentsPanel(), "comment-001");
  expect(within(item).queryByText(/Bauteil gelöscht/)).toBeNull();

  await backend.deleteObjects(["wall-001"]);
  await refresh();

  expect(await within(item).findByText(/wall-001: Bauteil gelöscht/)).toBeVisible();
  expect(within(item).getByRole("textbox", { name: "Antwort" })).toBeVisible();
});
