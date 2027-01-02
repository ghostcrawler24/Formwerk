import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiOpenSet, AiProposed, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

/*
 * Approval Mode (#223): nach dem Auftrag steht das offene AI Change Set im Chat (Liste
 * „Vorschläge der KI“ mit Annehmen/Ablehnen je Eintrag und für alle) und als Vorschau im
 * Grundriss: der Viewport bekommt die vorgeschlagenen Bauteile mit `proposed` und zeichnet
 * sie hervorgehoben, geprüft über seine Daten. Ein Eintrag, dessen Abhängigkeit noch offen
 * ist, ist ausgegraut.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001, wall-002 and wall-003 in the Erdgeschoss. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 0, y: 3 } },
    ]),
  ];
  return project;
}

/**
 * The open set of the order „Räum auf“: 1 creates wall-004, 2 changes the new wall-004 (so it
 * depends on 1), 3 changes wall-002, 4 deletes wall-003; the preview shows them with
 * `proposed`.
 */
function openSet(): AiOpenSet {
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-004", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    { entityId: "wall-002", start: { x: 0, y: 3.5 }, end: { x: 4, y: 3.5 } },
    { entityId: "wall-003", start: { x: 0, y: 0 }, end: { x: 0, y: 3 } },
  ]);
  const proposed: Record<string, AiProposed> = {
    "wall-004": "created",
    "wall-002": "updated",
    "wall-003": "deleted",
  };
  scene.walls = scene.walls.map((wall) => ({ ...wall, proposed: proposed[wall.entityId] }));
  scene.meshes = scene.meshes.map((mesh) => ({ ...mesh, proposed: proposed[mesh.entityId] }));
  const entry = (
    number: number,
    title: string,
    entityId: string,
    operation: "created" | "updated" | "deleted",
    dependsOn: number[] = [],
  ) => ({
    number,
    title,
    status: "open" as const,
    acceptable: dependsOn.length === 0,
    dependsOn,
    changes: [{ entityId, label: `Wand ${entityId}`, operation }],
    warnings: [],
  });
  return {
    order: "Räum auf",
    entries: [
      entry(1, "Wand anlegen", "wall-004", "created"),
      entry(2, "Einstellungen ändern", "wall-004", "updated", [1]),
      entry(3, "Verschieben", "wall-002", "updated"),
      entry(4, "Löschen", "wall-003", "deleted"),
    ],
    preview: { scenes: [scene], allStoreysScene: { parts: [], meshes: scene.meshes, surfaces: [] } },
  };
}

/**
 * The open set of the order „Räum auf“ with one entry that creates window-001 in wall-001 (#433):
 * its preview has no wall, only the mesh of the window, marked `created`.
 */
function windowSet(): AiOpenSet {
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "window-001", start: { x: 1.4, y: 0 }, end: { x: 2.6, y: 0 } },
  ]);
  scene.walls = [];
  scene.meshes = scene.meshes.map((mesh) => ({ ...mesh, proposed: "created" as const }));
  return {
    order: "Räum auf",
    entries: [
      {
        number: 1,
        title: "Fenster anlegen",
        status: "open",
        acceptable: true,
        dependsOn: [],
        changes: [{ entityId: "window-001", label: "Fenster window-001", operation: "created" }],
        warnings: [],
      },
    ],
    preview: { scenes: [scene], allStoreysScene: { parts: [], meshes: scene.meshes, surfaces: [] } },
  };
}

function musterhausBackend(set: AiOpenSet = openSet()): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: {
      replies: [{ lines: [{ kind: "ai", text: "Vorschlag fertig." }], openSet: set }],
    },
  });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

/** Opens Musterhaus and sends „Räum auf“; returns the plan of the Erdgeschoss. */
async function orderProposals(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Räum auf" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Vorschlag fertig.");
  return plan;
}

function proposals(): HTMLElement {
  return within(chat()).getByRole("list", { name: "Vorschläge der KI" });
}

/** The entry of the list „Vorschläge der KI“ that starts with `title`. */
function entry(title: string): HTMLElement {
  const found = within(proposals())
    .getAllByRole("listitem")
    .find((item) => item.textContent?.startsWith(title));
  if (found === undefined) {
    throw new Error(`no entry ${title}`);
  }
  return found;
}

test("the floor plan gets the preview of the open set as data with `proposed` and draws it highlighted", async () => {
  const backend = musterhausBackend();
  const plan = await orderProposals(backend);

  await waitFor(() =>
    expect(viewportContent(plan)?.proposed).toEqual([
      { entityId: "wall-004", proposed: "created" },
      { entityId: "wall-002", proposed: "updated" },
      { entityId: "wall-003", proposed: "deleted" },
    ]),
  );
  // The scene of the project stays as it is; the preview is drawn over it.
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]);
});

test("a click on a View Override selects the component it draws, not one deleted with its own (#596)", async () => {
  const set = openSet();
  const drawn = (id: string, component: string, operation: "created" | "deleted") => ({
    entityId: id,
    label: `View Override ${id} von Wand ${component}`,
    operation,
    component,
  });
  set.entries = [
    { ...set.entries[2]!, title: "Darstellung", changes: [drawn("override-001", "wall-002", "created")] },
    { ...set.entries[2]!, number: 4, title: "Zurücksetzen", changes: [drawn("override-002", "wall-001", "deleted")] },
    {
      ...set.entries[3]!,
      number: 5,
      changes: [...set.entries[3]!.changes, drawn("override-003", "wall-003", "deleted")],
    },
  ];
  const plan = await orderProposals(musterhausBackend(set));
  const click = (title: string) =>
    fireEvent.click(within(entry(title)).getByRole("button", { name: /^Eintrag/ }));
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });

  click("Darstellung");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
  click("Zurücksetzen");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
  click("Löschen");
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds ?? []).not.toContain("wall-003"));
});

test("a wall a proposal hides stays in the floor plan, marked hidden, and a click on its entry selects it (#596)", async () => {
  const set = openSet();
  const component = "wall-002";
  const label = `View Override override-001 von Wand ${component}`;
  set.entries = [
    {
      ...set.entries[2]!,
      title: "Ausblenden",
      changes: [{ entityId: "override-001", label, operation: "created", component }],
    },
  ];
  const plan = mockStoreyScene("storey-ground", [
    { entityId: component, start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
  ]);
  plan.walls = plan.walls.map((wall) => ({ ...wall, proposed: "hidden" }));
  plan.meshes = plan.meshes.map((mesh) => ({ ...mesh, proposed: "hidden" }));
  set.preview = { scenes: [plan], allStoreysScene: { parts: [], meshes: [], surfaces: [] } };
  const view = await orderProposals(musterhausBackend(set));

  await waitFor(() =>
    expect(viewportContent(view)?.proposed).toEqual([{ entityId: component, proposed: "hidden" }]),
  );
  fireEvent.click(within(entry("Ausblenden")).getByRole("button", { name: /^Eintrag/ }));
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual([component]));
});

test("a proposed window, without a wall in the preview, is marked in the floor plan from its mesh", async () => {
  const plan = await orderProposals(musterhausBackend(windowSet()));

  await waitFor(() =>
    expect(viewportContent(plan)?.proposed).toEqual([{ entityId: "window-001", proposed: "created" }]),
  );
});

test("each entry is accepted or rejected, an entry with an open dependency is greyed out, and all are decided at once", async () => {
  const backend = musterhausBackend();
  const decide = vi.spyOn(backend, "decideAiEntries");
  await orderProposals(backend);

  const titles = within(await within(chat()).findByRole("list", { name: "Vorschläge der KI" }))
    .getAllByRole("listitem")
    .map((item) => within(item).getByRole("button", { name: /^Eintrag/ }).textContent);
  expect(titles).toEqual([
    "Wand anlegenWand wall-004 erstellt",
    "Einstellungen ändernWand wall-004 geändert",
    "VerschiebenWand wall-002 geändert",
    "LöschenWand wall-003 gelöscht",
  ]);
  expect(within(entry("Einstellungen ändern")).getByRole("button", { name: "Annehmen" })).toBeDisabled();
  expect(within(entry("Einstellungen ändern")).getByRole("button", { name: "Annehmen" })).toHaveAttribute(
    "title",
    "Erst über Eintrag 1 entscheiden",
  );
  expect(
    within(chat()).getByText("Ein neuer Auftrag oder „Projekt schließen“ verwirft die offenen Vorschläge."),
  ).toBeVisible();

  fireEvent.click(within(entry("Wand anlegen")).getByRole("button", { name: "Annehmen" }));
  expect(decide).toHaveBeenLastCalledWith([1], "accept");
  await waitFor(() =>
    expect(within(entry("Einstellungen ändern")).getByRole("button", { name: "Annehmen" })).toBeEnabled(),
  );

  fireEvent.click(within(entry("Verschieben")).getByRole("button", { name: "Ablehnen" }));
  expect(decide).toHaveBeenLastCalledWith([3], "reject");
  await waitFor(() => expect(within(proposals()).getAllByRole("listitem")).toHaveLength(2));

  fireEvent.click(within(chat()).getByRole("button", { name: "Alle annehmen" }));
  expect(decide).toHaveBeenLastCalledWith([2, 4], "accept");
  await waitFor(() =>
    expect(within(chat()).queryByRole("list", { name: "Vorschläge der KI" })).toBeNull(),
  );
});

test("an entry the core still decides about is not sent again, another one is (#501)", async () => {
  const backend = musterhausBackend();
  const decide = vi.spyOn(backend, "decideAiEntries");
  await orderProposals(backend);
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });

  const accept = within(entry("Wand anlegen")).getByRole("button", { name: "Annehmen" });
  fireEvent.click(accept);
  fireEvent.click(accept);
  fireEvent.click(within(entry("Verschieben")).getByRole("button", { name: "Annehmen" }));

  expect(decide.mock.calls).toEqual([
    [[1], "accept"],
    [[3], "accept"],
  ]);
  await waitFor(() => expect(within(proposals()).getAllByRole("listitem")).toHaveLength(2));
});

test("„Alle ablehnen“ rejects every entry and the preview goes", async () => {
  const backend = musterhausBackend();
  const decide = vi.spyOn(backend, "decideAiEntries");
  const plan = await orderProposals(backend);
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });

  fireEvent.click(within(chat()).getByRole("button", { name: "Alle ablehnen" }));

  expect(decide).toHaveBeenLastCalledWith([1, 2, 3, 4], "reject");
  await waitFor(() => expect(viewportContent(plan)?.proposed).toEqual([]));
  expect(within(chat()).queryByRole("list", { name: "Vorschläge der KI" })).toBeNull();
});

/** The texts of the lines of the chat. */
function lineTexts(): string[] {
  return within(within(chat()).getByRole("list", { name: "Verlauf" }))
    .queryAllByRole("listitem")
    .map((line) => line.textContent ?? "");
}

/** A change of the user in the open project: the Schloss of wall-001 in „Bauteile“. */
function changeTheProject(): void {
  fireEvent.click(screen.getByRole("button", { name: "Für KI gesperrt: wall-001" }));
}

test("an entry a change of the user makes invalid is said in the chat, and so is a set that ends by it", async () => {
  const backend = musterhausBackend();
  await orderProposals(backend);
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });
  const checked = openSet();
  checked.entries[2] = {
    ...checked.entries[2],
    status: "blocked",
    acceptable: false,
    changes: [],
    message: "Die Wand wall-002 gibt es nicht",
  };
  const read = vi.spyOn(backend, "aiOpenSet").mockResolvedValue(checked);

  changeTheProject();

  await waitFor(() =>
    expect(lineTexts()).toContain(
      "✗ Eintrag 3 „Verschieben“ ist nach deiner Änderung ungültig: Die Wand wall-002 gibt es nicht",
    ),
  );
  expect(lineTexts().filter((text) => text.startsWith("✗ Eintrag"))).toHaveLength(1);

  read.mockResolvedValue(null);
  changeTheProject();

  await waitFor(() =>
    expect(lineTexts()).toContain(
      "✗ Die Vorschläge der KI sind verfallen: nach deiner Änderung ist keiner mehr gültig.",
    ),
  );
});

test("deciding over the last entry ends the set without a word about lapsing", async () => {
  const backend = musterhausBackend();
  await orderProposals(backend);
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });

  fireEvent.click(within(chat()).getByRole("button", { name: "Alle ablehnen" }));
  await waitFor(() =>
    expect(within(chat()).queryByRole("list", { name: "Vorschläge der KI" })).toBeNull(),
  );
  changeTheProject();
  await screen.findByRole("button", { name: "Für KI gesperrt: wall-001", pressed: true });

  expect(lineTexts().some((text) => text.includes("verfallen"))).toBe(false);
});

test("a Provenance Log the core could not write is said in the chat after the decision", async () => {
  const backend = musterhausBackend();
  const decide = backend.decideAiEntries.bind(backend);
  vi.spyOn(backend, "decideAiEntries").mockImplementation(async (numbers, decision) => {
    const result = await decide(numbers, decision);
    return result.status === "ok"
      ? {
          ...result,
          data: {
            ...result.data,
            notice: "Der Provenance Log konnte nicht geschrieben werden: Zugriff verweigert",
          },
        }
      : result;
  });
  await orderProposals(backend);
  await within(chat()).findByRole("list", { name: "Vorschläge der KI" });

  fireEvent.click(within(chat()).getByRole("button", { name: "Alle ablehnen" }));

  await waitFor(() =>
    expect(lineTexts()).toContain(
      "✗ Der Provenance Log konnte nicht geschrieben werden: Zugriff verweigert",
    ),
  );
});
