import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { HistoryCommit, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { HISTORY_PAGE_SIZE } from "../src/workspace/GitHistory";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Der Verlauf (#362): der Teil „Verlauf“ im Panel Git zeigt eine Zeile je Commit mit Titel,
// Autor und Zeit, die Namen der Branches an ihren Commits, aufgeklappt Beschreibung und
// Warnungen; die Working Changes stehen als Markierung über dem neuesten Commit des aktuellen
// Branch; „Branch hier anlegen“ legt einen Branch ab einem Commit an und wechselt auf ihn;
// Seiten laden nach.

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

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

/** A commit of a seeded history. */
function commit(
  id: string,
  title: string,
  parents: string[],
  more: Partial<HistoryCommit> = {},
): HistoryCommit {
  return {
    id,
    parents,
    title,
    description: "",
    warnings: [],
    author: "Erika Mustermann",
    time: 1_700_000_000,
    branches: [],
    ...more,
  };
}

/** Musterhaus with `history`, the newest commit first. */
function backendWith(history: HistoryCommit[]): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), history } },
  });
}

/** A fork that was merged: `main` merges `variante` after a commit of its own. */
const MERGED: HistoryCommit[] = [
  commit("e", "Merge variante in main", ["d", "c"], { branches: ["main"] }),
  commit("d", "Auf main weiter", ["b"]),
  commit("c", "Variante gezeichnet", ["b"], {
    description: "Die Wand ist höher.\nDas Fenster rückt.",
    warnings: ["window-001: reicht über die Wand"],
    branches: ["variante"],
  }),
  commit("b", "Erste Wand", ["a"]),
  commit("a", "Projekt angelegt", []),
];

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The part „Verlauf“ of the panel Git. */
function historyPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Verlauf",
  });
}

/** The rows of the history, one text each: the title, the branch names at it, author. */
async function listedCommits(): Promise<string[]> {
  const list = await within(historyPart()).findByRole("list", { name: "Verlauf" });
  return within(list)
    .getAllByRole("listitem", {})
    .filter((item) => item.classList.contains("git-commit-item"))
    .map((item) => item.textContent ?? "");
}

test("every commit is a row with title, author and the names of the branches at it", async () => {
  await openPlan(backendWith(MERGED));

  await waitFor(async () =>
    expect(await listedCommits()).toEqual([
      expect.stringMatching(/^Merge variante in mainmainErika Mustermann, /),
      expect.stringMatching(/^Auf main weiterErika Mustermann, /),
      expect.stringMatching(/^Variante gezeichnetvarianteErika Mustermann, /),
      expect.stringMatching(/^Erste WandErika Mustermann, /),
      expect.stringMatching(/^Projekt angelegtErika Mustermann, /),
    ]),
  );
});

test("a click unfolds the description and the warnings of a commit, and folds them again", async () => {
  await openPlan(backendWith(MERGED));
  const head = await within(historyPart()).findByRole("button", {
    name: "Variante gezeichnet",
  });
  expect(head).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText("window-001: reicht über die Wand")).toBeNull();

  fireEvent.click(head);

  expect(head).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByText(/Die Wand ist höher\./)).toBeInTheDocument();
  const warnings = within(historyPart()).getByRole("list", { name: "Warnungen" });
  expect(within(warnings).getByText("window-001: reicht über die Wand")).toBeInTheDocument();

  fireEvent.click(head);

  expect(head).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText("window-001: reicht über die Wand")).toBeNull();
});

test("a merge commit with two parents draws a line to each of them", async () => {
  await openPlan(backendWith(MERGED));
  await waitFor(async () => expect(await listedCommits()).toHaveLength(5));

  const list = within(historyPart()).getByRole("list", { name: "Verlauf" });
  const rows = list.querySelectorAll(".git-commit-item");
  // The merge commit: a line from its node straight down to the parent in its lane, and a
  // curve to the lane of the other parent, which goes on straight down.
  const merge = rows[0]?.querySelector("svg");
  const down = [...(merge?.querySelectorAll("line") ?? [])];
  expect(down.map((line) => [line.getAttribute("x2"), line.getAttribute("y2")])).toEqual([
    ["6", "100%"],
    ["18", "100%"],
  ]);
  const curves = [...(merge?.querySelectorAll("path") ?? [])];
  expect(curves.map((curve) => curve.getAttribute("d"))).toEqual([expect.stringMatching(/ 18 30$/)]);
  expect(merge?.querySelectorAll("circle")).toHaveLength(1);
});

test("the lines of a row end where those of the next row begin, so they join without a gap", async () => {
  await openPlan(backendWith(MERGED));
  await waitFor(async () => expect(await listedCommits()).toHaveLength(5));

  const rows = [...within(historyPart()).getByRole("list", { name: "Verlauf" }).children];
  // The lanes whose line leaves the bottom edge of a row (an unfolded commit makes it taller,
  // so the SVG ends at `100%`) are those whose line starts at the top edge of the next one.
  const bottoms = (row: Element) =>
    [...row.querySelectorAll("svg line")]
      .filter((line) => line.getAttribute("y2") === "100%")
      .map((line) => line.getAttribute("x2"))
      .sort();
  const tops = (row: Element) =>
    [
      ...[...row.querySelectorAll("svg line")]
        .filter((line) => line.getAttribute("y1") === "0")
        .map((line) => line.getAttribute("x1")),
      ...[...row.querySelectorAll("svg path")]
        .map((path) => /^M (\d+) 0 /.exec(path.getAttribute("d") ?? "")?.[1])
        .filter((x) => x !== undefined),
    ].sort();
  expect(rows).toHaveLength(5);
  for (let index = 0; index + 1 < rows.length; index += 1) {
    expect(bottoms(rows[index]!), `rows ${index} and ${index + 1}`).toEqual(
      tops(rows[index + 1]!),
    );
  }
});

test("the Working Changes stand above the newest commit of the current branch", async () => {
  const backend = backendWith(MERGED);
  const plan = await openPlan(backend);
  await waitFor(async () => expect(await listedCommits()).toHaveLength(5));
  expect(within(historyPart()).queryByText("Working Changes")).toBeNull();

  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));

  const mark = await within(historyPart()).findByText("Working Changes");
  const rows = within(historyPart()).getByRole("list", { name: "Verlauf" }).children;
  expect(rows[0]).toContainElement(mark);
  expect(within(historyPart()).getAllByText("Working Changes")).toHaveLength(1);
});

test("a Model Commit through the dialog adds a row and removes the mark", async () => {
  const backend = backendWith(MERGED);
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await within(historyPart()).findByText("Working Changes");

  fireEvent.click(
    within(screen.getByRole("region", { name: "Git" })).getByRole("button", { name: "Commit…" }),
  );
  const dialog = await screen.findByRole("dialog", { name: "Model Commit" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Wand gelöscht" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Commit" }));

  const list = within(historyPart()).getByRole("list", { name: "Verlauf" });
  await waitFor(() => expect(list.querySelectorAll(".git-commit-item")).toHaveLength(6));
  expect(list.querySelector(".git-commit-item")).toHaveTextContent(/^Wand gelöscht/);
  expect(within(historyPart()).queryByText("Working Changes")).toBeNull();
});

test("„Branch hier anlegen“ creates a branch at that commit, and it becomes the current one", async () => {
  const backend = backendWith(MERGED);
  const createAt = vi.spyOn(backend, "createBranchAt");
  await openPlan(backend);
  const row = await within(historyPart()).findByRole("button", { name: "Erste Wand" });

  fireEvent.contextMenu(row);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Branch hier anlegen" }));
  const dialog = await screen.findByRole("dialog", { name: "Branch hier anlegen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "frueher" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(createAt).toHaveBeenCalledExactlyOnceWith("frueher", "b", null);
  await waitFor(() =>
    expect(within(historyPart()).getByRole("button", { name: "Erste Wand" }).closest("li"))
      .toHaveTextContent(/frueher/),
  );
  const branches = within(screen.getByRole("region", { name: "Git" })).getByRole("list", {
    name: "Branches",
  });
  await waitFor(() =>
    expect(
      within(branches)
        .getAllByRole("button")
        .map((button) =>
          button.getAttribute("aria-current") === "true"
            ? `${button.textContent} (aktuell)`
            : (button.textContent ?? ""),
        ),
    ).toEqual(["frueher (aktuell)", "main", "variante"]),
  );
});

test("Working Changes before „Branch hier anlegen“ are asked about as before „Wechseln“", async () => {
  const backend = backendWith(MERGED);
  const createAt = vi.spyOn(backend, "createBranchAt");
  await openPlan(backend);
  expect(
    (await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }])).status,
  ).toBe("ok");
  const row = await within(historyPart()).findByRole("button", { name: "Erste Wand" });

  fireEvent.contextMenu(row);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Branch hier anlegen" }));
  const dialog = await screen.findByRole("dialog", { name: "Branch hier anlegen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "frueher" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  const ask = await screen.findByRole("dialog", {
    name: "Du hast Änderungen, die nicht committet sind",
  });
  fireEvent.click(within(ask).getByRole("button", { name: "Verwerfen und wechseln" }));
  fireEvent.click(within(ask).getByRole("button", { name: "Verwerfen" }));

  await waitFor(() => expect(ask).not.toBeInTheDocument());
  expect(createAt.mock.calls).toEqual([
    ["frueher", "b", null],
    ["frueher", "b", { kind: "discard" }],
  ]);
  const branches = within(screen.getByRole("region", { name: "Git" })).getByRole("list", {
    name: "Branches",
  });
  await waitFor(() =>
    expect(within(branches).getByRole("button", { name: "frueher" })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
});

test("an invalid name keeps the dialog „Branch hier anlegen“ open with the core's message", async () => {
  await openPlan(backendWith(MERGED));
  const row = await within(historyPart()).findByRole("button", { name: "Erste Wand" });

  fireEvent.contextMenu(row);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Branch hier anlegen" }));
  const dialog = await screen.findByRole("dialog", { name: "Branch hier anlegen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "main" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));

  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "Einen Branch „main“ gibt es schon.",
  );
});

test("long histories load page by page", async () => {
  const total = HISTORY_PAGE_SIZE * 2 + 10;
  const history = Array.from({ length: total }, (_, index) =>
    commit(
      `c${index}`,
      `Stand ${total - index}`,
      index + 1 < total ? [`c${index + 1}`] : [],
      index === 0 ? { branches: ["main"] } : {},
    ),
  );
  const backend = backendWith(history);
  const load = vi.spyOn(backend, "history");
  await openPlan(backend);

  await waitFor(async () => expect(await listedCommits()).toHaveLength(HISTORY_PAGE_SIZE));
  expect(load).toHaveBeenLastCalledWith(0, HISTORY_PAGE_SIZE);

  fireEvent.click(within(historyPart()).getByRole("button", { name: "Weitere Commits laden" }));
  await waitFor(async () => expect(await listedCommits()).toHaveLength(HISTORY_PAGE_SIZE * 2));
  expect(load).toHaveBeenLastCalledWith(HISTORY_PAGE_SIZE, HISTORY_PAGE_SIZE);

  fireEvent.click(within(historyPart()).getByRole("button", { name: "Weitere Commits laden" }));
  await waitFor(async () => expect(await listedCommits()).toHaveLength(HISTORY_PAGE_SIZE * 2 + 10));
  expect(
    within(historyPart()).queryByRole("button", { name: "Weitere Commits laden" }),
  ).toBeNull();
});
