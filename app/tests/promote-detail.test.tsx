import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { ComponentEntry, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent } from "../src/viewport";
import {
  contextMenuActions,
  petPaletteActions,
  type OfferedEditAction,
} from "../src/workspace/EditActions";
import type { UndrawnKind } from "../src/workspace/ComponentKinds";
import { selectInPanel } from "./branchSupport";
import { openThreeD } from "./compareSupport";
import { clientPoint, openFloorPlan } from "./planSupport";
import { findToolButton, showAiTab, showOtherPanels } from "./shellButtons";

/*
 * „Detail fördern“ und „Detail zurücknehmen“ in der App (#647): in der Topbar, in der Pet Palette,
 * im Kontextmenü des Grundrisses und der Bauteil-Liste und mit rechts direkt auf das Detail in 3D.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const PROMOTE = "Detail fördern";
const DEMOTE = "Detail zurücknehmen";

/** A window 1.2 m wide round `centre` along wall-001. */
function windowAt(entityId: string, centre: number): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind: "window",
    centerDistance: centre,
    width: 1.2,
    bottom: 0.9,
    top: 2.3,
    ends: [
      [centre - 0.6, 0],
      [centre + 0.6, 0],
    ],
    exteriorSide: "left",
    locked: false,
    aiAccess: "free",
  };
}

const FRAME = { id: "part-001", objectType: "part", hostId: "window-001", detail: "frame" };

/** Musterhaus with window-001 and window-002 in wall-001 and what `more` lists. */
function backendWith(more: readonly (ComponentEntry & { detail?: string })[] = []) {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [windowAt("window-001", 3), windowAt("window-002", 5)] }];
  const storeyId = "storey-ground";
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId },
          { id: "window-001", objectType: "window", hostId: "wall-001", storeyId },
          { id: "window-002", objectType: "window", hostId: "wall-001", storeyId },
          ...more,
        ],
      },
    },
    attributes: { layer: [{ id: "layer-001", values: { name: "Wand", visible: true } }] },
  });
}

function command(name: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

function hint(): string {
  return document.querySelector(".statusbar-hint")?.textContent ?? "";
}

async function opened(backend: MockBackendClient): Promise<HTMLElement> {
  const plan = await openFloorPlan(backend);
  await findToolButton("Wand");
  return plan;
}

/** The middle of the opening round `centre` in `plan`, whose view has the middle of wall-001. */
const atOpening = (plan: HTMLElement, centre: number) =>
  clientPoint(plan, { x: centre, y: 0 }, { x: 3, y: 0 });

/** Selects exactly `ids`, by *Suchen & Auswählen*, whose answer they are. */
async function selectAll(backend: MockBackendClient, ids: string[]): Promise<void> {
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  const answer = vi.spyOn(backend, "selectByCriteria").mockResolvedValue({ status: "ok", data: ids });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));
  await waitFor(() => expect(hint()).toContain(`${ids.length} Bauteile ausgewählt`));
  answer.mockRestore();
}

/** Starts „Detail fördern“ from the topbar; the details its dialog offers. */
async function openChoice(): Promise<HTMLElement[]> {
  await waitFor(() => expect(command(PROMOTE)).toBeEnabled());
  fireEvent.click(command(PROMOTE));
  const dialog = await screen.findByRole("dialog", { name: PROMOTE });
  return within(within(dialog).getByRole("group", { name: "Details" })).getAllByRole("button");
}

const names = (elements: readonly HTMLElement[]) => elements.map(({ textContent }) => textContent);

/** The first row `id` of the panel „Bauteile“, which lists a selected component once more on top. */
async function row(id: string): Promise<HTMLElement> {
  const panel = screen.getByRole("region", { name: "Bauteile" });
  return (await within(panel).findAllByRole("button", { name: id }))[0]!;
}

/** The IDs of the promoted details of `backend`. */
async function partsIn(backend: MockBackendClient): Promise<string[]> {
  const list = await backend.componentList();
  return list.status === "ok"
    ? list.data.filter(({ objectType }) => objectType === "part").map(({ id }) => id)
    : [];
}

test("the dialog offers the details the window has; the promoted one is selected, taken back the window", async () => {
  const backend = backendWith();
  await opened(backend);
  expect(command(PROMOTE)).toBeDisabled();
  expect(command(DEMOTE)).toBeDisabled();

  await selectInPanel("window-001");
  const details = await openChoice();
  // Without a sill, which is no detail then.
  expect(names(details)).toEqual(["Rahmen", "Verglasung"]);
  fireEvent.click(details[0]!);

  await waitFor(() => expect(hint()).toContain("part-001"));
  expect(screen.queryByRole("dialog", { name: PROMOTE })).toBeNull();
  expect(command(PROMOTE)).toBeDisabled();
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());

  await selectInPanel("window-001");
  expect(names(await openChoice())).toEqual(["Verglasung"]);
  fireEvent.click(screen.getByRole("button", { name: "Abbrechen" }));

  // The list shows the detail by its name.
  await selectInPanel("Rahmen");
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());
  fireEvent.click(command(DEMOTE));
  await waitFor(() => expect(hint()).toContain("window-001"));
  expect(await partsIn(backend)).toEqual([]);

  // One Undo Step each.
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(async () => expect(await partsIn(backend)).toEqual(["part-001"]));
});

test("with every detail promoted the dialog says so", async () => {
  await opened(
    backendWith([
      FRAME,
      { id: "part-002", objectType: "part", hostId: "window-001", detail: "glazing" } as never,
    ]),
  );
  await selectInPanel("window-001");
  await waitFor(() => expect(command(PROMOTE)).toBeEnabled());
  fireEvent.click(command(PROMOTE));

  const dialog = await screen.findByRole("dialog", { name: PROMOTE });
  expect(dialog).toHaveTextContent("Jedes Detail von window-001 ist schon gefördert.");
});

test("a detail something sits in stays, and the action says why", async () => {
  await opened(
    backendWith([FRAME, { id: "freeform-001", objectType: "freeform", hostId: "part-001" }]),
  );
  await selectInPanel("part-001");

  await waitFor(() =>
    expect(command(DEMOTE)).toHaveAttribute(
      "title",
      "In part-001 sitzt noch freeform-001: erst mit „Aus Block lösen“ herausnehmen.",
    ),
  );
  expect(command(DEMOTE)).toBeDisabled();
  fireEvent.contextMenu(await row("part-001"));
  const entry = within(await screen.findByRole("menu")).getByRole("menuitem", { name: DEMOTE });
  expect(entry).toHaveAttribute("aria-disabled", "true");
  expect(entry).toHaveAttribute("title", expect.stringContaining("sitzt noch freeform-001"));
  // Read without waiting for the tooltip, which the keyboard does not bring at all (#652).
  expect(within(screen.getByRole("menu")).getByText(/sitzt noch freeform-001: erst mit „Aus Block lösen“/)).toBeVisible();
});

test("„Löschen“ of a detail says that it was taken back", async () => {
  await opened(backendWith([FRAME]));
  await selectInPanel("part-001");
  await waitFor(() => expect(hint()).toContain("part-001"));
  fireEvent.keyDown(document.body, { key: "Delete" });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Detail zurückgenommen statt gelöscht: Rahmen von window-001. Seine Werte stehen wieder dort.",
  );
});

test("a right click in the list names the details one by one, and takes a promoted one back", async () => {
  const backend = backendWith();
  await opened(backend);
  await selectInPanel("wall-001");

  fireEvent.contextMenu(await row("window-002"));
  const menu = await screen.findByRole("menu");
  expect(names(within(menu).getAllByRole("menuitem"))).toEqual([
    "Rahmen fördern",
    "Verglasung fördern",
  ]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Verglasung fördern" }));
  await waitFor(() => expect(hint()).toContain("part-001"));

  fireEvent.contextMenu(await row("Verglasung"));
  fireEvent.click(await screen.findByRole("menuitem", { name: DEMOTE }));
  await waitFor(() => expect(hint()).toContain("window-002"));
  expect(await partsIn(backend)).toEqual([]);
});

test("a right click on the glass in 3D offers it first and selects what it makes", async () => {
  const backend = backendWith();
  const promote = vi.spyOn(backend, "promotePart");
  await opened(backend);
  const view = await openThreeD();
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toContain("window-001"));

  // The middle of the window, which is the middle of the wall: the glass.
  fireEvent.contextMenu(view, { button: 2, clientX: 400, clientY: 300 });
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(hint()).toContain("window-001"));
  expect(names(within(menu).getAllByRole("menuitem"))).toEqual([
    "Verglasung fördern",
    "Rahmen fördern",
    "Eigenschaften",
  ]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Verglasung fördern" }));

  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toEqual(["part-001"]));
  expect(promote).toHaveBeenCalledExactlyOnceWith({ entityId: "window-001", part: "glazing" });
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());
  fireEvent.contextMenu(view, { button: 2, clientX: 400, clientY: 300 });
  fireEvent.click(await screen.findByRole("menuitem", { name: DEMOTE }));
  await waitFor(() => expect(hint()).toContain("window-001"));
});

test("the Pet Palette and the context menu of the plan offer them where they fit, one component at a time", () => {
  const openings = [windowAt("window-001", 3), windowAt("window-002", 5)];
  const { walls } = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
  ]);
  const details = {
    openings: new Set(["window-001", "window-002"]),
    parts: new Map([
      ["part-001", { hostId: "window-001", subblocks: [] }],
      ["part-002", { hostId: "window-001", subblocks: [] }],
    ]),
  };
  const at = (ids: string[]) => {
    const place = {
      hotspot: { kind: "body", entityId: ids[0]! },
      slabs: [],
      openings,
      details,
    } as const;
    const own = (offered: readonly OfferedEditAction[]) =>
      offered
        .filter(({ action }) => [PROMOTE, DEMOTE].includes(action.name))
        .map(({ action, reason }) => [action.name, reason]);
    const selection = new Set(ids);
    const palette = own(petPaletteActions("body", selection, walls, undefined, place));
    expect(own(contextMenuActions(selection, walls, undefined, place))).toEqual(palette);
    return palette;
  };

  expect(at(["wall-001"])).toEqual([]);
  expect(at(["window-001"])).toEqual([[PROMOTE, null]]);
  expect(at(["window-001", "window-002"])).toEqual([
    [PROMOTE, "Nur eine Öffnung auf einmal: Jede hat ihre eigenen Details. Für mehrere gilt ihr Typ."],
  ]);
  expect(at(["part-001"])).toEqual([[DEMOTE, null]]);
  expect(at(["part-001", "part-002"])).toEqual([
    [DEMOTE, "Nur ein Detail auf einmal. „Löschen“ nimmt mehrere zurück."],
  ]);
});

test("a click in the plan on the window of the selected detail opens the Pet Palette of the detail, which selects the window too", async () => {
  const plan = await opened(backendWith([FRAME]));
  await selectInPanel("part-001");
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());

  fireEvent.click(plan, atOpening(plan, 3));
  const palette = await screen.findByRole("toolbar", { name: "Pet Palette" });
  expect(hint()).toContain("part-001");
  const offered = within(palette).getAllByRole("button");
  expect(offered.map((entry) => entry.getAttribute("aria-label"))).toEqual([
    "Löschen",
    "Auf Geschoss",
    DEMOTE,
    "Host auswählen",
  ]);
  fireEvent.click(within(palette).getByRole("button", { name: "Host auswählen" }));

  await waitFor(() => expect(hint()).toContain("window-001"));
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();
});

test("„Detail zurücknehmen“ stands in the Pet Palette and the context menu of the plan", async () => {
  const backend = backendWith([FRAME]);
  const plan = await opened(backend);
  await selectInPanel("part-001");
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());

  fireEvent.contextMenu(plan, { button: 2, ...atOpening(plan, 3) });
  const menu = await screen.findByRole("menu");
  expect(hint()).toContain("part-001");
  expect(within(menu).getByRole("menuitem", { name: DEMOTE })).not.toHaveAttribute(
    "aria-disabled",
    "true",
  );
  fireEvent.keyDown(document.body, { key: "Escape" });
  await selectInPanel("part-001");

  fireEvent.click(plan, atOpening(plan, 3));
  const palette = await screen.findByRole("toolbar", { name: "Pet Palette" });
  fireEvent.click(within(palette).getByRole("button", { name: DEMOTE }));
  await waitFor(async () => expect(await partsIn(backend)).toEqual([]));
  await waitFor(() => expect(hint()).toContain("window-001"));
});

test("another window in the plan is selected as ever while a detail is", async () => {
  const plan = await opened(backendWith([FRAME]));
  await selectInPanel("part-001");
  await waitFor(() => expect(command(DEMOTE)).toBeEnabled());

  fireEvent.click(plan, atOpening(plan, 5));
  await waitFor(() => expect(hint()).toContain("window-002"));
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();

  await selectInPanel("part-001");
  await waitFor(() => expect(hint()).toContain("part-001"));
  fireEvent.contextMenu(plan, { button: 2, ...atOpening(plan, 5) });
  await screen.findByRole("menu");
  expect(hint()).toContain("window-002");
});

test("a detail selected with its window or its wall refuses nothing they can", () => {
  const openings = [windowAt("window-001", 3)];
  const { walls } = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
    { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 6, y: 3 } },
  ]);
  const details = {
    openings: new Set(["window-001"]),
    parts: new Map([["part-001", { hostId: "window-001", subblocks: [] }]]),
  };
  const at = (ids: string[]) => {
    const place = {
      hotspot: { kind: "body", entityId: ids[0]! },
      slabs: [],
      openings,
      details,
    } as const;
    const of = (offered: readonly OfferedEditAction[]) =>
      offered
        .filter(({ action }) => !action.kinds.includes("part"))
        .map(({ action, reason }) => [action.name, reason]);
    const selection = new Set(ids);
    return {
      palette: of(petPaletteActions("body", selection, walls, undefined, place)),
      menu: of(contextMenuActions(selection, walls, undefined, place)),
    };
  };

  expect(at(["window-001", "part-001"])).toEqual(at(["window-001"]));
  expect(at(["wall-001", "part-001"])).toEqual(at(["wall-001"]));
  // Without its host it refuses them as before.
  expect(new Set(at(["wall-002", "part-001"]).palette.map(([, reason]) => reason))).toEqual(
    new Set(["Nicht möglich mit einem Bauteil ohne Zeichenwerkzeug in der Auswahl."]),
  );
});

test.each(["part-001", "freeform-001"])("with the wall %s sits in selected too the keys of „Drehen“ and „Multiplizieren“ start, and the wall alone is sent", async (hosted) => {
  const backend = backendWith([
    FRAME,
    { id: "freeform-001", objectType: "freeform", hostId: "part-001" },
  ]);
  const transform = vi.spyOn(backend, "transformObjects");
  const plan = await opened(backend);
  await selectAll(backend, ["wall-001", hosted]);

  fireEvent.keyDown(document.body, { key: "u", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Multiplizieren" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  await waitFor(() => expect(hint()).toMatch(/Drehzentrum/));
  for (const point of [
    { x: 3, y: 1 },
    { x: 4, y: 1 },
    { x: 3, y: 2 },
  ]) {
    const place = clientPoint(plan, point, { x: 3, y: 0 });
    fireEvent.pointerMove(plan, { ...place, pointerId: 1 });
    fireEvent.click(plan, place);
  }
  await waitFor(() =>
    expect(transform).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ entityIds: ["wall-001"] }),
    ),
  );
});

test.each([
  ["Drehen", "e"],
  ["Spiegeln", "m"],
  ["Multiplizieren", "u"],
])("the key of „%s“ says why it does nothing with a detail alone", async (_name, key) => {
  await opened(backendWith([FRAME]));
  await selectInPanel("part-001");
  await waitFor(() => expect(hint()).toContain("part-001"));

  fireEvent.keyDown(document.body, { key, ctrlKey: true });

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Nicht möglich mit einem Bauteil ohne Zeichenwerkzeug in der Auswahl.",
  );
  expect(hint()).toContain("part-001");
});

test("a Freiform or an Objekt selected with a host at any distance above it refuses nothing either", () => {
  const { walls } = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
    { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 6, y: 3 } },
  ]);
  const at = (ids: string[]) => {
    const place = {
      hotspot: { kind: "body", entityId: ids[0]! },
      slabs: [],
      openings: [windowAt("window-001", 3)],
      details: {
        openings: new Set(["window-001"]),
        parts: new Map([["part-001", { hostId: "window-001", subblocks: ["freeform-001"] }]]),
      },
      // generic-001 in freeform-001 in part-001; freeform-008 and freeform-009 in a circle.
      nestable: new Map<string, { kind: UndrawnKind; hostId: string }>([
        ["freeform-001", { kind: "freeform", hostId: "part-001" }],
        ["generic-001", { kind: "genericObject", hostId: "freeform-001" }],
        ["freeform-008", { kind: "freeform", hostId: "freeform-009" }],
        ["freeform-009", { kind: "freeform", hostId: "freeform-008" }],
      ]),
    } as const;
    const of = (offered: readonly OfferedEditAction[]) =>
      offered
        .filter(({ action }) => !action.kinds.includes("freeform"))
        .map(({ action, reason }) => [action.name, reason]);
    const selection = new Set(ids);
    return {
      palette: of(petPaletteActions("body", selection, walls, undefined, place)),
      menu: of(contextMenuActions(selection, walls, undefined, place)),
    };
  };

  for (const hosted of ["freeform-001", "generic-001"]) {
    expect(at(["wall-001", hosted])).toEqual(at(["wall-001"]));
    expect(at(["window-001", hosted])).toEqual(at(["window-001"]));
  }
  for (const other of ["generic-001", "freeform-008"]) {
    expect(new Set(at(["wall-002", other]).palette.map(([, reason]) => reason))).toEqual(
      new Set(["Nicht möglich mit einem Bauteil ohne Zeichenwerkzeug in der Auswahl."]),
    );
  }
});

test("choosing an entry of the open menu ends the choice of a host", async () => {
  const inWindow = { id: "freeform-001", objectType: "freeform", hostId: "window-001" };
  const backend = backendWith([inWindow]);
  await opened(backend);
  // The Freiform goes with its window, so the window alone counts.
  await selectAll(backend, ["window-001", "freeform-001"]);
  await showAiTab();

  fireEvent.contextMenu(await row("window-001"));
  const entry = await screen.findByRole("menuitem", { name: "Rahmen fördern" });
  fireEvent.click(command("In Block aufnehmen"));
  await waitFor(() => expect(hint()).toContain("Host für 1 Bauteil anklicken"));
  fireEvent.click(entry);

  await waitFor(async () => expect(await partsIn(backend)).toEqual(["part-001"]));
  await waitFor(() => expect(hint()).toContain("part-001"));
  expect(hint()).not.toContain("Host für");
});

test("with its window selected too „Detail fördern“ works for the window, in the plan and in 3D", async () => {
  const backend = backendWith([FRAME]);
  await opened(backend);
  await selectAll(backend, ["window-001", "part-001"]);
  expect(names(await openChoice())).toEqual(["Verglasung"]);
  fireEvent.click(screen.getByRole("button", { name: "Abbrechen" }));

  const view = await openThreeD();
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toContain("window-001"));
  await selectAll(backend, ["window-001", "part-001"]);
  await waitFor(() => expect(command(PROMOTE)).toBeEnabled());
  // The middle of the window: the glass.
  fireEvent.contextMenu(view, { button: 2, clientX: 400, clientY: 300 });
  const menu = await screen.findByRole("menu");
  expect(names(within(menu).getAllByRole("menuitem"))).toEqual([
    "Verglasung fördern",
    DEMOTE,
    "Eigenschaften",
  ]);
});

test.each([
  ["Rahmen fördern", "window-001", "promotePart"],
  [DEMOTE, "part-002", "demotePart"],
] as const)("„%s“ of the context menu is sent once while the core works on it", async (entry, id, method) => {
  const backend = backendWith([
    { id: "part-002", objectType: "part", hostId: "window-002", detail: "frame" },
  ]);
  const sent = vi.spyOn(backend, method).mockReturnValue(new Promise<never>(() => {}));
  await opened(backend);
  await selectInPanel(id);

  for (let times = 0; times < 2; times += 1) {
    fireEvent.contextMenu(await row(id));
    fireEvent.click(await screen.findByRole("menuitem", { name: entry }));
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  }

  expect(sent).toHaveBeenCalledTimes(1);
});
