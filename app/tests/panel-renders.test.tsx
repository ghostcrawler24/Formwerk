import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi, type MockInstance } from "vitest";

import { App } from "../src/App";
import type { ChangeResult, ErrorMessage, ProjectState, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { requestBranchSwitch } from "../src/workspace/GitBranches";
import { gitPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Eine Änderung rendert nur betroffene Panels (#628, Seam C): Gezählt wird je Panel, wie oft es
 * rendert und wie oft der Kern gefragt wird. Alle Panels sind dabei eingehängt, auch die in Tabs
 * dahinter. Eine Wandänderung rendert unbeteiligte Panels gar
 * nicht und betroffene genau einmal, und keine Frage geht doppelt an den Kern. Umgekehrt fragt
 * jedes Panel nach jeder Änderung neu, die seine Antwort ändern kann, woher sie auch kommt.
 */

const { counted, renders } = await vi.hoisted(() => import("./renderCounts"));

vi.mock("../src/workspace/ProjectActions", async (original) => {
  const module = await original<typeof import("../src/workspace/ProjectActions")>();
  return { ...module, ProjectActions: counted("Topbar", module.ProjectActions) };
});
vi.mock("../src/workspace/ValidationPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/ValidationPanel")>();
  return { ...module, ValidationPanel: counted("Prüfung", module.ValidationPanel) };
});
vi.mock("../src/workspace/Statusbar", async (original) => {
  const module = await original<typeof import("../src/workspace/Statusbar")>();
  return { ...module, Statusbar: counted("Statusleiste", module.Statusbar) };
});
vi.mock("../src/workspace/FindSelectPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/FindSelectPanel")>();
  return { ...module, FindSelectPanel: counted("Suchen & Auswählen", module.FindSelectPanel) };
});
vi.mock("../src/workspace/CommentsPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/CommentsPanel")>();
  return { ...module, CommentsPanel: counted("Kommentare", module.CommentsPanel) };
});
vi.mock("../src/workspace/CommentBubbles", async (original) => {
  const module = await original<typeof import("../src/workspace/CommentBubbles")>();
  return { ...module, CommentBubbles: counted("Kommentar-Blasen", module.CommentBubbles) };
});
vi.mock("../src/workspace/NotesPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/NotesPanel")>();
  return { ...module, NotesPanel: counted("Notizblock", module.NotesPanel) };
});
vi.mock("../src/workspace/IssuesPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/IssuesPanel")>();
  return { ...module, IssuesPanel: counted("Issues", module.IssuesPanel) };
});
vi.mock("../src/workspace/LayersPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/LayersPanel")>();
  return { ...module, LayersPanel: counted("Ebenen", module.LayersPanel) };
});
vi.mock("../src/workspace/SurfaceCatalogPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/SurfaceCatalogPanel")>();
  return {
    ...module,
    SurfaceCatalogPanel: counted("Oberflächen-Katalog", module.SurfaceCatalogPanel),
  };
});
vi.mock("../src/workspace/ComponentListPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/ComponentListPanel")>();
  return { ...module, ComponentListPanel: counted("Bauteile", module.ComponentListPanel) };
});
vi.mock("../src/workspace/AiChatPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/AiChatPanel")>();
  return { ...module, AiChatPanel: counted("KI-Chat", module.AiChatPanel) };
});
vi.mock("../src/workspace/GitPanel", async (original) => {
  const module = await original<typeof import("../src/workspace/GitPanel")>();
  return { ...module, GitPanel: counted("Git", module.GitPanel) };
});

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";

/** The questions to the core that a new state can bring. */
const QUESTIONS = [
  "componentList",
  "parameterList",
  "objectParameters",
  "selectByCriteria",
  "cadAttributes",
  "commentThreads",
  "notes",
  "knownGithubIssues",
  "aiOpenSet",
  "branches",
  "remoteOnGithub",
  "remote",
  "history",
  "workingChanges",
] as const;
type Question = (typeof QUESTIONS)[number];

let asked: Map<Question, MockInstance>;

beforeEach(() => {
  renders.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 from (0, 0) to (2, 0) and wall-002 from (2, 0) to (4, 0). */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
    github: {
      signedIn: true,
      issues: { [ADDRESS]: [{ number: 13, title: "#wall-001 zu dünn", author: "octocat" }] },
    },
  });
  asked = new Map(QUESTIONS.map((name) => [name, vi.spyOn(backend, name)]));
  return backend;
}

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** Lets everything that only waits for answered promises go on. */
const settle = async () => {
  for (let round = 0; round < 3; round += 1) {
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));
  }
};

/** Forgets what was counted so far. */
function reset(): void {
  renders.clear();
  asked.forEach((spy) => spy.mockClear());
}

/** What was asked since {@link reset}, and how often. */
const questions = (): Partial<Record<Question, number>> =>
  Object.fromEntries(
    [...asked].flatMap(([name, spy]) =>
      spy.mock.calls.length === 0 ? [] : [[name, spy.mock.calls.length]],
    ),
  );

const rendered = (): Record<string, number> => Object.fromEntries(renders);

const CENTRE: Metres = { x: 2, y: 0 };

/** Opens Musterhaus and changes it once, so that there is a Rückgängig; nothing is selected. */
async function open(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await screen.findByRole("tab", { name: /^3D · / });
  await settle();
  const clickAt = (point: Metres) => fireEvent.click(plan, clientPoint(plan, point, CENTRE));
  clickAt({ x: 3, y: -0.03125 });
  clickAt({ x: 2.50625, y: 0.1 });
  clickAt({ x: 3.03125, y: -0.51875 });
  await waitFor(() =>
    expect(
      within(screen.getByRole("banner")).getByRole("button", { name: "Rückgängig" }),
    ).toBeEnabled(),
  );
  fireEvent.keyDown(document.body, { key: "Escape" });
  fireEvent.keyDown(document.body, { key: "Escape" });
  await settle();
}

const undoKey = () => fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

/** Lets a change made by `change` arrive in the app, as the answer to the next Rückgängig. */
async function bring(
  backend: MockBackendClient,
  change: () => Promise<Result<ChangeResult, ErrorMessage>>,
): Promise<ChangeResult> {
  const answer = change();
  vi.spyOn(backend, "undo").mockImplementationOnce(() => answer);
  undoKey();
  const result = ok(await answer);
  expect(result.status).toBe("accepted");
  await settle();
  return result;
}

const layerOf = async (backend: MockBackendClient) =>
  ok(await backend.cadAttributes()).find((list) => list.kind === "layer")!.entries[0]!;

/** Every change of another kind, and what of the core's answers it can change. */
const CHANGES: {
  what: string;
  change: (backend: MockBackendClient) => Promise<Result<ChangeResult, ErrorMessage>>;
  asks: readonly Question[];
}[] = [
  {
    what: "a Layer",
    change: async (backend) =>
      backend.changeCadAttributes([
        {
          action: "change",
          id: (await layerOf(backend)).id,
          settings: [{ key: "name", value: "Rohbau" }],
        },
      ]),
    asks: ["cadAttributes", "componentList", "parameterList"],
  },
  {
    what: "a comment",
    change: (backend) => backend.createComment(["wall-001"], "Zu dünn"),
    asks: ["commentThreads"],
  },
  {
    what: "a note",
    change: (backend) => backend.createNote("Fenstermaße", "prüfen"),
    asks: ["notes"],
  },
  {
    what: "a deleted wall",
    change: (backend) => backend.deleteObjects(["wall-002"]),
    asks: ["componentList"],
  },
];

// --- What a wall renders and asks ----------------------------------------------------------------

test("a moved wall renders the topbar, its bubble and the panel Git once, no other panel, and asks for the list once", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await bring(backend, () => backend.createComment(["wall-001"], "Zu dünn"));
  await screen.findByRole("button", { name: /^Kommentar comment/ });
  await settle();
  reset();

  await bring(backend, () => backend.moveObjects(["wall-001"], [0, 1]));

  expect(rendered()).toEqual({ Topbar: 1, Git: 1, "Kommentar-Blasen": 1 });
  expect(questions()).toEqual({ componentList: 1 });
});

test("a deleted wall renders each panel that names the walls once", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await bring(backend, () => backend.createComment(["wall-002"], "Zu dünn"));
  await bring(backend, () => backend.createNote("Wand", "#wall-002"));
  reset();

  await bring(backend, () => backend.deleteObjects(["wall-002"]));
  expect(rendered()).toEqual({
    Topbar: 1,
    Git: 1,
    "Suchen & Auswählen": 1,
    Kommentare: 1,
    Notizblock: 1,
    "Kommentar-Blasen": 1,
    // Once for the list, once by its virtualizer, which then shows other rows.
    Bauteile: 2,
    "KI-Chat": 1,
  });
  expect(questions()).toEqual({ componentList: 1 });
});

test("a selected wall that is moved asks for its values once, and for nothing else beside the list", async () => {
  const backend = musterhausBackend();
  await open(backend);
  const plan = screen.getByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(plan, clientPoint(plan, { x: 1, y: 0.03125 }, CENTRE));
  await within(screen.getByRole("banner")).findByRole("textbox", { name: "Dicke" });
  await settle();
  reset();

  await bring(backend, () => backend.moveObjects(["wall-001"], [0, 1]));

  expect(questions()).toEqual({ componentList: 1, objectParameters: 1 });
});

test("the Issues follow the components, and a moved wall neither asks for them nor renders them", async () => {
  const backend = musterhausBackend();
  await open(backend);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  fireEvent.click(await screen.findByRole("tab", { name: "Issues" }));
  await screen.findByRole("list", { name: "Issues" });
  // Until the Remote it was connected to is asked for.
  await bring(backend, () => backend.moveObjects(["wall-001"], [0, 1]));
  reset();

  await bring(backend, () => backend.moveObjects(["wall-001"], [0, 1]));
  expect(questions().knownGithubIssues).toBeUndefined();
  expect(questions().remoteOnGithub).toBeUndefined();
  expect(rendered().Issues).toBeUndefined();

  await bring(backend, () => backend.deleteObjects(["wall-001"]));
  expect(questions().knownGithubIssues).toBe(1);
  expect(rendered().Issues).toBe(1);
});

test("a Model Commit brings a state, with which what shows commits is asked for once", async () => {
  const backend = musterhausBackend();
  await open(backend);
  await within(gitPanel()).findByRole("list", { name: "Working Changes" });
  reset();

  fireEvent.change(within(gitPanel()).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Zweite Wand" },
  });
  fireEvent.click(within(gitPanel()).getByRole("button", { name: "Commit" }));

  await within(gitPanel()).findByText("Keine Working Changes seit dem letzten Commit.");
  await settle();
  expect(questions()).toMatchObject({ branches: 1, history: 1, remote: 1 });
  expect(questions().workingChanges).toBeUndefined();
});

// --- What has to be asked anew -------------------------------------------------------------------

test.each(CHANGES)(
  "$what, and its Rückgängig, asks anew for all that can be another answer then, once",
  async ({ change, asks }) => {
    const backend = musterhausBackend();
    await open(backend);

    reset();
    const answer = change(backend);
    await answer;
    asked.forEach((spy) => spy.mockClear());
    await bring(backend, () => answer);
    expect(questions()).toEqual(Object.fromEntries(asks.map((name) => [name, 1])));

    reset();
    undoKey();
    await settle();
    expect(questions()).toEqual(Object.fromEntries(asks.map((name) => [name, 1])));
  },
);

/** Changes behind the back of the app everything a panel shows. */
async function changeAll(backend: MockBackendClient): Promise<ProjectState> {
  for (const { change } of CHANGES) {
    ok(await change(backend));
  }
  return ok(await backend.projectState());
}

/** The ways a state comes that says nothing of what changed. */
const ARRIVALS: {
  how: string;
  arrive: (backend: MockBackendClient, state: ProjectState) => void;
}[] = [
  {
    // A change by hand in the project folder comes with it, and so does what the AI changed.
    how: "Aktualisieren",
    arrive: () =>
      void fireEvent.click(within(gitPanel()).getByRole("button", { name: "Aktualisieren" })),
  },
  {
    how: "a switch of the branch",
    arrive: (backend, state) => {
      vi.spyOn(backend, "switchBranch").mockResolvedValueOnce({ status: "ok", data: state });
      requestBranchSwitch("main", () => {});
    },
  },
  {
    how: "a Pull",
    arrive: (backend, state) => {
      vi.spyOn(backend, "pullRemote").mockResolvedValueOnce({
        status: "ok",
        data: { kind: "fastForwarded", project: state, moved: [] },
      } as unknown as Awaited<ReturnType<MockBackendClient["pullRemote"]>>);
      fireEvent.click(within(gitPanel()).getByRole("button", { name: "Pull" }));
    },
  },
];

test.each(ARRIVALS)("after $how every panel shows the new state", async ({ arrive }) => {
  const backend = musterhausBackend();
  await open(backend);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await screen.findByRole("tab", { name: "Issues" });
  const push = within(gitPanel()).getByRole("button", { name: "Push" });
  await waitFor(() => expect(push).toBeEnabled());
  fireEvent.click(push);
  await waitFor(() =>
    expect(within(gitPanel()).getByRole("button", { name: "Pull" })).toBeEnabled(),
  );
  await settle();
  const state = await changeAll(backend);
  reset();

  arrive(backend, state);
  await screen.findByText("Zu dünn");
  await settle();

  expect(questions()).toMatchObject({
    componentList: 1,
    cadAttributes: 1,
    commentThreads: 1,
    notes: 1,
    remoteOnGithub: 1,
    branches: 1,
    remote: 1,
    history: 1,
  });
  expect(questions().workingChanges).toBeUndefined();
  expect(screen.getByText("Fenstermaße")).toBeInTheDocument();
  // The Layer by its new name in „Suchen & Auswählen“, whose tab is behind the one of Git.
  const hidden = true;
  fireEvent.click(screen.getByRole("button", { name: "Kriterium hinzufügen", hidden }));
  fireEvent.change(screen.getAllByRole("combobox", { name: "Feld", hidden })[0]!, {
    target: { value: "layer" },
  });
  expect(screen.getByRole("option", { name: "Rohbau", hidden })).toBeInTheDocument();
  const list = await screen.findByRole("region", { name: "Bauteile", hidden });
  expect(await within(list).findByText("wall-001")).toBeInTheDocument();
  expect(within(list).queryByText("wall-002")).toBeNull();
});
