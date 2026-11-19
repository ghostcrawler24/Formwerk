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
  expect(undo).toHaveAttribute("title", "Rückgängig: Kommentar anlegen (Strg+Z)");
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
