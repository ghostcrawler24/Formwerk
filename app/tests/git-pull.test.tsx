import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findBranchButton, gitPanel } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Pull (#406): das Icon Pull in der Kopfzeile des Verlaufs holt die Commits des Upstream in
// den aktuellen Branch. Ohne eigene neue Commits spult es vor und zeigt den neuen Stand wie
// nach einem Branch-Wechsel; mit abweichenden Ständen startet der Merge pro Bauteil mit
// origin/main als hereinkommendem Stand (Tab Merge). Working Changes sperren es wie einen
// Merge, mit der Wahl Committen / Verwerfen. Ohne Remote oder Upstream ist Pull ausgegraut, mit
// dem Grund im Tooltip.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/erika/musterhaus.git";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Opens Musterhaus from the start screen and connects it with {@link ADDRESS}. */
async function openConnected(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await within(gitPanel()).findByText(ADDRESS);
}

/** The icon `name` (Fetch, Pull, Push, Aktualisieren) in the head of the history. */
function historyAction(name: string): HTMLElement {
  const history = within(gitPanel()).getByRole("region", { name: "Verlauf" });
  return within(history).getByRole("button", { name });
}

/** The commit `title` in the history, once it is there. */
async function findCommit(title: string): Promise<HTMLElement> {
  const history = within(gitPanel()).getByRole("list", { name: "Verlauf" });
  return (await within(history).findByRole("button", { name: title })).closest("li")!;
}

/** A second wall wall-002 on y = 3, a Working Change. */
async function drawSecondWall(backend: MockBackendClient): Promise<void> {
  const created = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 3],
    end: [4, 3],
    parameters: [],
  });
  expect(created.status).toBe("ok");
}

test("Pull ist ohne Remote und ohne Upstream ausgegraut, mit dem Grund im Tooltip", async () => {
  const backend = musterhausBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");

  await waitFor(() =>
    expect(historyAction("Pull")).toHaveAttribute(
      "title",
      "Pull: Das Projekt ist mit keinem Remote verbunden.",
    ),
  );
  expect(historyAction("Pull")).toHaveAttribute("aria-disabled", "true");

  const section = await within(gitPanel()).findByRole("region", { name: "Mit Remote verbinden" });
  fireEvent.change(within(section).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  fireEvent.click(within(section).getByRole("button", { name: "Verbinden" }));
  await waitFor(() => expect(historyAction("Pull")).not.toHaveAttribute("aria-disabled"));
  expect((await backend.createBranch("variante")).status).toBe("ok");
  fireEvent.click(historyAction("Aktualisieren"));

  await waitFor(() =>
    expect(historyAction("Pull")).toHaveAttribute(
      "title",
      "Pull: Den Branch „variante“ gibt es auf GitHub noch nicht: Erst Push, dann Pull.",
    ),
  );
  expect(historyAction("Pull")).toHaveAttribute("aria-disabled", "true");
});

test("Pull ohne eigene Commits spult vor: der Commit vom Remote steht an main, ohne ↓", async () => {
  const backend = musterhausBackend();
  await openConnected(backend);
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster");
  const pull = vi.spyOn(backend, "pullRemote");

  fireEvent.click(historyAction("Pull"));

  const theirs = await findCommit("Wand von Max");
  await waitFor(() => expect(within(theirs).getByText("main")).toBeInTheDocument());
  expect(within(theirs).getByText("origin/main")).toBeInTheDocument();
  expect(await findBranchButton()).toHaveAccessibleDescription("Branch wechseln oder anlegen");
  expect(pull).toHaveBeenCalledExactlyOnceWith(null);
  expect(within(gitPanel()).queryByRole("alert")).toBeNull();
});

test("Pull mit abweichenden Ständen startet den Merge von origin/main in main", async () => {
  const backend = musterhausBackend();
  await openConnected(backend);
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster");
  expect(
    (await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }])).status,
  ).toBe("ok");
  expect((await backend.modelCommit("Höhere Wand", "")).status).toBe("ok");

  fireEvent.click(historyAction("Pull"));

  expect(await screen.findByRole("tab", { name: "Merge origin/main → main" })).toBeInTheDocument();
  expect((await backend.mergeKeepAll()).status).toBe("ok");
  expect((await backend.mergeTakeAllWithoutConflict()).status).toBe("ok");
  expect((await backend.mergeFinish()).status).toBe("ok");
  const history = await backend.history(0, 1);
  expect(history.status === "ok" && history.data[0].title).toBe("Pull von origin/main");
});

test("Working Changes sperren den Pull; „Verwerfen und pullen“ verwirft sie und spult vor", async () => {
  const backend = musterhausBackend();
  await openConnected(backend);
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster");
  await drawSecondWall(backend);
  fireEvent.click(historyAction("Aktualisieren"));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]),
  );
  const pull = vi.spyOn(backend, "pullRemote");

  fireEvent.click(historyAction("Pull"));

  const question = await screen.findByRole("dialog", {
    name: "Du hast Änderungen, die nicht committet sind",
  });
  expect(within(question).getByRole("button", { name: "Erst committen…" })).toBeEnabled();
  fireEvent.click(within(question).getByRole("button", { name: "Verwerfen und pullen" }));
  expect(await screen.findByText(/gehen verloren/)).toBeInTheDocument();
  fireEvent.click(await screen.findByRole("button", { name: "Verwerfen" }));

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(pull).toHaveBeenNthCalledWith(1, null);
  expect(pull).toHaveBeenLastCalledWith({ kind: "discard" });
  const theirs = await findCommit("Wand von Max");
  await waitFor(() => expect(within(theirs).getByText("main")).toBeInTheDocument());
});
