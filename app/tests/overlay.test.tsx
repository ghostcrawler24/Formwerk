import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { viewportContent } from "../src/viewport";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  switchToBranch,
  twoWallsBackend,
  varianteHigherWithoutWall002,
} from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";

// Branches überlagern (#392): Im Kopf einer View wählt „Überlagern“ weitere Model Branches. Ihre
// Bauteile erscheinen als dünne Linien in der Farbe des Branch (wie eine Pause), nicht
// auswählbar, unter dem Inhalt der View. Mehrere Branches gleichzeitig; abwählen entfernt sie.

afterEach(() => {
  vi.restoreAllMocks();
});

/** The floor plan of the Erdgeschoss on the current branch. */
function plan(): Promise<HTMLElement> {
  return screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
}

/** The head of the shown view: the group „Überlagern“. */
function overlayGroup(): Promise<HTMLElement> {
  return screen.findByRole("group", { name: "Überlagern" });
}

/** The branches the group offers, in its order. */
async function offered(): Promise<(string | undefined)[]> {
  return within(await overlayGroup())
    .getAllByRole("checkbox")
    .map((box) => (box as HTMLInputElement).labels?.[0]?.textContent ?? undefined);
}

/** Ticks or unticks the branch `name` in the head. */
async function overlay(name: string): Promise<void> {
  fireEvent.click(within(await overlayGroup()).getByRole("checkbox", { name }));
}

/** On the body of wall-001 / wall-002, beside the axis, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };
const ON_WALL_002: Metres = { x: 2, y: 3.04 };

test("„Überlagern“ in the head draws the walls of the chosen branch as thin lines in its colour, under the content", async () => {
  const backend = twoWallsBackend();
  const scene = vi.spyOn(backend, "branchScene");
  await varianteHigherWithoutWall002(backend);

  const view = await plan();
  expect(viewportContent(view)?.overlays).toEqual([]);
  await overlay("variante");

  await waitFor(() => expect(viewportContent(view)?.overlays).toHaveLength(1));
  const [shown] = viewportContent(view)?.overlays ?? [];
  expect(shown).toMatchObject({ id: "variante", entityIds: ["wall-001"] });
  expect(shown.colour).toMatch(/^var\(--branch-\d\)$/);
  expect(scene).toHaveBeenCalledWith("variante", "storey-ground", null);
  // The content stays as it is.
  expect(viewportContent(view)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("an overlaid branch cannot be selected, by click or rectangle", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  // On variante wall-002 is deleted: overlay main, which still has it.
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  const view = await plan();
  expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]);

  await overlay("main");
  await waitFor(() =>
    expect(viewportContent(view)?.overlays.map((one) => one.entityIds)).toEqual([
      ["wall-001", "wall-002"],
    ]),
  );
  const centre = viewportContent(view)?.centre;
  fireEvent.click(view, clientPoint(view, ON_WALL_002, centre));
  expect(viewportContent(view)?.highlightedIds).toEqual([]);
  // What the view itself shows can still be selected.
  fireEvent.click(view, clientPoint(view, ON_WALL_001, centre));
  expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]);
  // A rectangle over the overlaid wall-002 alone takes nothing, and the selection is gone.
  const corner = (at: Metres) => clientPoint(view, at, centre);
  fireEvent.pointerDown(view, { button: 0, buttons: 1, ...corner({ x: 1, y: 2 }), pointerId: 1 });
  fireEvent.pointerMove(view, { buttons: 1, ...corner({ x: 3, y: 4 }), pointerId: 1 });
  fireEvent.pointerUp(view, { button: 0, buttons: 0, ...corner({ x: 3, y: 4 }), pointerId: 1 });
  expect(viewportContent(view)?.highlightedIds).toEqual([]);
});

test("several branches overlay at once, each in a colour of its own, and deselecting takes one away", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await createBranch("skizze");
  await expectCurrentBranch("skizze");
  await switchToBranch("main");
  await expectCurrentBranch("main");

  const view = await plan();
  // The branches to choose are the others, not the current one.
  expect(await offered()).toEqual(["skizze", "variante"]);
  await overlay("variante");
  await overlay("skizze");
  await waitFor(() => expect(viewportContent(view)?.overlays).toHaveLength(2));
  const [first, second] = viewportContent(view)?.overlays ?? [];
  expect(first.colour).not.toBe(second.colour);

  await overlay("variante");
  await waitFor(() =>
    expect(viewportContent(view)?.overlays.map((one) => one.id)).toEqual(["skizze"]),
  );
  await overlay("skizze");
  await waitFor(() => expect(viewportContent(view)?.overlays).toEqual([]));
});

test("the overlays belong to the view and stay while another tab is shown; a view on a branch has the choice too, without its own branch", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await overlay("variante");
  await waitFor(async () => expect(viewportContent(await plan())?.overlays).toHaveLength(1));

  await branchMenu("variante", "View auf Branch öffnen");
  const branchView = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  expect(await offered()).toEqual(["main"]);
  expect(viewportContent(branchView)?.overlays).toEqual([]);

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Erdgeschoss · main" }));
  await waitFor(async () => expect(viewportContent(await plan())?.overlays).toHaveLength(1));
});

test("a deleted branch is offered no more at once, without a new state of the project", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  expect(await offered()).toEqual(["variante"]);

  await branchMenu("variante", "Löschen");
  const dialog = await screen.findByRole("dialog", { name: "Branch löschen" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Löschen" }));

  await waitFor(() => expect(screen.queryByRole("checkbox", { name: "variante" })).toBeNull());
});
