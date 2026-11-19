import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CommentThread, ProjectState } from "../src/backend/BackendClient";
import {
  MockBackendClient,
  mockProject,
  mockStoreyScene,
} from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Sprechblase im Grundriss (#388, Seam C): an Bauteilen mit offenem Comment Thread steht im
 * Grundriss eine Sprechblase am Schwerpunkt des ersten Bauteils; erledigte Threads haben
 * keine. Ein Klick öffnet das Panel Kommentare beim Thread. jsdom legt nichts aus: die Lage
 * der Blase liest der Test aus ihren Eigenschaften `--bubble-x`/`--bubble-y`, den Pixeln
 * von der Mitte der Ansicht (x nach rechts, y nach unten).
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** wall-001 from (0, 0) to (2, 0) and wall-002 from (2, 0) to (4, 0), as in `rotate.test.tsx`. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

const PLAN_CENTRE: Metres = { x: 2, y: 0 };
const ON_WALL_002: Metres = { x: 3, y: -0.03125 };
const END_OF_WALL_002: Metres = { x: 4, y: 0 };
const ABOVE_END: Metres = { x: 4, y: 1 };
const MIDDLE_OF_WALL_002: Metres = { x: 3, y: 0 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function thread(id: string, objectRefs: string[], resolved = false): CommentThread {
  return {
    id,
    objectRefs,
    resolved,
    entries: [
      {
        key: "20261119T101200Z-k3f9",
        author: "Erika Mustermann",
        time: "2026-11-19T10:12:00Z",
        text: "Höhe?",
      },
    ],
  };
}

/** Lets the core answer with `threads`, as if the project held them. */
function withThreads(backend: MockBackendClient, threads: CommentThread[]): void {
  vi.spyOn(backend, "commentThreads").mockResolvedValue({ status: "ok", data: threads });
}

/** The bubble of the thread `id` in the plan, if any. */
function bubble(id: string): HTMLElement | null {
  return screen.queryByRole("button", { name: `Kommentar ${id}` });
}

/** Where the bubble stands: px from the middle of the view, x right, y down. */
function place(element: HTMLElement): { x: number; y: number } {
  return {
    x: Number(element.style.getPropertyValue("--bubble-x").replace("px", "")),
    y: Number(element.style.getPropertyValue("--bubble-y").replace("px", "")),
  };
}

/** The scale and the middle of the plan's view. */
function view(plan: HTMLElement): { scale: number; centre: Metres } {
  const content = viewportContent(plan);
  return { scale: content?.pixelsPerMetre ?? 0, centre: content?.centre ?? { x: 0, y: 0 } };
}

test("an open thread has a bubble at the middle of its first component, a resolved one has none", async () => {
  const backend = musterhausBackend();
  withThreads(backend, [
    thread("comment-001", ["wall-002", "wall-001"]),
    thread("comment-002", ["wall-001"], true),
  ]);
  const plan = await openPlan(backend);

  const open = await screen.findByRole("button", { name: "Kommentar comment-001" });

  expect(bubble("comment-002")).toBeNull();
  // wall-002 comes first: its middle (3, 0).
  const { scale, centre } = view(plan);
  expect(place(open).x).toBeCloseTo(scale * (3 - centre.x));
  expect(place(open).y).toBeCloseTo(-scale * (0 - centre.y));
});

test("a thread of a component that is gone has no bubble; the first component still there counts", async () => {
  const backend = musterhausBackend();
  withThreads(backend, [
    thread("comment-001", ["wall-009", "wall-001"]),
    thread("comment-002", ["wall-009"]),
  ]);
  const plan = await openPlan(backend);

  const open = await screen.findByRole("button", { name: "Kommentar comment-001" });

  expect(bubble("comment-002")).toBeNull();
  const { scale, centre } = view(plan);
  expect(place(open).x).toBeCloseTo(scale * (1 - centre.x));
});

test("a click on the bubble opens the panel Kommentare at the thread", async () => {
  const backend = musterhausBackend();
  withThreads(backend, [thread("comment-001", ["wall-001"]), thread("comment-002", ["wall-002"])]);
  await openPlan(backend);

  fireEvent.click(await screen.findByRole("button", { name: "Kommentar comment-002" }));

  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const panel = within(right).getByRole("region", { name: "Kommentare" });
  const shown = await within(panel).findByRole("listitem", { name: "comment-002" });
  expect(shown).toHaveAttribute("aria-current", "true");
  expect(within(panel).getByRole("listitem", { name: "comment-001" })).not.toHaveAttribute(
    "aria-current",
  );
});

test("a thread made with „Kommentar…“ at a wall shows its bubble at the wall", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.contextMenu(plan, { button: 2, ...clientPoint(plan, ON_WALL_002, PLAN_CENTRE) });
  fireEvent.click(
    within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Kommentar…" }),
  );
  const dialog = await screen.findByRole("dialog", { name: "Kommentar" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Kommentar" }), {
    target: { value: "Höhe?" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  const made = await screen.findByRole("button", { name: "Kommentar comment-001" });

  const { scale, centre } = view(plan);
  expect(place(made).x).toBeCloseTo(scale * (3 - centre.x));
});

test("the bubble follows the component when a change moves it", async () => {
  const backend = musterhausBackend();
  withThreads(backend, [thread("comment-001", ["wall-002"])]);
  const plan = await openPlan(backend);
  const before = place(await screen.findByRole("button", { name: "Kommentar comment-001" }));
  const { scale } = view(plan);

  // Strg+E turns wall-002 about its end (4, 0) by 90 degrees: its middle moves from (3, 0)
  // to (4, -1).
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, PLAN_CENTRE));
  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  fireEvent.click(plan, clientPoint(plan, END_OF_WALL_002, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, ABOVE_END, PLAN_CENTRE));
  fireEvent.pointerMove(plan, {
    ...clientPoint(plan, MIDDLE_OF_WALL_002, PLAN_CENTRE),
    pointerId: 1,
  });
  fireEvent.click(plan, clientPoint(plan, MIDDLE_OF_WALL_002, PLAN_CENTRE));

  await waitFor(() => {
    const moved = place(bubble("comment-001") as HTMLElement);
    expect(moved.x - before.x).toBeCloseTo(scale);
    expect(moved.y - before.y).toBeCloseTo(scale);
  });
});
