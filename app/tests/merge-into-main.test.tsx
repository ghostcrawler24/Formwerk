import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { branchMenu, createBranch, expectCurrentBranch, gitPanel, switchToBranch } from "./branchSupport";
import { findToolButton } from "./shellButtons";

/** The band in the panel Git, behind the tab „Merge“, which comes to the front with it. */
const BEHIND_MERGE = { name: "Neue Nummern", hidden: true };

// „In main mergen“ mit GitHub (#464): holen – mergen – pushen in einem Schritt. Der Start holt
// main und zeigt „Holen läuft…“, „Merge abschließen“ macht den Merge-Commit und pusht sofort
// („Mergen und Pushen läuft…“). Hat inzwischen jemand main gepusht, lehnt GitHub den Push ab:
// der Merge läuft mit dem neuen Stand noch einmal und schließt ohne neue offene Einträge selbst
// ab, sonst stehen sie im Tab Merge mit einem Hinweis. Nach drei Ablehnungen oder ohne Netz
// steht main wie vor dem Merge, der Tab schließt und die Meldung sagt warum.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/erika/musterhaus.git";
const TAB = "Merge variante → main";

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

/**
 * Musterhaus opened and connected with {@link ADDRESS}, with the branch `variante` (`V`) and a
 * new wall on y = 3 in its commit; `main` is current again.
 */
async function variantWithAWall(backend: MockBackendClient): Promise<void> {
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
  await createBranch("variante");
  await expectCurrentBranch("variante");
  const created = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 3],
    end: [4, 3],
    parameters: [],
  });
  expect(created.status).toBe("ok");
  expect((await backend.modelCommit("Anbau", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
}

/** The tab Merge, once it is shown. */
async function findMergeTab(): Promise<HTMLElement> {
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  return screen.getByRole("region", { name: TAB });
}

/** Both steps answered in `tab`, up to the result; step 1 is empty, `main` did not change. */
async function answerAll(tab: HTMLElement): Promise<HTMLElement> {
  fireEvent.click(
    await within(tab).findByRole("button", { name: "Alle ohne Widerspruch übernehmen" }),
  );
  return within(tab).findByRole("button", { name: "Merge abschließen" });
}

test("„In main mergen“ holt, mergt und pusht: der Fortschritt steht im Panel und im Tab Merge", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  const start = backend.mergeIntoMainStart.bind(backend);
  let fetched = () => {};
  vi.spyOn(backend, "mergeIntoMainStart").mockImplementation(async (source) => {
    await new Promise<void>((resolve) => {
      fetched = resolve;
    });
    return start(source);
  });
  const finish = backend.mergeIntoMainFinish.bind(backend);
  let pushed = () => {};
  vi.spyOn(backend, "mergeIntoMainFinish").mockImplementation(async () => {
    await new Promise<void>((resolve) => {
      pushed = resolve;
    });
    return finish();
  });

  await branchMenu("variante", "In main mergen");

  expect(await within(gitPanel()).findByRole("status")).toHaveTextContent("Holen läuft…");
  fetched();
  const tab = await findMergeTab();
  fireEvent.click(await answerAll(tab));
  expect(await within(tab).findByRole("status")).toHaveTextContent("Mergen und Pushen läuft…");
  pushed();

  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  const history = await backend.history(0, 1);
  expect(history.status === "ok" && history.data[0].title).toBe("Merge variante in main");
  const branches = await backend.branches();
  expect(
    branches.status === "ok" && branches.data.find((branch) => branch.name === "main")?.upstream,
  ).toEqual({ name: "origin/main", ahead: 0, behind: 0 });
});

test("hat main eigene, nicht gepushte Commits, läuft erst der Pull, und das Hinweisband nennt die nachgerückten Nummern", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  const own = await backend.createWall({
    baseStorey: "storey-ground",
    start: [0, 6],
    end: [4, 6],
    parameters: [],
  });
  expect(own.status).toBe("ok");
  expect((await backend.modelCommit("Meine Wand", "")).status).toBe("ok");
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster", [
    { baseStorey: "storey-ground", start: [10, 0], end: [14, 0], parameters: [] },
  ]);

  await branchMenu("variante", "In main mergen");

  const band = await within(gitPanel()).findByRole("note", BEHIND_MERGE);
  expect(band).toHaveTextContent("wall-002 → wall-003");
  const merge = await backend.mergeState();
  expect(merge.status === "ok" && merge.data?.source).toBe("origin/main");
});

test("ein abgelehnter Push wird mit dem neuen Stand wiederholt, die Main ID folgt auf die des anderen", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  let pushes = 0;
  backend.beforeMergePush(() => {
    pushes += 1;
    if (pushes === 1) {
      backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster", [
        { baseStorey: "storey-ground", start: [10, 0], end: [14, 0], parameters: [] },
      ]);
    }
  });
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();

  fireEvent.click(await answerAll(tab));

  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  expect(pushes).toBe(2);
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() =>
    expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  const history = await backend.history(0, 2);
  expect(history.status === "ok" && history.data.map((commit) => commit.title)).toEqual([
    "Merge variante in main",
    "Wand von Max",
  ]);
});

test("nach einem abgelehnten Push mit offenen Einträgen bleibt der Tab Merge mit einem Hinweis", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();
  const button = await answerAll(tab);
  const merge = await backend.mergeState();
  if (merge.status !== "ok" || merge.data === null) {
    throw new Error("no merge");
  }
  expect(merge.data.pushes).toBe(true);
  vi.spyOn(backend, "mergeIntoMainFinish").mockResolvedValue({
    status: "ok",
    data: { kind: "merging", merge: { ...merge.data, step2Done: false, result: null }, rejected: 1 },
  });

  fireEvent.click(button);

  expect(await within(tab).findByRole("status")).toHaveTextContent(
    "GitHub hat den Push abgelehnt, weil inzwischen jemand anderes main gepusht hat. Der Merge läuft mit dem neuen Stand noch einmal; deine Antworten bleiben, offene Einträge warten auf dich.",
  );
  expect(screen.getByRole("tab", { name: TAB })).toBeInTheDocument();
});

test("nach drei abgelehnten Pushes schließt der Tab, main steht wie vor dem Merge und die Meldung sagt warum", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  let walls = 0;
  backend.beforeMergePush(() => {
    walls += 1;
    backend.commitOnRemote(ADDRESS, "main", `Wand ${walls} von Max`, "Max Muster", [
      { baseStorey: "storey-ground", start: [10, walls], end: [14, walls], parameters: [] },
    ]);
  });
  await branchMenu("variante", "In main mergen");
  const tab = await findMergeTab();

  fireEvent.click(await answerAll(tab));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Der Merge wurde nicht abgeschlossen: GitHub hat den Push dreimal abgelehnt, weil inzwischen jemand anderes main gepusht hat. main steht wie vor dem Merge.",
  );
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());
  expect(await backend.mergeState()).toEqual({ status: "ok", data: null });
  const history = await backend.history(0, 1);
  expect(history.status === "ok" && history.data[0].title).not.toBe("Merge variante in main");
});

test("ohne Netz ändert der Start nichts und meldet den Grund unter dem Branch-Knopf", async () => {
  const backend = musterhausBackend();
  await variantWithAWall(backend);
  backend.setOffline(true);

  await branchMenu("variante", "In main mergen");

  expect(await within(gitPanel()).findByRole("alert")).toHaveTextContent(
    "Keine Verbindung zu GitHub",
  );
  expect(screen.queryByRole("tab", { name: TAB })).toBeNull();
});
