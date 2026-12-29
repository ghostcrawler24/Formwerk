import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import type { BackendClient } from "../src/backend/BackendClient";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { requestBranchSwitch } from "../src/workspace/GitBranches";
import {
  branchMenu,
  branchOption,
  createBranch,
  expectCurrentBranch,
  findBranchButton,
  gitPanel,
  historyRegion,
  newBranchButton,
  switchToBranch,
  twoWallsBackend,
  withVariante,
} from "./branchSupport";

// Das Panel Git während einer langen Aktion (#503): Was der BackendGuard ablehnt, ist
// ausgegraut mit dem Grund, auch in den Dialogen; getippt werden kann weiter, und nichts geht
// verloren. Nach dem Wechsel zeigen alle Stellen den neuen Branch zusammen mit dem Modell.

const REASON = "Gerade wird der Branch gewechselt. Änderungen sind danach wieder möglich.";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus open on `main`, with the branch `variante` that has a third wall. */
async function openWithVariante(): Promise<MockBackendClient> {
  const backend = twoWallsBackend();
  await withVariante(backend, "Anbau", async () => {
    const wall = await backend.createWall({
      baseStorey: "storey-ground",
      start: [0, 6],
      end: [4, 6],
      parameters: [],
      connections: { start: [], end: [] },
    });
    expect(wall.status).toBe("ok");
  });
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

const commitButton = () => within(gitPanel()).getByRole("button", { name: "Commit" });

/** That `element` is greyed out with the reason, and can still have the focus. */
function expectLocked(element: HTMLElement, reason = REASON) {
  expect(element).toHaveAttribute("aria-disabled", "true");
  expect(element.title).toContain(reason);
}

function expectFree(element: HTMLElement) {
  expect(element).not.toHaveAttribute("aria-disabled");
  expect(element.title).not.toContain(REASON);
}

test("während des Wechsels ist im Panel Git ausgegraut, was das Projekt ändert, mit dem Grund; Titel und Beschreibung bleiben", async () => {
  const backend = await openWithVariante();
  const commit = vi.spyOn(backend, "modelCommit");
  const running = held(backend, "switchBranch");
  const title = within(gitPanel()).getByRole("textbox", { name: "Titel" });
  const description = within(gitPanel()).getByRole("textbox", { name: "Beschreibung" });
  await switchToBranch("variante");

  await waitFor(() => expectLocked(commitButton()));
  expectLocked(newBranchButton());
  fireEvent.click(newBranchButton());
  expect(screen.queryByRole("dialog")).toBeNull();
  fireEvent.change(title, { target: { value: "Entwurf" } });
  fireEvent.change(description, { target: { value: "Text" } });
  // Enter in a field is this click too: the browser hands it to the submit button.
  fireEvent.click(commitButton());
  expect(commit).not.toHaveBeenCalled();
  expect(within(gitPanel()).queryByRole("alert")).toBeNull();

  // The list still folds out to look at; the current branch is no switch.
  expectLocked(await branchOption("variante"));
  expectFree(await branchOption("main"));
  fireEvent.click(await branchOption("variante"));
  expect(running.spy).toHaveBeenCalledTimes(1);
  expect(await branchOption("variante")).toBeInTheDocument();
  fireEvent.contextMenu(await branchOption("variante"));
  expectLocked(screen.getByRole("menuitem", { name: "In main mergen" }));
  expectLocked(screen.getByRole("menuitem", { name: "Löschen" }));
  expectFree(screen.getByRole("menuitem", { name: "View auf Branch öffnen" }));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });

  const head = within(historyRegion()).getByRole("button", { name: "Anbau" });
  fireEvent.contextMenu(head);
  expectLocked(screen.getByRole("menuitem", { name: "Branch hier anlegen" }));
  expectFree(screen.getByRole("menuitem", { name: "Mit aktuellem Stand vergleichen" }));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });

  await running.goOn();
  await expectCurrentBranch("variante");
  expectFree(commitButton());
  expectFree(newBranchButton());
  expect(title).toHaveValue("Entwurf");
  expect(description).toHaveValue("Text");
});

test("ein offener Dialog behält bei fremder Sperre Eingabe und Fokus, sein Knopf ist so lange ausgegraut", async () => {
  const backend = await openWithVariante();
  await findBranchButton();
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  fireEvent.change(name, { target: { value: "anbau" } });
  const create = within(dialog).getByRole("button", { name: "Anlegen" });
  await waitFor(() => expect(create).toBeEnabled());
  create.focus();
  const creating = vi.spyOn(backend, "createBranch");
  const running = held(backend, "switchBranch");
  act(() => requestBranchSwitch("variante", () => {}));

  await waitFor(() => expectLocked(create));
  expect(create).toHaveFocus();
  fireEvent.click(create);
  expect(creating).not.toHaveBeenCalled();
  expect(name).toHaveValue("anbau");

  await running.goOn();
  await waitFor(() => expectFree(create));
  expect(create).toHaveFocus();
  expect(name).toHaveValue("anbau");
});

test("der Dialog, der die Aktion gestartet hat, schließt sich nach ihr wie sonst", async () => {
  const backend = await openWithVariante();
  const running = held(backend, "createBranch");
  const dialog = await createBranch("anbau");
  await within(dialog).findByRole("progressbar");
  expectLocked(within(dialog).getByRole("button", { name: "Anlegen" }), "Gerade wird ein Branch angelegt.");

  await running.goOn();
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await expectCurrentBranch("anbau");
});

test("im Merge sind die Antworten während einer fremden Sperre ausgegraut", async () => {
  const backend = await openWithVariante();
  await branchMenu("variante", "In main mergen");
  const tab = await screen.findByRole("region", { name: "Merge variante → main" });
  const takeAll = await within(tab).findByRole("button", {
    name: "Alle ohne Widerspruch übernehmen",
  });
  const running = held(backend, "switchBranch");
  act(() => requestBranchSwitch("variante", () => {}));

  await waitFor(() => expectLocked(takeAll));

  await running.goOn();
});

/** The components in the floor plan shown. */
function shownObjects(): readonly string[] {
  const plan = screen.getByRole("img", { name: /^Grundriss Erdgeschoss/ });
  return viewportContent(plan)?.objectIds ?? [];
}

/** Where the name of the current branch stands: the branch button, the status bar, the tab. */
async function shownBranches(): Promise<string[]> {
  const button = await findBranchButton();
  const tab = screen.getAllByRole("tab", { name: /^Grundriss Erdgeschoss/ })[0];
  return [
    button.getAttribute("aria-label")!.replace("Aktueller Branch: ", ""),
    document.querySelector(".statusbar-branch")?.textContent ?? "",
    tab.textContent!.replace(/^.*· /, ""),
  ];
}

test("nach dem Wechsel steht der neue Name überall zusammen mit dem Modell, auch wenn weitere Antworten warten", async () => {
  const backend = await openWithVariante();
  await waitFor(async () => expect(await shownBranches()).toEqual(["main", "main", "main"]));
  const real = backend.branches.bind(backend);
  const running = held(backend, "switchBranch");
  await switchToBranch("variante");
  // As in the queue of the backend: the first question after the switch is answered at once,
  // the others wait behind the Working Changes and the history.
  let asked = 0;
  vi.spyOn(backend, "branches").mockImplementation(() =>
    asked++ === 0 ? real() : new Promise(() => {}),
  );

  await running.goOn();

  await waitFor(() => expect(shownObjects()).toHaveLength(3));
  expect(await shownBranches()).toEqual(["variante", "variante", "variante"]);

  // A change before the other answers does not bring the old name back.
  await act(async () => {
    fireEvent.click(within(historyRegion()).getByRole("button", { name: "Aktualisieren" }));
  });
  expect(await shownBranches()).toEqual(["variante", "variante", "variante"]);
});

test("scheitert die Frage nach den Branches, kommt der Wechsel trotzdem an", async () => {
  const backend = await openWithVariante();
  vi.spyOn(backend, "branches").mockRejectedValueOnce(new Error("kaputt"));

  await switchToBranch("variante");

  await waitFor(() => expect(shownObjects()).toHaveLength(3));
  await expectCurrentBranch("variante");
  expect(screen.queryByRole("progressbar")).toBeNull();
});
