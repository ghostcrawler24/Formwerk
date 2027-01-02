import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import type { BackendClient, BackendProgress, ProgressAction } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  gitPanel,
  historyRegion,
  switchToBranch,
  twoWallsBackend,
  withVariante,
} from "./branchSupport";
import { toolButton } from "./shellButtons";

// Fortschritt und Sperre bei Branch-Wechsel und Merge (#503), wie beim Öffnen (#502,
// running-action.test.tsx): der Balken mit „120 / 501 Bauteile“, auch über einem offenen
// Dialog. Was auf das Netz wartet, lässt solange weiterzeichnen; eine offene Merge-Prüfung ist
// keine laufende Aktion.

const FOLDER = "C:\\Projekte\\Musterhaus";
const ADDRESS = "https://github.com/erika/musterhaus.git";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A third wall on y = 6. */
const WALL = {
  baseStorey: "storey-ground",
  start: [0, 6] as [number, number],
  end: [4, 6] as [number, number],
  parameters: [],
  connections: { start: [], end: [] },
};

async function accepted(result: Promise<{ status: string; error?: unknown }>) {
  const answer = await result;
  expect(answer.error).toBeUndefined();
  expect(answer.status).toBe("ok");
}

/** Musterhaus open on `main`, with the branch `variante` that has a third wall. */
async function openWithVariante(): Promise<MockBackendClient> {
  const backend = twoWallsBackend();
  await withVariante(backend, "Anbau", () => accepted(backend.createWall(WALL)));
  return backend;
}

/** Lets `method` of `backend` go on only when the test says so; it does its work then. */
function held(backend: MockBackendClient, method: keyof BackendClient) {
  const methods = backend as never as Record<string, (...input: unknown[]) => Promise<unknown>>;
  const real = methods[method].bind(backend);
  let go: () => void = () => {};
  const spy = vi.spyOn(methods, method).mockImplementation(async (...input) => {
    await new Promise<void>((resolve) => {
      go = resolve;
    });
    return real(...input);
  });
  return { spy, goOn: () => act(async () => go()) };
}

/** „Model Commit“ in the topbar, which is there whatever view is shown; greyed out while locked. */
function modelCommitButton(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name: "Model Commit" });
}

test("beim Wechsel steht der Balken mit der Zahl da, die Werkzeuge sind gesperrt, danach geht alles wieder", async () => {
  const backend = await openWithVariante();
  const running = held(backend, "switchBranch");

  await switchToBranch("variante");

  const bar = await screen.findByRole("progressbar", { name: "Branch wird gewechselt" });
  expect(bar).not.toHaveAttribute("aria-valuenow");
  act(() => backend.reportProgress({ action: "switchBranch", done: 120, total: 501 }));
  expect(screen.getByText("120 / 501 Bauteile")).toBeInTheDocument();
  expect(toolButton("Wand")).toBeDisabled();
  expect(toolButton("Wand")).toHaveAttribute(
    "title",
    "Wand: Gerade wird der Branch gewechselt. Änderungen sind danach wieder möglich.",
  );

  await running.goOn();
  await expectCurrentBranch("variante");
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(toolButton("Wand")).toBeEnabled();
});

test("nach einem Wechsel mit Fehler ist der Balken weg, und die Meldung steht da", async () => {
  const backend = await openWithVariante();
  let answer: (result: unknown) => void = () => {};
  vi.spyOn(backend, "switchBranch").mockReturnValue(
    new Promise((resolve) => {
      answer = resolve as typeof answer;
    }),
  );
  await switchToBranch("variante");
  await screen.findByRole("progressbar");

  await act(async () => answer({ status: "error", error: { message: "Der Branch fehlt." } }));

  expect(await within(gitPanel()).findByText("Der Branch fehlt.")).toBeInTheDocument();
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(toolButton("Wand")).toBeEnabled();
});

test("über dem offenen Dialog „Neuer Branch“ steht genau ein Balken, im Dialog", async () => {
  const backend = await openWithVariante();
  const running = held(backend, "createBranch");

  const dialog = await createBranch("anbau");

  // A modal dialog lies over everything, so the bar has to be in it to be seen.
  expect(
    await within(dialog).findByRole("progressbar", { name: "Branch wird angelegt" }),
  ).toBeInTheDocument();
  expect(screen.getAllByRole("progressbar", { hidden: true })).toHaveLength(1);

  await running.goOn();
  await expectCurrentBranch("anbau");
  expect(screen.queryByRole("progressbar")).toBeNull();
});

test("ein Pull zeigt den Balken ab Beginn, sperrt aber erst, wenn der neue Stand gerechnet wird", async () => {
  const backend = await openWithVariante();
  await accepted(backend.connectRemote(ADDRESS));
  fireEvent.click(within(historyRegion()).getByRole("button", { name: "Aktualisieren" }));
  const button = within(historyRegion()).getByRole("button", { name: "Pull" });
  await waitFor(() => expect(button).not.toHaveAttribute("aria-disabled"));
  const running = held(backend, "pullRemote");
  fireEvent.click(button);

  const bar = await screen.findByRole("progressbar", { name: "Pull läuft" });
  expect(bar).not.toHaveAttribute("aria-valuenow");
  expect(toolButton("Wand")).toBeEnabled();

  act(() => backend.reportProgress({ action: "pull", done: 0, total: 0 }));
  await waitFor(() => expect(toolButton("Wand")).toBeDisabled());
  expect(bar).not.toHaveAttribute("aria-valuenow");
  expect(bar).not.toHaveAttribute("aria-valuetext");
  expect(bar.firstElementChild).toHaveClass("unknown");
  expect(screen.queryByText(/0 \/ 0/)).not.toBeInTheDocument();
  act(() => backend.reportProgress({ action: "pull", done: 3, total: 4 }));
  expect(bar).toHaveAttribute("aria-valuenow", "3");

  await running.goOn();
  await waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());
  expect(toolButton("Wand")).toBeEnabled();
});

test("der Merge zeigt den Balken beim Start und beim Abschluss, dazwischen gehen Antworten ohne Sperre", async () => {
  const backend = await openWithVariante();
  const starting = held(backend, "mergeStart");
  await branchMenu("variante", "In main mergen");
  await screen.findByRole("progressbar", { name: "Merge wird vorbereitet" });
  await starting.goOn();

  const tab = await screen.findByRole("region", { name: "Merge variante → main" });
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(modelCommitButton()).toBeEnabled();
  fireEvent.click(
    await within(tab).findByRole("button", { name: "Alle ohne Widerspruch übernehmen" }),
  );
  const finishing = held(backend, "mergeFinish");
  fireEvent.click(await within(tab).findByRole("button", { name: "Merge abschließen" }));

  await screen.findByRole("progressbar", { name: "Merge wird abgeschlossen" });
  expect(modelCommitButton()).toBeDisabled();

  await finishing.goOn();
  await waitFor(() =>
    expect(screen.queryByRole("tab", { name: "Merge variante → main" })).toBeNull(),
  );
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(modelCommitButton()).toBeEnabled();
});

test("ist alles gerechnet und die Aktion läuft weiter, z. B. der Push, bleibt der Balken in Bewegung", async () => {
  const backend = await openWithVariante();
  held(backend, "switchBranch");
  await switchToBranch("variante");
  const bar = await screen.findByRole("progressbar");

  act(() => backend.reportProgress({ action: "switchBranch", done: 4, total: 5 }));
  expect(bar.firstElementChild).not.toHaveClass("complete");
  act(() => backend.reportProgress({ action: "switchBranch", done: 5, total: 5 }));

  expect(bar.firstElementChild).toHaveClass("complete");
  expect(bar).toHaveAttribute("aria-valuenow", "5");
});

/** Musterhaus with one wall, committed on `main`, without the UI. */
async function committed() {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  await accepted(backend.openProject(FOLDER));
  return backend;
}

/** What `call` reports, as the action with its numbers, e.g. `pull 0/0 0/1 1/1`. */
async function reported(backend: MockBackendClient, call: () => Promise<unknown>) {
  const reports: BackendProgress[] = [];
  const stop = backend.onBackendProgress((progress) => reports.push(progress));
  await call();
  stop();
  const actions = new Set<ProgressAction>(reports.map(({ action }) => action));
  return [...actions, ...reports.map(({ done, total }) => `${done}/${total}`)].join(" ");
}

test("der Mock meldet wie der Kern: jede Aktion einmal bis zu ihrer Zahl, das Netz mit 0/0 davor", async () => {
  const backend = await committed();
  const wall = (y: number) => ({ ...WALL, start: [0, y] as [number, number], end: [4, y] as [number, number] });

  expect(await reported(backend, () => accepted(backend.createBranch("variante", null)))).toBe(
    "createBranch 0/1 1/1",
  );
  await accepted(backend.createWall(wall(3)));
  await accepted(backend.modelCommit("Anbau", ""));
  expect(await reported(backend, () => accepted(backend.switchBranch("main", null)))).toBe(
    "switchBranch 0/1 1/1",
  );
  expect(await reported(backend, () => backend.switchBranch("fehlt", null))).toBe("");
  expect(await reported(backend, () => backend.switchBranch("main", null))).toBe("");
  const history = await backend.history(0, 1);
  const tip = history.status === "ok" ? history.data[0].id : "";
  expect(
    await reported(backend, () => accepted(backend.createBranchAt("anbau", null, tip, null))),
  ).toMatch(/^createBranch 0\/(\d) (.* )?\1\/\1$/);
  await accepted(backend.switchBranch("main", null));

  expect(await reported(backend, () => accepted(backend.mergeStart("variante")))).toBe("");
  await accepted(backend.mergeTakeAllWithoutConflict());
  expect(await reported(backend, () => accepted(backend.mergeFinish()))).toBe(
    "finishMerge 0/2 1/2 2/2",
  );

  await accepted(backend.connectRemote(ADDRESS));
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster", [wall(9)]);
  expect(await reported(backend, () => accepted(backend.pullRemote(null)))).toBe(
    "pull 0/0 0/3 1/3 2/3 3/3",
  );
  expect(await reported(backend, () => accepted(backend.pullRemote(null)))).toBe("");
});

test("der Mock meldet auch bei „In main mergen“ mit abgelehntem Push nur einmal", async () => {
  const backend = await committed();
  const wall = (y: number) => ({ ...WALL, start: [0, y] as [number, number], end: [4, y] as [number, number] });
  await accepted(backend.createBranch("variante", null));
  await accepted(backend.createWall(wall(3)));
  await accepted(backend.modelCommit("Anbau", ""));
  await accepted(backend.switchBranch("main", null));
  await accepted(backend.connectRemote(ADDRESS));
  backend.commitOnRemote(ADDRESS, "main", "Wand von Max", "Max Muster", [wall(9)]);

  expect(await reported(backend, () => accepted(backend.mergeIntoMainStart("variante")))).toBe(
    "startMerge 0/0 0/2 1/2 2/2",
  );
  await accepted(backend.mergeKeepAll());
  await accepted(backend.mergeTakeAllWithoutConflict());
  let pushes = 0;
  backend.beforeMergePush(() => {
    pushes += 1;
    if (pushes === 1) {
      backend.commitOnRemote(ADDRESS, "main", "Noch eine", "Max Muster", [wall(12)]);
    }
  });
  const told = await reported(backend, () => accepted(backend.mergeIntoMainFinish()));

  expect(pushes).toBe(2);
  expect(told).toMatch(/^finishMerge 0\/(\d) (.* )?\1\/\1$/);
  expect(told.match(/ 0\//g)).toHaveLength(1);
});
