import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  contextMenuActions,
  petPaletteActions,
  type OfferedEditAction,
} from "../src/workspace/EditActions";
import { selectInPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showAiTab, showOtherPanels } from "./shellButtons";

/*
 * „In Block aufnehmen“ und „Aus Block lösen“ (#642): Freiform und Objekt haben keinen Körper in
 * der Szene. Man wählt sie z. B. in der Bauteil-Liste, startet die Aktion in der Topbar, im
 * Kontextmenü der Liste oder an einem Bauteil mit Körper in der Pet Palette, und nennt den Host mit
 * einem Klick im Grundriss, in 3D oder in der Liste; Escape bricht ab.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const TAKE = "In Block aufnehmen";
const RELEASE = "Aus Block lösen";
const ONE = "Host für 1 Bauteil anklicken";

/** The middle of the view: between wall-001 on y = 0 and wall-002 on y = 3. */
const CENTRE: Metres = { x: 2, y: 1.5 };
const ON_WALL_002: Metres = { x: 1, y: 3 };

/** wall-001 and wall-002 on the Erdgeschoss with a Freiform and an Objekt, freeform-002 in the first. */
function backendWithFreeforms(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  const storeyId = "storey-ground";
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId },
          { id: "wall-002", objectType: "wall", storeyId },
          { id: "freeform-001", objectType: "freeform", storeyId },
          { id: "freeform-002", objectType: "freeform", hostId: "freeform-001" },
          { id: "generic-001", objectType: "genericObject", storeyId },
        ],
      },
    },
  });
}

/** Opens Musterhaus with `backend`; the plan once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await showAiTab();
  return plan;
}

function command(name: string): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("button", { name });
}

/** Selects `id` in the Bauteil-Liste and starts „In Block aufnehmen“ from the topbar. */
async function startTaking(id: string): Promise<void> {
  await selectInPanel(id);
  await waitFor(() => expect(command(TAKE)).toBeEnabled());
  fireEvent.click(command(TAKE));
  await expectHint(ONE);
}

function click(plan: HTMLElement, point: Metres): void {
  const at = clientPoint(plan, point, CENTRE);
  fireEvent.pointerMove(plan, { ...at, pointerId: 1 });
  fireEvent.click(plan, at);
}

function hint(): string {
  return document.querySelector(".statusbar-hint")?.textContent ?? "";
}

async function expectHint(text: string): Promise<void> {
  await waitFor(() => expect(hint()).toContain(text));
}

/** The row `id` of the Bauteil-Liste. */
function row(id: string): HTMLElement {
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  return within(within(right).getByRole("region", { name: "Bauteile" })).getByRole("button", {
    name: id,
  });
}

async function hostOf(backend: MockBackendClient, id: string): Promise<string | null | undefined> {
  const list = await backend.componentList();
  const entry = list.status === "ok" ? list.data.find((listed) => listed.id === id) : undefined;
  return entry === undefined ? undefined : (entry.hostId ?? null);
}

test("a Freiform chosen in the list goes into the wall clicked in the plan, and out again", async () => {
  const backend = backendWithFreeforms();
  const plan = await openPlan(backend);
  expect(command(TAKE)).toBeDisabled();
  expect(command(RELEASE)).toBeDisabled();

  await startTaking("freeform-001");
  expect(command(RELEASE)).toBeDisabled();
  // Beside every component nothing happens, and the choice goes on.
  click(plan, { x: 2, y: 1.5 });
  expect(hint()).toContain(ONE);
  click(plan, ON_WALL_002);

  await waitFor(async () => expect(await hostOf(backend, "freeform-001")).toBe("wall-002"));
  // It stays selected, now in a component, so it can come out.
  await waitFor(() => expect(command(RELEASE)).toBeEnabled());
  expect(hint()).toContain("freeform-001");
  fireEvent.click(command(RELEASE));
  await waitFor(async () => expect(await hostOf(backend, "freeform-001")).toBeNull());
  await waitFor(() => expect(command(RELEASE)).toBeDisabled());
});

test("the choice of the host goes on in 3D, where Escape ends it without a change", async () => {
  const backend = backendWithFreeforms();
  const moveIntoBlock = vi.spyOn(backend, "moveIntoBlock");
  await openPlan(backend);
  await startTaking("generic-001");

  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });
  await expectHint(ONE);
  // The list names the host there as well, and selects nothing meanwhile.
  fireEvent.click(row("wall-001"));
  await waitFor(async () => expect(await hostOf(backend, "generic-001")).toBe("wall-001"));
  await waitFor(() => expect(hint()).not.toContain(ONE));
  expect(moveIntoBlock).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["generic-001"],
    hostRef: "wall-001",
  });

  await selectInPanel("generic-001");
  await waitFor(() => expect(command(RELEASE)).toBeEnabled());
  fireEvent.click(command(TAKE));
  await expectHint(ONE);
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(hint()).not.toContain(ONE));
  // The first Escape took back only the choice.
  expect(hint()).toContain("generic-001");
  expect(moveIntoBlock).toHaveBeenCalledOnce();
});

test("a host that sits in the component is refused with a message, and another click goes on", async () => {
  const backend = backendWithFreeforms();
  const plan = await openPlan(backend);
  await startTaking("freeform-001");

  fireEvent.click(row("freeform-002"));

  expect(await screen.findByRole("alert")).toHaveTextContent(
    "freeform-002 sitzt selbst in freeform-001.",
  );
  expect(hint()).toContain(ONE);
  click(plan, ON_WALL_002);
  await waitFor(async () => expect(await hostOf(backend, "freeform-001")).toBe("wall-002"));
});

test("Escape, the action again and a tool end the choice in the plan", async () => {
  const backend = backendWithFreeforms();
  await openPlan(backend);
  fireEvent.click(row("generic-001"));
  await waitFor(() => expect(command(TAKE)).toBeEnabled());
  const move = vi.spyOn(backend, "moveIntoBlock");

  for (const end of [
    () => fireEvent.keyDown(document.body, { key: "Escape" }),
    () => fireEvent.click(command(TAKE)),
    () => fireEvent.keyDown(document.body, { key: "w" }),
  ]) {
    fireEvent.click(command(TAKE));
    await expectHint(ONE);
    end();
    await waitFor(() => expect(hint()).not.toContain(ONE));
  }
  expect(move).not.toHaveBeenCalled();
});

test("a right click on a Freiform in the list offers both", async () => {
  const backend = backendWithFreeforms();
  const move = vi.spyOn(backend, "moveIntoBlock");
  const plan = await openPlan(backend);

  // A wall has no such menu.
  fireEvent.contextMenu(row("wall-001"));
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.contextMenu(row("freeform-001"));
  const entries = within(await screen.findByRole("menu")).getAllByRole("menuitem");
  expect(entries.map((entry) => entry.textContent)).toEqual([TAKE, RELEASE]);
  expect(entries[1]).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(entries[0]);
  await expectHint(ONE);
  click(plan, ON_WALL_002);
  await waitFor(() =>
    expect(move).toHaveBeenLastCalledWith({ entityIds: ["freeform-001"], hostRef: "wall-002" }),
  );
});

test("all Freiformen „Suchen & Auswählen“ selects go in as one change, which Rückgängig takes back", async () => {
  const backend = backendWithFreeforms();
  const move = vi.spyOn(backend, "moveIntoBlock");
  const plan = await openPlan(backend);
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Suchen & Auswählen" });
  fireEvent.change(within(panel).getByRole("combobox", { name: "Wert" }), {
    target: { value: "freeform" },
  });
  fireEvent.click(within(panel).getByRole("button", { name: "Auswählen" }));
  await expectHint("2 Bauteile ausgewählt");

  fireEvent.click(command(TAKE));
  await expectHint("Host für 2 Bauteile anklicken");
  click(plan, ON_WALL_002);

  await waitFor(async () => expect(await hostOf(backend, "freeform-001")).toBe("wall-002"));
  expect(move).toHaveBeenCalledExactlyOnceWith({
    entityIds: ["freeform-001", "freeform-002"],
    hostRef: "wall-002",
  });
  expect(await hostOf(backend, "freeform-002")).toBe("freeform-001");
  await waitFor(() => expect(hint()).not.toContain("Host für"));
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(async () => expect(await hostOf(backend, "freeform-001")).toBeNull());
});

const NESTABLE = new Map([
  ["freeform-001", { kind: "freeform", hostId: null }],
  ["generic-001", { kind: "genericObject", hostId: "wall-001" }],
] as const);

test("the Pet Palette and the context menu offer them for every selection with a Freiform or an Objekt", () => {
  const { walls } = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const at = (ids: string[]) => {
    const place = {
      hotspot: { kind: "body", entityId: ids[0] },
      slabs: [],
      openings: [],
      nestable: NESTABLE,
    } as const;
    const own = (offered: readonly OfferedEditAction[]) =>
      offered
        .filter(({ action }) => [TAKE, RELEASE].includes(action.name))
        .map(({ action, reason }) => [action.name, reason]);
    const selection = new Set(ids);
    const palette = own(petPaletteActions("body", selection, walls, undefined, place));
    expect(own(contextMenuActions(selection, walls, undefined, place))).toEqual(palette);
    return palette;
  };

  expect(at(["wall-001"])).toEqual([]);
  expect(at(["freeform-001"])).toEqual([
    [TAKE, null],
    [RELEASE, "Sitzt in keinem Bauteil."],
  ]);
  expect(at(["wall-001", "freeform-001", "generic-001"])).toEqual([
    [TAKE, null],
    [RELEASE, null],
  ]);
});
