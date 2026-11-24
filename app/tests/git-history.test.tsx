/// <reference types="node" />
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { HistoryCommit, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { HISTORY_PAGE_SIZE } from "../src/workspace/GitHistory";
import { clientPoint, type Metres } from "./planSupport";
import { expectCurrentBranch, listedBranches } from "./branchSupport";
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
      expect.stringMatching(/^Merge variante in mainmainErika Mustermann · /),
      expect.stringMatching(/^Auf main weiterErika Mustermann · /),
      expect.stringMatching(/^Variante gezeichnetvarianteErika Mustermann · /),
      expect.stringMatching(/^Erste WandErika Mustermann · /),
      expect.stringMatching(/^Projekt angelegtErika Mustermann · /),
    ]),
  );
});

test("a commit is two lines: the title with its branches, below it „Autor · Zeit“ (#425)", async () => {
  await openPlan(backendWith(MERGED));
  const title = await within(historyPart()).findByRole("button", { name: "Variante gezeichnet" });
  const row = title.closest("li");
  if (row === null) {
    throw new Error("Der Commit steht in keiner Zeile.");
  }

  // The first line holds the title and the branch names beside it, the second author and time.
  const first = title.parentElement;
  expect(first).toHaveTextContent(/^Variante gezeichnetvariante$/);
  const second = within(row).getByText(/^Erika Mustermann · \d/);
  expect(first).not.toContainElement(second);
  expect(second).not.toContainElement(title);
});

test("the title stays on one line and ends with „…“ where it is too long (#425)", () => {
  const css = readFileSync(
    path.join(path.dirname(fileURLToPath(import.meta.url)), "../src/workspace/GitPanel.css"),
    "utf8",
  );
  const head = /\.git-commit-head\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
  expect(head).toMatch(/white-space:\s*nowrap/);
  expect(head).toMatch(/text-overflow:\s*ellipsis/);
  expect(head).toMatch(/overflow:\s*hidden/);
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

test("a Model Commit from the panel adds a row and removes the mark", async () => {
  const backend = backendWith(MERGED);
  const plan = await openPlan(backend);
  fireEvent.click(plan, clientPoint(plan, ON_WALL_002, CENTRE));
  fireEvent.keyDown(document.body, { key: "Delete" });
  await within(historyPart()).findByText("Working Changes");

  const git = screen.getByRole("region", { name: "Git" });
  fireEvent.change(within(git).getByRole("textbox", { name: "Titel" }), {
    target: { value: "Wand gelöscht" },
  });
  fireEvent.click(within(git).getByRole("button", { name: "Commit" }));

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
  await clickCreate(dialog);

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(createAt).toHaveBeenCalledExactlyOnceWith("frueher", "FR", "b", null);
  await waitFor(() =>
    // The first commit of the new branch is the one of its Branch Code (#455).
    expect(
      within(historyPart())
        .getByRole("button", { name: "Branch frueher angelegt (Kürzel FR)" })
        .closest("li"),
    ).toHaveTextContent(/frueher/),
  );
  await waitFor(async () =>
    expect(await listedBranches()).toEqual(["frueher (aktuell)", "main", "variante"]),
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
  await clickCreate(dialog);

  const ask = await screen.findByRole("dialog", {
    name: "Du hast Änderungen, die nicht committet sind",
  });
  fireEvent.click(within(ask).getByRole("button", { name: "Verwerfen und wechseln" }));
  fireEvent.click(within(ask).getByRole("button", { name: "Verwerfen" }));

  await waitFor(() => expect(ask).not.toBeInTheDocument());
  expect(createAt.mock.calls).toEqual([
    ["frueher", "FR", "b", null],
    ["frueher", "FR", "b", { kind: "discard" }],
  ]);
  await expectCurrentBranch("frueher");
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
  await clickCreate(dialog);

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

// Das Hover-Popup (#425) wie im Graph von VS Code: Zeigen auf einen Commit öffnet es nach rund
// 500 ms, der Tastatur-Fokus auf seinem Titel sofort; es nennt Autor, Zeit (relativ und mit
// Datum), Titel, Beschreibung, Warnungen, Branches und die Kurz-ID mit „ID kopieren“ und, mit
// einem Remote auf GitHub, „Auf GitHub öffnen“.

/** The ID of the described commit, and its Kurz-ID. */
const DESCRIBED_ID = "3f9a2c1d8e7b6a5f4e3d2c1b0a9f8e7d6c5b4a3f";
const DESCRIBED_SHORT_ID = "3f9a2c1";

/** 21.11.2026, 19:27 on the local clock, so the test does not depend on the time zone. */
const DESCRIBED_AT = new Date(2026, 10, 21, 19, 27).getTime() / 1000;

/** A history with a commit that has all there is to show, above its parent. */
const DESCRIBED: HistoryCommit[] = [
  commit(DESCRIBED_ID, "Variante gezeichnet", ["b"], {
    description: "Die Wand ist höher.\nDas Fenster rückt.",
    warnings: ["window-001: reicht über die Wand"],
    time: DESCRIBED_AT,
    branches: ["variante"],
    remoteBranches: ["origin/variante"],
  }),
  commit("b", "Erste Wand", [], { author: "Max Muster", branches: ["main"] }),
];

/** The row of the commit titled `title` in the history. */
async function commitRow(title: string): Promise<HTMLElement> {
  const head = await within(historyPart()).findByRole("button", { name: title });
  const row = head.closest<HTMLElement>(".git-commit-row");
  if (row === null) {
    throw new Error(`Der Commit „${title}“ steht in keiner Zeile.`);
  }
  return row;
}

/** Lets the clock of the page run on by `ms`. */
function wait(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

/** From now on the timers are fake, and it is 19:32 on the day of {@link DESCRIBED_AT}. */
function fiveMinutesLater(): void {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  vi.setSystemTime((DESCRIBED_AT + 5 * 60) * 1000);
}

afterEach(() => {
  vi.useRealTimers();
});

test("pointing at a commit for half a second shows all there is to know about it (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const row = await commitRow("Variante gezeichnet");
  fiveMinutesLater();

  fireEvent.mouseEnter(row);
  wait(400);
  expect(screen.queryByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeNull();
  wait(100);

  const hover = screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` });
  expect(within(hover).getByText("Erika Mustermann")).toBeInTheDocument();
  expect(within(hover).getByText("vor 5 Minuten (21.11.2026, 19:27)")).toBeInTheDocument();
  expect(within(hover).getByText("Variante gezeichnet")).toBeInTheDocument();
  // The whole description, its line breaks kept.
  expect(
    within(hover).getByText("Die Wand ist höher.\nDas Fenster rückt.", {
      normalizer: (text) => text,
    }),
  ).toBeInTheDocument();
  const warnings = within(hover).getByRole("list", { name: "Warnungen" });
  expect(warnings).toHaveTextContent("window-001: reicht über die Wand");
  expect(within(hover).getByText("variante")).toBeInTheDocument();
  expect(within(hover).getByText("origin/variante")).toBeInTheDocument();
  expect(within(hover).getByText(DESCRIBED_SHORT_ID)).toBeInTheDocument();
  expect(within(hover).getByRole("button", { name: "ID kopieren" })).toBeInTheDocument();
  // The title of the row refers to it while it is open.
  const title = within(row).getByRole("button", { name: "Variante gezeichnet" });
  expect(title).toHaveAttribute("aria-describedby", hover.id);
});

test("the keyboard focus on the title shows the hover at once, the pointer's click does not (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const row = await commitRow("Variante gezeichnet");
  const title = within(row).getByRole("button", { name: "Variante gezeichnet" });

  // A click focuses the title too, but only unfolds the commit.
  fireEvent.mouseDown(title);
  act(() => title.focus());
  expect(screen.queryByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeNull();
  act(() => title.blur());

  act(() => title.focus());

  const hover = screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` });
  expect(title).toHaveAttribute("aria-describedby", hover.id);
});

test("Escape closes the hover (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const title = within(await commitRow("Variante gezeichnet")).getByRole("button", {
    name: "Variante gezeichnet",
  });
  act(() => title.focus());
  expect(screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeInTheDocument();

  fireEvent.keyDown(title, { key: "Escape" });

  expect(screen.queryByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeNull();
  expect(title).not.toHaveAttribute("aria-describedby");
});

test("the hover stays while the pointer is on it and closes when the pointer leaves (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const row = await commitRow("Variante gezeichnet");
  fiveMinutesLater();
  fireEvent.mouseEnter(row);
  wait(500);
  const hover = screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` });

  // From the row onto the hover: it stays.
  fireEvent.mouseLeave(row);
  wait(50);
  fireEvent.mouseEnter(hover);
  wait(1000);
  expect(hover).toBeInTheDocument();

  // Away from the hover: it closes after a moment.
  fireEvent.mouseLeave(hover);
  wait(1000);
  expect(screen.queryByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeNull();
});

test("scrolling closes the hover (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const title = within(await commitRow("Variante gezeichnet")).getByRole("button", {
    name: "Variante gezeichnet",
  });
  act(() => title.focus());

  fireEvent.scroll(within(historyPart()).getByRole("list", { name: "Verlauf" }));

  expect(screen.queryByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` })).toBeNull();
});

test("there is only ever one hover: pointing at another commit replaces it (#425)", async () => {
  await openPlan(backendWith(DESCRIBED));
  const described = await commitRow("Variante gezeichnet");
  const parent = await commitRow("Erste Wand");
  fiveMinutesLater();
  fireEvent.mouseEnter(described);
  wait(500);

  fireEvent.mouseLeave(described);
  fireEvent.mouseEnter(parent);
  wait(500);

  const hovers = screen.getAllByRole("dialog", { name: /^Commit / });
  expect(hovers).toHaveLength(1);
  expect(hovers[0]).toHaveAccessibleName("Commit b");
  expect(within(hovers[0]!).getByText("Max Muster")).toBeInTheDocument();
});

test("„ID kopieren“ puts the Kurz-ID on the clipboard (#425)", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  await openPlan(backendWith(DESCRIBED));
  const title = within(await commitRow("Variante gezeichnet")).getByRole("button", {
    name: "Variante gezeichnet",
  });
  act(() => title.focus());
  const hover = screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` });

  fireEvent.click(within(hover).getByRole("button", { name: "ID kopieren" }));

  expect(writeText).toHaveBeenCalledExactlyOnceWith(DESCRIBED_SHORT_ID);
  expect(await within(hover).findByRole("status")).toHaveTextContent("Kopiert");
});

test("„Auf GitHub öffnen“ is there only with a Remote on GitHub, and opens the commit's page (#425)", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), history: DESCRIBED } },
    github: { signedIn: true },
  });
  await openPlan(backend);
  const showHover = async () => {
    const title = within(await commitRow("Variante gezeichnet")).getByRole("button", {
      name: "Variante gezeichnet",
    });
    act(() => title.focus());
    return screen.getByRole("dialog", { name: `Commit ${DESCRIBED_SHORT_ID}` });
  };
  // Without a Remote there is no page to open.
  expect(within(await showHover()).queryByRole("button", { name: "Auf GitHub öffnen" })).toBeNull();
  fireEvent.keyDown(document.body, { key: "Escape" });

  const section = await within(screen.getByRole("region", { name: "Git" })).findByRole("region", {
    name: "Mit Remote verbinden",
  });
  const address = within(section).getByRole("textbox", { name: "Adresse" });
  act(() => address.focus());
  fireEvent.change(address, { target: { value: "https://github.com/octocat/musterhaus.git" } });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await within(screen.getByRole("region", { name: "Git" })).findByRole("link", {
    name: "octocat/musterhaus",
  });

  fireEvent.click(within(await showHover()).getByRole("button", { name: "Auf GitHub öffnen" }));

  await waitFor(() =>
    expect(backend.openedGithubPages()).toEqual([
      `https://github.com/octocat/musterhaus/commit/${DESCRIBED_ID}`,
    ]),
  );
});

/** „Anlegen“ of the dialog once the core has checked the Branch Code that follows the name (#455). */
async function clickCreate(dialog: HTMLElement): Promise<void> {
  const create = within(dialog).getByRole("button", { name: "Anlegen" });
  await waitFor(() => expect(create).toBeEnabled());
  fireEvent.click(create);
}
