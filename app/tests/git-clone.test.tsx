import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { gitPanel, listedBranches, openBranchList, expectCurrentBranch } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// „Von GitHub öffnen…“ im Menü Projekt und auf dem Startbildschirm (#407): Adresse und
// Zielordner, dann klont der Kern und öffnet das Projekt auf dem Standard-Branch. Ein Branch, den
// es nur auf dem Remote gibt, steht in der Liste des Branch-Knopfs („nur auf dem Remote“);
// Wechseln legt ihn lokal an.

const FOLDER = "C:\Projekte\Musterhaus";
const TARGET = "C:\Projekte\Zweiter Rechner";
const ADDRESS = "https://github.com/erika/musterhaus.git";

/**
 * Musterhaus in FOLDER, connected with ADDRESS, which holds `main` and `variante`; TARGET is an
 * empty folder the folder dialog chooses.
 */
async function backendWithRemote(): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project }, [TARGET]: { files: [] } },
    folderDialog: () => TARGET,
  });
  await backend.openProject(FOLDER);
  expect((await backend.connectRemote(ADDRESS)).status).toBe("ok");
  expect((await backend.createBranch("variante", null)).status).toBe("ok");
  expect((await backend.pushRemote()).status).toBe("ok");
  await backend.closeProject();
  return backend;
}

/** Opens Musterhaus from the start screen. */
async function open(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
}

/** The dialog „Von GitHub öffnen“ from the menu „Projekt“. */
async function openCloneDialog(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Von GitHub öffnen…" }));
  return screen.findByRole("dialog", { name: "Von GitHub öffnen" });
}

/** Fills the dialog with `address` and the folder of the folder dialog; presses „Öffnen“. */
async function clone(dialog: HTMLElement, address: string): Promise<void> {
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Adresse" }), {
    target: { value: address },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Ordner wählen…" }));
  await waitFor(() =>
    expect(within(dialog).getByRole("textbox", { name: "Zielordner" })).toHaveValue(TARGET),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Öffnen" }));
}

test("Öffnen ist ausgegraut, bis Adresse und Zielordner da sind", async () => {
  await open(await backendWithRemote());

  const dialog = await openCloneDialog();

  expect(within(dialog).getByRole("button", { name: "Öffnen" })).toBeDisabled();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Adresse" }), {
    target: { value: ADDRESS },
  });
  expect(within(dialog).getByRole("button", { name: "Öffnen" })).toBeDisabled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Ordner wählen…" }));
  await waitFor(() => expect(within(dialog).getByRole("button", { name: "Öffnen" })).toBeEnabled());
});

test("Klonen öffnet das Projekt auf dem Standard-Branch und trägt es in Zuletzt verwendet ein", async () => {
  const backend = await backendWithRemote();
  await open(backend);

  await clone(await openCloneDialog(), ADDRESS);

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await within(gitPanel()).findByText(ADDRESS);
  await expectCurrentBranch("main");
  expect(await backend.recentProjects()).toMatchObject([
    { folder: TARGET, name: "Musterhaus" },
    { folder: FOLDER, name: "Musterhaus" },
  ]);
});

test("auch der Startbildschirm hat Von GitHub öffnen…, das das Projekt klont und öffnet", async () => {
  const backend = await backendWithRemote();
  render(<App backend={backend} />);

  fireEvent.click(await screen.findByRole("button", { name: "Von GitHub öffnen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Von GitHub öffnen" });
  await clone(dialog, ADDRESS);

  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(screen.queryByRole("dialog", { name: "Von GitHub öffnen" })).toBeNull();
  await within(gitPanel()).findByText(ADDRESS);
  expect((await backend.recentProjects())[0]).toMatchObject({ folder: TARGET });
});

test("Abbrechen schließt Von GitHub öffnen auf dem Startbildschirm, der Startbildschirm bleibt", async () => {
  render(<App backend={await backendWithRemote()} />);
  fireEvent.click(await screen.findByRole("button", { name: "Von GitHub öffnen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Von GitHub öffnen" });

  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(screen.getByRole("button", { name: "Neues Projekt" })).toBeInTheDocument();
});

test("ein Branch nur auf dem Remote steht gekennzeichnet in der Liste, Wechseln legt ihn lokal an", async () => {
  await open(await backendWithRemote());
  await clone(await openCloneDialog(), ADDRESS);
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await expectCurrentBranch("main");

  expect(await listedBranches()).toEqual(["main (aktuell)", "variante nur auf dem Remote"]);
  const list = await openBranchList();
  fireEvent.click(await within(list).findByRole("option", { name: /^variante/ }));

  await expectCurrentBranch("variante");
  expect(await listedBranches()).toEqual(["main", "variante (aktuell)"]);
});

test("ein Remote außer Reichweite zeigt die Meldung im Dialog, und das Projekt bleibt offen", async () => {
  const backend = await backendWithRemote();
  await open(backend);
  const dialog = await openCloneDialog();

  await clone(dialog, "https://github.com/erika/gibt-es-nicht.git");

  expect(await within(dialog).findByRole("alert")).toHaveTextContent("Keine Verbindung zu GitHub");
  expect(screen.getByRole("img", { name: "Grundriss Erdgeschoss" })).toBeInTheDocument();
  expect((await backend.recentProjects())[0].folder).toBe(FOLDER);
});

test("ein Zielordner, der nicht leer ist, wird abgelehnt", async () => {
  const backend = await backendWithRemote();
  await open(backend);
  const dialog = await openCloneDialog();
  await clone(dialog, ADDRESS);
  await screen.findByText(ADDRESS);

  // Der geklonte Ordner ist nun ein Projekt: ein zweites Klonen dorthin scheitert.
  const second = await openCloneDialog();
  await clone(second, ADDRESS);

  expect(await within(second).findByRole("alert")).toHaveTextContent(
    `Der Ordner „${TARGET}“ ist nicht leer.`,
  );
});
