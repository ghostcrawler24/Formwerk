import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState, WorkingChange, WorkingChanges } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Das Panel Git (#357) links im Tab „Git“, die Ebenen im Tab „Panels“. Sein erster Teil sind
// die Working Changes: die Change Entries seit dem letzten Commit, benannt nach Bauteilen, mit
// dem Prüfzeichen und dem Buchstaben N/G/L (#374, wie Source Control in VS Code), die Parameter
// vorher → nachher erst aufgeklappt; ein Klick wählt das Bauteil aus, und nach jeder Änderung,
// Rückgängig und Wiederholen lädt die Liste neu. Darüber das Commit-Formular.
// Seit #376 wie Source Control in VS Code: oben der Branch-Knopf, dann Changes, ein Trenner und
// der Verlauf mit seiner Kopfzeile (Aktualisieren, Neuer Branch); der Trenner stellt die Höhe
// des Verlaufs, und die bleibt über einen Neustart.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The project Musterhaus with the walls wall-001 on y = 0 and wall-002 on y = 3, each 4 m
 * along x, as last committed (the folder has no Working Changes).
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

/** On the body of wall-002, beside its axis, in the plan of {@link musterhaus}. */
const ON_WALL_002: Metres = { x: 2, y: 2.96 };

/** The middle of the view in {@link musterhaus}. */
const CENTRE: Metres = { x: 2, y: 1.5 };

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

/** What a state says of its Working Changes (#629). */
type OfWorkingChanges = Pick<ProjectState, "workingChanges" | "workingChangesFailure">;

/** From now on each state `backend` opens or gives anew says `changes` of its Working Changes. */
function stateWith(backend: MockBackendClient, changes: OfWorkingChanges): void {
  const { openProject, projectState } = backend;
  const said = (answer: Awaited<ReturnType<typeof projectState>>) =>
    answer.status === "ok"
      ? {
          ...answer,
          data: {
            ...answer.data,
            workingChanges: undefined,
            workingChangesFailure: undefined,
            ...changes,
          },
        }
      : answer;
  vi.spyOn(backend, "openProject").mockImplementation(async (...args) =>
    said(await openProject.apply(backend, args)),
  );
  vi.spyOn(backend, "projectState").mockImplementation(async () =>
    said(await projectState.apply(backend)),
  );
}

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The list „Working Changes“ of the panel Git, once it is there. */
function workingChangesList(): Promise<HTMLElement> {
  const panel = screen.getByRole("region", { name: "Git" });
  return within(panel).findByRole("list", { name: "Working Changes" });
}

/** The entries of the Working Changes as the texts of their titles. */
async function entryTitles(): Promise<string[]> {
  const list = await workingChangesList();
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.querySelector(".git-change-title")?.textContent ?? "");
}

/** Working Changes as the core gives them: a wall with a new height, a new window, a deletion. */
const WORKING_CHANGES: WorkingChanges = {
  entries: [
    {
      entityId: "wall-001",
      entityKind: "object3d",
      name: "Wand",
      operation: "updated",
      hostId: null,
      parameters: [
        {
          path: "parameters.height",
          label: "Höhe",
          kind: "length",
          before: { state: "set", value: 2.8 },
          after: { state: "set", value: 3 },
        },
        {
          path: "parameters.assemblyRef",
          label: "Aufbau",
          kind: "cadAttribute",
          before: { state: "missing" },
          after: { state: "set", value: null },
        },
      ],
      validation: "warning",
    },
    {
      entityId: "window-001",
      entityKind: "object3d",
      name: "Fenster",
      operation: "created",
      hostId: "wall-001",
      parameters: [],
      validation: "error",
    },
    {
      entityId: "wall-003",
      entityKind: "object3d",
      name: "Wand",
      operation: "deleted",
      hostId: null,
      parameters: [],
      validation: "valid",
    },
  ],
};

test("the panel Git stands at the left in its tab „Git“, chosen first, and the Ebenen in the tab „Panels“", async () => {
  await openPlan(musterhausBackend());

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  const tabs = within(left).getAllByRole("tab");
  expect(tabs.map((tab) => tab.textContent)).toEqual(["Git", "Panels"]);
  expect(within(left).getByRole("tab", { name: "Git" })).toHaveAttribute("aria-selected", "true");
  expect(screen.getByRole("region", { name: "Git" })).toBeVisible();
  // One head per section, as in VS Code: no head „Working Changes“ above „Changes“ (#376).
  expect(
    within(screen.getByRole("region", { name: "Git" })).getByRole("button", { name: "Verlauf" }),
  ).toHaveAttribute("aria-expanded", "true");
  expect(
    within(screen.getByRole("region", { name: "Git" })).queryByRole("button", {
      name: "Working Changes",
    }),
  ).toBeNull();

  fireEvent.click(within(left).getByRole("tab", { name: "Panels" }));
  expect(screen.getByRole("region", { name: "Ebenen" })).toBeVisible();
});

test("a panel alone in its tab shows no head but keeps its name; panels sharing a tab keep theirs (#427)", async () => {
  await openPlan(musterhausBackend());

  const git = screen.getByRole("region", { name: "Git" });
  expect(within(git).queryByRole("heading", { name: "Git" })).toBeNull();
  expect(git).toHaveAccessibleName("Git");

  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  fireEvent.click(within(left).getByRole("tab", { name: "Panels" }));
  expect(within(screen.getByRole("region", { name: "Ebenen" })).getByRole("heading", { name: "Ebenen" })).toBeVisible();

  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("tab", { name: "KI", selected: true })).toBeVisible();
  expect(within(screen.getByRole("region", { name: "KI" })).getByRole("heading", { name: "KI" })).toBeVisible();
});

test("the Working Changes list each component with its parameters before → after and the check, and a click selects it in the view", async () => {
  const backend = musterhausBackend();
  stateWith(backend, { workingChanges: WORKING_CHANGES });
  const plan = await openPlan(backend);

  await waitFor(async () =>
    expect(await entryTitles()).toEqual([
      "Wand wall-001",
      "Fenster window-001 in wall-001",
      "Wand wall-003",
    ]),
  );
  const list = await workingChangesList();
  const [wall, window, deleted] = within(list)
    .getAllByRole("listitem")
    .filter((item) => item.parentElement === list);
  // The parameters show only once the arrow unfolds the row.
  expect(within(wall).queryByRole("list", { name: "Parameter von wall-001" })).toBeNull();
  const arrow = within(wall).getByRole("button", { name: "Parameter von wall-001" });
  expect(arrow).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(arrow);
  expect(arrow).toHaveAttribute("aria-expanded", "true");
  expect(
    within(within(wall).getByRole("list", { name: "Parameter von wall-001" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual(["Höhe: 2.80 → 3.00", "Aufbau: fehlt → null"]);
  fireEvent.click(arrow);
  expect(within(wall).queryByRole("list", { name: "Parameter von wall-001" })).toBeNull();

  // The check as a sign with its word as the tooltip, the kind of change as a letter.
  expect(within(wall).getByRole("img", { name: "Warnung" })).toHaveAttribute("title", "Warnung");
  expect(within(window).getByRole("img", { name: "Fehler" })).toHaveAttribute("title", "Fehler");
  expect(within(deleted).getByRole("img", { name: "Gültig" })).toHaveAttribute("title", "Gültig");
  expect(within(wall).getByRole("img", { name: "geändert" })).toHaveTextContent("G");
  expect(within(window).getByRole("img", { name: "neu" })).toHaveTextContent("N");
  expect(within(deleted).getByRole("img", { name: "gelöscht" })).toHaveTextContent("L");
  // Only a row with parameters has an arrow, and a deleted component is nowhere to be selected.
  expect(within(window).getAllByRole("button")).toHaveLength(1);
  expect(within(deleted).queryByRole("button")).toBeNull();

  fireEvent.click(within(wall).getByRole("button", { name: "Wand wall-001" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]));
});

/** Working Changes of #375: a moved wall, a longer one, new connections and unknown values. */
const PLACEMENT_CHANGES: WorkingChanges = {
  entries: [
    {
      entityId: "wall-001",
      entityKind: "object3d",
      name: "Wand",
      operation: "updated",
      hostId: null,
      parameters: [
        {
          path: "references.connections.end",
          label: "Anschluss Ende",
          kind: "connection",
          before: { state: "missing" },
          after: { state: "set", value: [{ wallRef: "wall-006", end: "body" }] },
        },
        {
          path: "references.connections",
          label: "Anschlüsse",
          kind: "connections",
          before: { state: "missing" },
          after: {
            state: "set",
            value: {
              start: [{ wallRef: "wall-004", end: "start" }],
              body: [{ wallRef: "wall-005", end: "end" }],
            },
          },
        },
        {
          path: "placement.axis",
          label: "Achse",
          kind: "axis",
          before: {
            state: "set",
            value: [
              [-3.1100000000000003, -0.4000000000000001, 0],
              [1.09, -0.4000000000000001, 0],
            ],
          },
          after: {
            state: "set",
            value: [
              [-2.79, -0.4, 0],
              [1.4100000000000001, -0.4, 0],
            ],
          },
        },
        {
          path: "placement.cutouts",
          before: { state: "set", value: [] },
          after: {
            state: "set",
            value: [
              [
                { point: [0, 0], bulge: 0 },
                { point: [1, 0], bulge: 0 },
              ],
            ],
          },
        },
        {
          path: "parameters.extra",
          before: { state: "missing" },
          after: { state: "set", value: { factor: 0.30000000000000004, scale: [1, 2.5] } },
        },
      ],
      validation: "valid",
    },
    {
      entityId: "wall-002",
      entityKind: "object3d",
      name: "Wand",
      operation: "updated",
      hostId: null,
      parameters: [
        {
          path: "placement.axis",
          label: "Achse",
          kind: "axis",
          before: {
            state: "set",
            value: [
              [0, 3, 0],
              [4.2, 3, 0],
            ],
          },
          after: {
            state: "set",
            value: [
              [0, 3, 0],
              [3.8000000000000003, 3, 0],
            ],
          },
        },
      ],
      validation: "valid",
    },
  ],
};

test("the axis in metres with two decimals, the connections as text and other values shortened, never as JSON (#375)", async () => {
  const backend = musterhausBackend();
  stateWith(backend, { workingChanges: PLACEMENT_CHANGES });
  await openPlan(backend);
  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-001", "Wand wall-002"]));
  const list = await workingChangesList();
  const parameters = (entityId: string) => {
    fireEvent.click(within(list).getByRole("button", { name: `Parameter von ${entityId}` }));
    return within(within(list).getByRole("list", { name: `Parameter von ${entityId}` }))
      .getAllByRole("listitem")
      .map((item) => item.textContent);
  };

  expect(parameters("wall-001")).toEqual([
    "Anschluss Ende: keiner → an wall-006 (Körper)",
    "Anschlüsse: keine → Anfang an wall-004 (Anfang); Körper an wall-005 (Ende)",
    "Achse: (-3.11, -0.40) – (1.09, -0.40) → (-2.79, -0.40) – (1.41, -0.40)",
    "placement.cutouts: leer → 1 Eintrag",
    "parameters.extra: fehlt → factor: 0.3, scale: (1, 2.5)",
  ]);
  // Only the end that moved, when the other stays.
  expect(parameters("wall-002")).toEqual(["Achse Ende: (4.20, 3.00) → (3.80, 3.00)"]);
  for (const item of within(list).getAllByRole("listitem")) {
    expect(item.textContent).not.toMatch(/[[\]{}"]/);
  }
});

test("the Working Changes load anew after a change, Rückgängig and Wiederholen", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const panel = screen.getByRole("region", { name: "Git" });
  await within(panel).findByText("Keine Working Changes seit dem letzten Commit.");

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });

  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002"]));

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await within(panel).findByText("Keine Working Changes seit dem letzten Commit.");

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });
  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002"]));
});

test("a Saved View stands in the Working Changes by its name", async () => {
  const backend = musterhausBackend();
  stateWith(backend, {
    workingChanges: {
      entries: [
        {
          entityId: "saved-view-001",
          entityKind: "savedView",
          name: "Saved View Umbau 1:50",
          operation: "created",
          hostId: null,
          parameters: [],
          validation: "valid",
        },
      ],
    },
  });
  await openPlan(backend);

  await waitFor(async () => expect(await entryTitles()).toEqual(["Saved View Umbau 1:50"]));
});

test("a CAD Attribute stands in the Working Changes by its name with its field, and a click selects nothing", async () => {
  const backend = musterhausBackend();
  stateWith(backend, {
    workingChanges: {
      entries: [
        {
          entityId: "layer-001",
          entityKind: "cadAttribute",
          name: "Layer Wand",
          operation: "updated",
          hostId: null,
          parameters: [
            {
              path: "locked",
              label: "Gesperrt",
              kind: "switch",
              before: { state: "set", value: false },
              after: { state: "set", value: true },
            },
          ],
          validation: "valid",
        },
        {
          entityId: "pen-set-001/pen-3",
          entityKind: "cadAttribute",
          name: "Stift 3 von Stiftset Standard",
          operation: "updated",
          hostId: null,
          parameters: [
            {
              path: "color",
              before: { state: "set", value: "#222222" },
              after: { state: "set", value: "#ff0000" },
            },
          ],
          validation: "valid",
        },
      ],
    },
  });
  const plan = await openPlan(backend);

  await waitFor(async () =>
    expect(await entryTitles()).toEqual(["Layer Wand", "Stift 3 von Stiftset Standard"]),
  );
  const list = await workingChangesList();
  fireEvent.click(within(list).getByRole("button", { name: "Parameter von layer-001" }));
  expect(
    within(within(list).getByRole("list", { name: "Parameter von layer-001" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent),
  ).toEqual(["Gesperrt: aus → an"]);

  // Nothing to click but the arrows, and nothing selected in the view.
  fireEvent.click(within(list).getByText("Layer Wand"));
  expect(viewportContent(plan)?.highlightedIds ?? []).toEqual([]);
});

test("„Changes“ shows the number of entries and folds the list in and out", async () => {
  const backend = musterhausBackend();
  stateWith(backend, { workingChanges: WORKING_CHANGES });
  await openPlan(backend);
  const panel = screen.getByRole("region", { name: "Git" });

  const head = await within(panel).findByRole("button", { name: /^Changes/ });
  expect(head).toHaveTextContent("Changes3");
  expect(head).toHaveAttribute("aria-expanded", "true");
  const list = await workingChangesList();
  expect(list).toBeVisible();

  fireEvent.click(head);
  expect(head).toHaveAttribute("aria-expanded", "false");
  expect(list).not.toBeVisible();

  fireEvent.click(head);
  expect(list).toBeVisible();
});

/** The fields and the button of the commit form in the panel Git. */
function commitForm(): { title: HTMLElement; description: HTMLElement; commit: HTMLElement } {
  const panel = screen.getByRole("region", { name: "Git" });
  return {
    title: within(panel).getByRole("textbox", { name: "Titel" }),
    description: within(panel).getByRole("textbox", { name: "Beschreibung" }),
    commit: within(panel).getByRole("button", { name: "Commit" }),
  };
}

test("the panel commits from its fields with the title and the description, and the fields are empty after it", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), workingChanges: true } },
  });
  const modelCommit = vi.spyOn(backend, "modelCommit");
  await openPlan(backend);
  const { title, description, commit } = commitForm();

  // Without a title the core makes no commit and says why; the fields keep what was typed.
  fireEvent.change(description, { target: { value: "Vier Meter lang." } });
  fireEvent.change(title, { target: { value: "  " } });
  fireEvent.click(commit);
  expect(
    await within(screen.getByRole("region", { name: "Git" })).findByRole("alert"),
  ).toHaveTextContent("Ein Model Commit braucht einen Titel.");
  expect(description).toHaveValue("Vier Meter lang.");

  fireEvent.change(title, { target: { value: "Erste Wand" } });
  expect(commit).toBeEnabled();
  fireEvent.click(commit);

  await waitFor(() => expect(title).toHaveValue(""));
  expect(description).toHaveValue("");
  expect(modelCommit).toHaveBeenLastCalledWith("Erste Wand", "Vier Meter lang.");
  expect(await within(screen.getByRole("region", { name: "Git" })).findByRole("status")).toHaveTextContent(
    "Model Commit „Erste Wand“ erstellt.",
  );
});

test("a refused commit keeps the fields and shows the message of the core under the button", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "modelCommit").mockResolvedValue({
    status: "error",
    error: { message: "Keine Änderungen" },
  } as never);
  await openPlan(backend);
  const { title, commit } = commitForm();

  fireEvent.change(title, { target: { value: "Erste Wand" } });
  fireEvent.click(commit);

  expect(
    await within(screen.getByRole("region", { name: "Git" })).findByRole("alert"),
  ).toHaveTextContent("Keine Änderungen");
  expect(title).toHaveValue("Erste Wand");
  expect(commit).toBeEnabled();
});

test("while the project has an error the button stays disabled, and the reason is its tooltip", async () => {
  const project = musterhaus();
  project.diagnostics = [
    {
      severity: "error",
      entityId: "wall-001",
      recordPath: "objects/wall-001.json",
      message: "wall axis must have a length greater than zero",
    },
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
  const modelCommit = vi.spyOn(backend, "modelCommit");
  await openPlan(backend);
  const { title, commit } = commitForm();

  fireEvent.change(title, { target: { value: "Erste Wand" } });

  await waitFor(() => expect(commit).toBeDisabled());
  expect(commit).toHaveAttribute("title", "Kein Model Commit möglich: Das Projekt hat 1 Fehler.");
  fireEvent.submit(title.closest("form") as HTMLFormElement);
  expect(modelCommit).not.toHaveBeenCalled();
});

test("the button takes why no commit can be made from the Working Changes of the core", async () => {
  const backend = musterhausBackend();
  stateWith(backend, { workingChanges: { entries: [], commitBlocked: "Der Kern sagt nein." } });
  await openPlan(backend);
  const { title, commit } = commitForm();

  fireEvent.change(title, { target: { value: "Erste Wand" } });

  await waitFor(() => expect(commit).toHaveAttribute("title", "Der Kern sagt nein."));
  expect(commit).toBeDisabled();
});

/** The section „Verlauf“ of the panel Git (#376). */
function historySection(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Verlauf",
  });
}

test("the head „Verlauf“ folds the history in and out like „Changes“, and the separator goes with it", async () => {
  await openPlan(musterhausBackend());
  const panel = screen.getByRole("region", { name: "Git" });
  const head = within(historySection()).getByRole("button", { name: "Verlauf" });
  const list = await within(historySection()).findByRole("list", { name: "Verlauf" });
  expect(head).toHaveClass("git-section-head");
  expect(within(panel).getByRole("separator", { name: "Höhe des Verlaufs" })).toBeVisible();
  // The same grip of three dots as the separators of the side panels (#429).
  expect(
    within(panel)
      .getByRole("separator", { name: "Höhe des Verlaufs" })
      .querySelectorAll(".separator-grip > span"),
  ).toHaveLength(3);

  fireEvent.click(head);

  expect(head).toHaveAttribute("aria-expanded", "false");
  expect(list).not.toBeVisible();
  expect(within(panel).queryByRole("separator", { name: "Höhe des Verlaufs" })).toBeNull();

  fireEvent.click(head);
  expect(list).toBeVisible();
});

test("„Aktualisieren“ in the head of the history loads the Working Changes, the branches and the history anew", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await within(historySection()).findByRole("list", { name: "Verlauf" });
  await within(screen.getByRole("region", { name: "Git" })).findByRole("button", {
    name: /^Aktueller Branch: /,
  });
  const projectState = vi.spyOn(backend, "projectState");
  const branches = vi.spyOn(backend, "branches");
  const history = vi.spyOn(backend, "history");

  fireEvent.click(within(historySection()).getByRole("button", { name: "Aktualisieren" }));

  await waitFor(() => {
    expect(history).toHaveBeenCalled();
    expect(branches).toHaveBeenCalled();
  });
  await settled();
  expect(projectState).toHaveBeenCalledTimes(1);
});

/** Lets every request that is under way be answered, and what follows it be asked for. */
async function settled(): Promise<void> {
  await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
}

/** Whether the history marks the newest commit with the Working Changes. */
function markedInHistory(): boolean {
  return within(historySection()).queryByText("Working Changes") !== null;
}

test("the list and the history show the Working Changes that come with the state, and nobody asks the core for them (#629)", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        history: [
          {
            id: "a1",
            parents: [],
            title: "Erster Stand",
            description: "",
            warnings: [],
            author: "Erika Mustermann",
            time: 1_700_000_000,
            branches: ["main"],
          },
        ],
      },
    },
  });
  const asked = vi.spyOn(backend, "workingChanges");
  const plan = await openPlan(backend);
  await within(screen.getByRole("region", { name: "Git" })).findByText(
    "Keine Working Changes seit dem letzten Commit.",
  );
  await settled();
  expect(markedInHistory()).toBe(false);

  // A change: both parts show the answer of the new state.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002"]));
  await waitFor(() => expect(markedInHistory()).toBe(true));

  // A Model Commit, which changes nothing in the model.
  const { title, commit } = commitForm();
  fireEvent.change(title, { target: { value: "Wand weg" } });
  fireEvent.click(commit);
  await within(screen.getByRole("region", { name: "Git" })).findByText(
    "Keine Working Changes seit dem letzten Commit.",
  );
  await waitFor(() => expect(markedInHistory()).toBe(false));

  // Edited by hand in the folder: the state read anew has it, although nothing else is new.
  stateWith(backend, { workingChanges: WORKING_CHANGES });
  fireEvent.click(within(historySection()).getByRole("button", { name: "Aktualisieren" }));
  await workingChangesList();
  await waitFor(() => expect(markedInHistory()).toBe(true));
  await settled();
  expect(asked).not.toHaveBeenCalled();
});

test("without the Working Changes the panel says why, and the project can be changed all the same (#629)", async () => {
  const backend = musterhausBackend();
  const message = "Der letzte Commit in „C:\\Projekte\\Musterhaus“ ließ sich nicht lesen.";
  stateWith(backend, { workingChangesFailure: message });
  const plan = await openPlan(backend);
  const panel = screen.getByRole("region", { name: "Git" });

  expect(await within(panel).findByText(message)).toBeVisible();
  expect(within(panel).queryByRole("list", { name: "Working Changes" })).toBeNull();
  expect(markedInHistory()).toBe(false);

  // The next state has them again.
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(async () => expect(await entryTitles()).toEqual(["Wand wall-002"]));
  expect(within(panel).queryByText(message)).toBeNull();
});

test("„Neuer Branch…“ in the head of the history opens the dialog „Neuer Branch“", async () => {
  await openPlan(musterhausBackend());

  fireEvent.click(within(historySection()).getByRole("button", { name: "Neuer Branch…" }));

  expect(await screen.findByRole("dialog", { name: "Neuer Branch" })).toBeInTheDocument();
});

test("dragging the separator makes the history higher or lower, and the height stays after a restart", async () => {
  await openPlan(musterhausBackend());
  const separator = within(screen.getByRole("region", { name: "Git" })).getByRole("separator", {
    name: "Höhe des Verlaufs",
  });
  const before = Number(separator.getAttribute("aria-valuenow"));
  expect(before).toBeGreaterThan(0);

  // Up by 50 px: the history below it grows by as much.
  fireEvent.pointerDown(separator, { clientY: 300, pointerId: 1, button: 0 });
  fireEvent.pointerMove(document, { clientY: 250, pointerId: 1 });
  fireEvent.pointerUp(document, { clientY: 250, pointerId: 1 });

  expect(separator).toHaveAttribute("aria-valuenow", String(before + 50));
  const body = historySection().querySelector<HTMLElement>(".git-section-body");
  expect(body?.style.height).toBe(`${before + 50}px`);

  // Down with the keyboard, 10 px a step.
  fireEvent.keyDown(separator, { key: "ArrowDown" });
  expect(separator).toHaveAttribute("aria-valuenow", String(before + 40));

  cleanup();
  await openPlan(musterhausBackend());

  expect(
    within(screen.getByRole("region", { name: "Git" })).getByRole("separator", {
      name: "Höhe des Verlaufs",
    }),
  ).toHaveAttribute("aria-valuenow", String(before + 40));
});

/** A deletion as the core gives it, `hostId` for what sat in another component. */
function deletion(entityId: string, name: string, hostId: string | null): WorkingChange {
  return {
    entityId,
    entityKind: "object3d",
    name,
    operation: "deleted",
    hostId,
    parameters: [],
    validation: "valid",
  };
}

/** The titles of the rows of `list`, each with those nested under it. */
function nestedTitles(list: HTMLElement): unknown[] {
  return [...list.children].map((item) => {
    const nested = item.querySelector<HTMLElement>(":scope > ul.git-changes-subblocks");
    return [
      item.querySelector(".git-change-title")?.textContent,
      ...(nested === null ? [] : nestedTitles(nested)),
    ];
  });
}

test("each level deleted with a wall is a row of its own, indented under its host (#641)", async () => {
  const backend = musterhausBackend();
  const entries: WorkingChange[] = [
    { ...deletion("wall-002", "Wand", null), operation: "updated" },
    // In the order of the core, by the paths of the records.
    deletion("freeform-001", "Freiform", "window-001"),
    deletion("freeform-002", "Freiform", "freeform-001"),
    deletion("wall-001", "Wand", null),
    deletion("window-001", "Fenster", "wall-001"),
    // Its wall is still there.
    deletion("window-002", "Fenster", "wall-002"),
  ];
  stateWith(backend, { workingChanges: { entries } });
  await openPlan(backend);
  const list = await workingChangesList();

  await waitFor(() =>
    expect(nestedTitles(list)).toEqual([
      ["Wand wall-002"],
      [
        "Wand wall-001",
        [
          "Fenster window-001 in wall-001",
          [
            "Freiform freeform-001 in window-001",
            ["Freiform freeform-002 in freeform-001"],
          ],
        ],
      ],
      ["Fenster window-002 in wall-002"],
    ]),
  );
  const levels = within(list)
    .getAllByRole("listitem")
    .map((item) => item.getAttribute("aria-level"));
  expect(levels).toEqual(["1", "1", "2", "3", "4", "1"]);
  // The head counts every one.
  expect(screen.getByRole("button", { name: /^Changes/ })).toHaveTextContent("6");
});
