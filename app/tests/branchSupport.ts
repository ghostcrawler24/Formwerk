import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createElement } from "react";
import { expect } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { findToolButton, showAiTab } from "./shellButtons";

// The branch button of the panel Git and its list (#376), for every test that switches,
// creates, merges or deletes a branch through the UI.

/** The section „Verlauf“ of the panel Git, with the branch button in its head (#427). */
export function historyRegion(): HTMLElement {
  return within(gitPanel()).getByRole("region", { name: "Verlauf" });
}

/** The symbol button „Neuer Branch…“ in the head of the history: it opens the dialog (#427). */
export function newBranchButton(): HTMLElement {
  return within(historyRegion()).getByRole("button", { name: "Neuer Branch…" });
}

/** The panel Git. */
export function gitPanel(): HTMLElement {
  return screen.getByRole("region", { name: "Git" });
}

/**
 * The band „Neue Nummern“ (#463) of a merge that just started: the tab „Merge“ comes to the front
 * with it, so the band is only visible back in the tab „Git“.
 */
export async function findMovedBand(): Promise<HTMLElement> {
  const left = screen.getByRole("complementary", { name: "Linkes Panel" });
  await waitFor(() =>
    expect(within(left).getByRole("tab", { name: "Merge" })).toHaveAttribute("aria-selected", "true"),
  );
  fireEvent.click(within(left).getByRole("tab", { name: "Git" }));
  return within(gitPanel()).findByRole("note", { name: "Neue Nummern" });
}

/** The branch button at the top of the panel Git, once the branches are loaded. */
export function findBranchButton(): Promise<HTMLElement> {
  return within(gitPanel()).findByRole("button", { name: /^Aktueller Branch: / });
}

/** Waits until the branch button names `name` as the current branch. */
export async function expectCurrentBranch(name: string): Promise<void> {
  await waitFor(async () =>
    expect(await findBranchButton()).toHaveAccessibleName(`Aktueller Branch: ${name}`),
  );
}

/** The list of the branch button, folded out if it is not yet. */
export async function openBranchList(): Promise<HTMLElement> {
  const button = await findBranchButton();
  if (button.getAttribute("aria-expanded") !== "true") {
    fireEvent.click(button);
  }
  return within(gitPanel()).findByRole("listbox", { name: "Branches" });
}

/** The branches of the list by name, the current one with „ (aktuell)“. */
export async function listedBranches(): Promise<string[]> {
  const list = await openBranchList();
  return within(list)
    .getAllByRole("option")
    .map((option) => {
      // The Branch Code stands grey behind the name (#455).
      const label = [...option.childNodes]
        .filter((node) => !(node instanceof HTMLElement && node.classList.contains("git-branch-code")))
        .map((node) => node.textContent ?? "")
        .join("")
        .replace(/\s+/g, " ")
        .trim();
      return option.getAttribute("aria-current") === "true" ? `${label} (aktuell)` : label;
    });
}

/** A click on the branch `name` in the list: the switch to it. */
export async function switchToBranch(name: string): Promise<void> {
  const list = await openBranchList();
  fireEvent.click(await within(list).findByRole("option", { name }));
}

/** The entry `item` of the context menu of the branch `branch` in the list. */
export async function branchMenu(branch: string, item: string): Promise<void> {
  fireEvent.contextMenu(await branchOption(branch));
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
}

/** The option of the branch `name` in the list, folded out. */
export async function branchOption(name: string): Promise<HTMLElement> {
  const list = await openBranchList();
  return within(list).findByRole("option", { name });
}

/** „Neuer Branch…“ in the head of the history with `name` and „Anlegen“; returns the dialog. */
export async function createBranch(name: string): Promise<HTMLElement> {
  await findBranchButton();
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: name },
  });
  // The code follows the name; the button is enabled once the core has checked it (#455).
  const create = within(dialog).getByRole("button", { name: "Anlegen" });
  await waitFor(() => expect(create).toBeEnabled());
  fireEvent.click(create);
  return dialog;
}

/** Selects `id` in the panel *Bauteile*, in the view shown. */
export async function selectInPanel(id: string): Promise<void> {
  await showAiTab();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const region = within(right).getByRole("region", { name: "Bauteile" });
  fireEvent.click(await within(region).findByRole("button", { name: id }));
}

// Two branches of Musterhaus for the tests of views on a branch, overlays and the Compare Mode
// (#385, #392, #393, #394), named after what the branch `variante` changed.

const MUSTERHAUS = "C:\\Projekte\\Musterhaus";

/**
 * The mock with Musterhaus: in the Erdgeschoss wall-001 on y = 0 and wall-002 on y = 3, 4 m
 * long, 2.8 m high.
 */
export function twoWallsBackend(): MockBackendClient {
  const project = mockProject(MUSTERHAUS, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: MUSTERHAUS, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [MUSTERHAUS]: { project } },
  });
}

/**
 * Musterhaus with a window and a slab: wall-001 from (0, 0) to (6, 0) with window-001 at 1 m,
 * 1.2 m wide, and slab-001 from (10, 0) to (14, 3), 0.25 m thick.
 */
export function windowAndSlabBackend(): MockBackendClient {
  const project = mockProject(MUSTERHAUS, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  const outline: [number, number][] = [
    [10, 0],
    [14, 0],
    [14, 3],
    [10, 3],
  ];
  project.scenes = [
    {
      ...scene,
      openings: [
        {
          entityId: "window-001",
          hostId: "wall-001",
          kind: "window",
          centerDistance: 1,
          width: 1.2,
          bottom: 0.9,
          top: 2.15,
          ends: [
            [0.4, 0],
            [1.6, 0],
          ],
          exteriorSide: "left",
          locked: false,
          aiAccess: "free",
        },
      ],
      slabs: [
        {
          entityId: "slab-001",
          outline: outline.map((point) => ({ point, bulge: 0 })),
          thickness: 0.25,
          top: 0,
        },
      ],
      meshes: [...scene.meshes, mockSlabMesh("slab-001", outline, 0, 0.25)],
    },
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: MUSTERHAUS, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [MUSTERHAUS]: { project } },
  });
}

/**
 * Opens Musterhaus of `backend` (see {@link twoWallsBackend}, {@link windowAndSlabBackend}),
 * lets `change` change the new branch `variante`, commits it and switches back to `main`;
 * returns the floor plan of the Erdgeschoss on `main`.
 */
export async function withVariante(
  backend: MockBackendClient,
  title: string,
  change: () => Promise<void>,
): Promise<HTMLElement> {
  render(createElement(App, { backend }));
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  await change();
  expect((await backend.modelCommit(title, "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/**
 * Musterhaus opened, with the branch `variante`, where wall-001 is 3 m high and wall-002 is
 * deleted, committed („Höher, ohne wall-002“); `main` is current again. Returns its floor plan.
 */
export function varianteHigherWithoutWall002(backend: MockBackendClient): Promise<HTMLElement> {
  return withVariante(backend, "Höher, ohne wall-002", async () => {
    const height = await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
    expect(height.status).toBe("ok");
    expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  });
}

/**
 * Musterhaus opened, with the branch `variante`, where wall-001 is moved 1 m down, so that its
 * floor plan has other triangles than on `main`, and wall-002 is deleted, committed
 * („Verschoben“); `main` is current again. Returns its floor plan.
 */
export function varianteMovedWithoutWall002(backend: MockBackendClient): Promise<HTMLElement> {
  return withVariante(backend, "Verschoben", async () => {
    expect((await backend.moveObjects(["wall-001"], [0, -1])).status).toBe("ok");
    expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
  });
}

/**
 * Musterhaus opened, with the branch `variante`, where wall-002 is deleted and a comment „Höhe
 * prüfen“ sits at wall-001, committed; `main` is current again, without a comment. Returns its
 * floor plan.
 */
export function varianteWithoutWall002WithComment(
  backend: MockBackendClient,
): Promise<HTMLElement> {
  return withVariante(backend, "Ohne wall-002, mit Kommentar", async () => {
    expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");
    expect((await backend.createComment(["wall-001"], "Höhe prüfen")).status).toBe("ok");
  });
}
