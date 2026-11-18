import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

// Ergebnis prüfen und nachbessern (#369): ein Fenster, das main ans Wandende schiebt, während
// variante die Wand kürzt, ragt im Ergebnis heraus. Die Prüfung im Ergebnis nennt den Fehler
// mit „Einpassen“, „Verschieben…“ und „Weglassen“; „Merge abschließen“ bleibt ausgegraut, bis
// eine Nachbesserung ihn behebt.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus with wall-001 from (0, 0) to (4, 0), last committed on `main`. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The entry `name` of the context menu of the branch `branch`. */
async function branchMenu(branch: string, name: string): Promise<void> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  fireEvent.contextMenu(await within(list).findByRole("button", { name: branch }));
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

/**
 * Musterhaus with the 1.2 m wide window-001 at 2 m in wall-001, committed; on `variante` the
 * wall ends at (3.5, 0), on `main` the window moves to 3.2 m, each committed. Then „In main
 * mergen“ with every change kept and taken: the result shown, the window beyond the wall.
 */
async function resultWithAWindowBeyondItsWall(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  const accepted = async (call: Promise<{ status: string }>) =>
    expect((await call).status).toBe("ok");
  await accepted(
    backend.createWindow({
      hostRef: "wall-001",
      distance: 2,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "width", value: 1.2 }],
    }),
  );
  await accepted(backend.modelCommit("Fenster", ""));
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await accepted(
    backend.moveCorner({
      corner: { wallId: "wall-001", end: "end" },
      target: [3.5, 0],
      connections: [],
      bodies: [],
      staying: [],
    }),
  );
  await accepted(backend.modelCommit("Kürzer", ""));
  await branchMenu("main", "Wechseln");
  await waitFor(() =>
    expect(within(branchesPart()).getByRole("button", { name: "main" })).toHaveAttribute(
      "aria-current",
    ),
  );
  await accepted(backend.moveOpenings([{ entityId: "window-001", centerDistance: 3.2 }]));
  await accepted(backend.modelCommit("Fenster ans Ende", ""));

  await branchMenu("variante", "In main mergen");
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  fireEvent.click(
    await within(tab).findByRole("button", { name: "Alle ohne Widerspruch übernehmen" }),
  );
  await within(tab).findByRole("list", { name: "Prüfung des Ergebnisses" });
  return tab;
}

/** The repairs of window-001 in the check of the result. */
function repairs(tab: HTMLElement): HTMLElement {
  return within(within(tab).getByRole("list", { name: "Prüfung des Ergebnisses" })).getByRole(
    "group",
    { name: "Nachbessern von window-001" },
  );
}

test("an error in the result offers „Einpassen“, „Verschieben…“ and „Weglassen“ and greys out the finish until it is repaired", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const fix = vi.spyOn(backend, "mergeFix");
  const tab = await resultWithAWindowBeyondItsWall(backend);

  const check = within(tab).getByRole("list", { name: "Prüfung des Ergebnisses" });
  expect(within(check).getByText(/^window-001: .*window-001/)).toBeInTheDocument();
  expect(
    within(repairs(tab))
      .getAllByRole("button")
      .map((button) => button.textContent),
  ).toEqual(["Einpassen", "Verschieben…", "Weglassen"]);
  expect(within(tab).getByRole("button", { name: "Merge abschließen" })).toBeDisabled();

  fireEvent.click(within(repairs(tab)).getByRole("button", { name: "Einpassen" }));

  await waitFor(() =>
    expect(within(tab).getByRole("button", { name: "Merge abschließen" })).toBeEnabled(),
  );
  expect(fix).toHaveBeenCalledExactlyOnceWith("window-001", { kind: "fit" });
  expect(within(tab).queryByRole("list", { name: "Prüfung des Ergebnisses" })).toBeNull();
  expect(within(tab).getByRole("list", { name: "Nachbesserungen" })).toHaveTextContent(
    "window-001 eingepasst",
  );
});

test("„Verschieben…“ asks for the distance along the wall and moves the window there", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const fix = vi.spyOn(backend, "mergeFix");
  const tab = await resultWithAWindowBeyondItsWall(backend);

  fireEvent.click(within(repairs(tab)).getByRole("button", { name: "Verschieben…" }));
  const form = within(tab).getByRole("form", { name: "window-001 verschieben" });
  fireEvent.change(within(form).getByRole("textbox", { name: "Abstand entlang der Wand" }), {
    target: { value: "1,5" },
  });
  fireEvent.click(within(form).getByRole("button", { name: "Verschieben" }));

  await waitFor(() =>
    expect(within(tab).getByRole("button", { name: "Merge abschließen" })).toBeEnabled(),
  );
  expect(fix).toHaveBeenCalledExactlyOnceWith("window-001", { kind: "move", centerDistance: 1.5 });
});

test("„Weglassen“ takes the window out of the result", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const tab = await resultWithAWindowBeyondItsWall(backend);

  fireEvent.click(within(repairs(tab)).getByRole("button", { name: "Weglassen" }));

  await waitFor(() =>
    expect(within(tab).getByRole("button", { name: "Merge abschließen" })).toBeEnabled(),
  );
  expect(
    [...within(tab).getByRole("list", { name: "Ergebnis" }).children].map(
      (item) => item.firstElementChild?.textContent,
    ),
  ).toContain("Fenster window-001 gelöscht");
});
