import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { MockGithubState } from "../src/backend/mock/Github";
import { viewportContent } from "../src/viewport";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  gitPanel,
  switchToBranch,
} from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showAiTab, showOtherPanels } from "./shellButtons";

/*
 * Alte IDs in der Anzeige auflösen (#461, ADR 0019, Seam C gegen den Mock): Texte behalten die
 * ID, mit der sie geschrieben wurden; die Anzeige zeigt die aktuelle ID, die Main ID, mit dem
 * Tooltip „früher …“. In einem Branch, der noch nicht aktualisiert ist, heißt das Bauteil
 * schon wie in `main`, der Tooltip sagt „im Branch noch …“, und ein Klick wählt das Bauteil
 * des Branch. Die Infobox hat die Zeile *Früher*, Suche und Kriterien finden beide Formen.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/octocat/musterhaus.git";
const TAB = "Merge dachvariante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/** wall-001 on y = 0; the branch `dachvariante` (Kürzel DA) draws `wall~DA-m23ynw` on y = 3. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

const ON_WALL_001: Metres = { x: 2, y: -0.04 };
const ON_NEW_WALL: Metres = { x: 2, y: 2.96 };
const CENTRE: Metres = { x: 2, y: 1.5 };

/** The text the branch writes about its new wall, before the wall has a Main ID. */
const NOTE = "Gleiche Höhe wie #wall~DA-m23ynw.";

function musterhausBackend(github?: MockGithubState): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ...(github === undefined ? {} : { github }),
  });
}

function plan(): Promise<HTMLElement> {
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

async function selectAt(point: Metres): Promise<void> {
  const view = await plan();
  fireEvent.click(view, clientPoint(view, point, CENTRE));
}

/** Opens Musterhaus on `backend` and waits until its tools listen. */
async function openMusterhaus(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await plan();
  await findToolButton("Wand");
}

/**
 * The branch `dachvariante` with the new wall `wall~DA-m23ynw` (and, with `withComment`, a
 * comment on `wall-001` that names it), committed; then `main` is current and the branch merged
 * into it, so that the wall is `wall-002` and the comment `comment-001`; the branch stays as it
 * was.
 */
async function mergedIntoMain(backend: MockBackendClient, withComment = true): Promise<void> {
  await createBranch("dachvariante");
  await expectCurrentBranch("dachvariante");
  const created = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 3],
    end: [4, 3],
    parameters: [],
  });
  expect(created.status === "ok" && created.data.entries.map(({ entityId }) => entityId)).toEqual([
    "wall~DA-m23ynw",
  ]);
  if (withComment) {
    await backend.createComment(["wall-001"], NOTE);
  }
  await backend.modelCommit("Wand #wall~DA-m23ynw", "");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("dachvariante", "In main mergen");
  const tab = await screen.findByRole("region", { name: TAB });
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 2/ }));
  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  await within(tab).findByRole("list", { name: "Ergebnis" });
  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: TAB })).toBeNull());
}

/** The panel „Kommentare“ and its thread `id`. */
async function commentThread(id: string): Promise<HTMLElement> {
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const panel = within(right).getByRole("region", { name: "Kommentare" });
  return within(panel).findByRole("listitem", { name: id });
}

/** The infobox in the topbar. */
function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

test("in a comment the Branch ID of a wall shows its Main ID with „früher …“ and selects the wall", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend);

  const item = await commentThread("comment-001");
  const reference = await within(item).findByRole("button", { name: "#wall-002" });

  expect(reference).toHaveAttribute("title", "früher wall~DA-m23ynw · Im Modell auswählen");
  expect(within(item).queryByText("#wall~DA-m23ynw")).toBeNull();
  fireEvent.click(reference);
  await waitFor(async () =>
    expect(viewportContent(await plan())?.highlightedIds).toEqual(["wall-002"]),
  );
});

test("in the branch not updated yet the reference shows the Main ID `main` gave, says „im Branch noch …“ and selects the wall of the branch", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend);

  await switchToBranch("dachvariante");
  await expectCurrentBranch("dachvariante");

  const item = await commentThread("comment~DA-02smkj");
  const reference = await within(item).findByRole("button", { name: "#wall-002" });
  expect(reference).toHaveAttribute("title", "im Branch noch wall~DA-m23ynw · Im Modell auswählen");
  fireEvent.click(reference);
  await waitFor(async () =>
    expect(viewportContent(await plan())?.highlightedIds).toEqual(["wall~DA-m23ynw"]),
  );
});

test("in the branch not updated yet the Bauteil-Liste shows the Main ID, says „im Branch noch …“ and selects the wall of the branch", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend, false);
  await switchToBranch("dachvariante");
  await expectCurrentBranch("dachvariante");

  await showAiTab();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const list = within(right).getByRole("region", { name: "Bauteile" });
  const row = await within(list).findByRole("button", { name: "wall-002" });

  expect(row).toHaveAttribute("title", "wall-002 (wall) · im Branch noch wall~DA-m23ynw");
  expect(within(list).queryByRole("button", { name: "wall~DA-m23ynw" })).toBeNull();
  fireEvent.click(row);
  await waitFor(async () =>
    expect(viewportContent(await plan())?.highlightedIds).toEqual(["wall~DA-m23ynw"]),
  );
});

test("the infobox of a wall that got its Main ID has the row „Früher“, in the branch not updated yet the Main ID „im Branch noch …“", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend, false);

  await selectAt(ON_NEW_WALL);
  const row = await within(infobox()).findByRole("group", { name: "Früher" });
  expect(row).toHaveTextContent("wall~DA-m23ynw");
  expect(within(row).getByText("wall~DA-m23ynw")).toHaveAttribute("title", "Branch ID von wall-002");
  await selectAt(ON_WALL_001);
  await waitFor(() =>
    expect(within(infobox()).queryByRole("group", { name: "Früher" })).toBeNull(),
  );

  await switchToBranch("dachvariante");
  await expectCurrentBranch("dachvariante");
  await selectAt(ON_NEW_WALL);
  const pending = await within(infobox()).findByRole("group", { name: "ID" });
  expect(pending).toHaveTextContent("wall-002");
  expect(within(pending).getByText("wall-002")).toHaveAttribute(
    "title",
    "im Branch noch wall~DA-m23ynw",
  );
});

test("the criterion ID finds the wall by its Main ID and by its earlier Branch ID", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend, false);
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.change(within(panel).getByRole("combobox", { name: "Feld" }), {
    target: { value: "id" },
  });
  expect(within(panel).getByRole("combobox", { name: "Feld" })).toHaveDisplayValue("ID");
  fireEvent.change(within(panel).getByRole("combobox", { name: "Vergleich" }), {
    target: { value: "is" },
  });

  for (const id of ["wall-002", "wall~DA-m23ynw"]) {
    fireEvent.change(within(panel).getByRole("textbox", { name: "Wert" }), {
      target: { value: id },
    });
    fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));
    await waitFor(async () =>
      expect(viewportContent(await plan())?.highlightedIds).toEqual(["wall-002"]),
    );
    expect(within(panel).getByRole("status")).toHaveTextContent("1 Treffer");
    // An empty spot of the plan clears the selection for the next form.
    fireEvent.click(await plan(), clientPoint(await plan(), { x: 2, y: 4 }, CENTRE));
    await waitFor(async () => expect(viewportContent(await plan())?.highlightedIds).toEqual([]));
  }
});

test("the history shows the Branch ID in the title of a commit as the Main ID with „früher …“", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend, false);

  const history = within(gitPanel()).getByRole("region", { name: "Verlauf" });
  const shown = await within(history).findByText("#wall-002", { selector: ".ai-ref" });

  expect(shown).toHaveAttribute("title", "früher wall~DA-m23ynw");
  expect(within(history).queryByText(/#wall~DA-m23ynw/)).toBeNull();
});

test("in the panel Issues the Branch ID of a wall shows its Main ID with „früher …“ and selects the wall", async () => {
  const backend = musterhausBackend({
    signedIn: true,
    issues: { [ADDRESS]: [{ number: 7, title: "Prüfen #wall~DA-m23ynw", open: true }] },
  });
  await openMusterhaus(backend);
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await within(gitPanel()).findByText("octocat/musterhaus");
  await mergedIntoMain(backend, false);

  const panel = await screen.findByRole("region", { name: "Issues", hidden: true });
  const reference = await within(panel).findByRole("button", { name: "#wall-002", hidden: true });

  expect(reference).toHaveAttribute("title", "früher wall~DA-m23ynw · Im Modell auswählen");
  fireEvent.click(reference);
  await waitFor(async () =>
    expect(viewportContent(await plan())?.highlightedIds).toEqual(["wall-002"]),
  );
});

test("the chat with the AI shows the Main ID for the Branch ID in an order", async () => {
  const backend = musterhausBackend();
  await openMusterhaus(backend);
  await mergedIntoMain(backend, false);

  const chat = screen.getByRole("region", { name: "KI" });
  fireEvent.change(within(chat).getByRole("textbox", { name: "Nachricht an die KI" }), {
    target: { value: "Mach #wall~DA-m23ynw höher", selectionStart: 26 },
  });

  const chips = await within(chat).findByRole("list", { name: "Referenzen im Auftrag" });
  const chip = within(chips).getByText("#wall-002");
  expect(chip).toHaveAttribute("title", "früher wall~DA-m23ynw");
  expect(chip).not.toHaveClass("ai-ref-unknown");
});
