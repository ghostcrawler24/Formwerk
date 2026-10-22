import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { useShortcuts } from "../src/shortcuts/useShortcuts";
import { PetPalette, type PetPaletteEntry } from "../src/workspace/PetPalette";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0), 0.24 m thick. When the plan opens, it shows them in
 * its middle at 160 px per metre (80 % of 800 px for 4 m): the point (x, y) lies at
 * (400 + 160·(x − 2), 300 − 160·y) px, so one pixel is 6.25 mm.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** On the body of wall-002, far from its ends and 5 px beside its reference line. */
const ON_WALL_002 = { clientX: 560, clientY: 305 };
/** (3.99375, 0), 1 px from the end (4, 0) of wall-002 and on its body. */
const AT_END_OF_WALL_002 = { clientX: 719, clientY: 300 };
/** (3, 0), on the reference line of wall-002. */
const ON_LINE_OF_WALL_002 = { clientX: 560, clientY: 300 };
/** (3.03125, −0.51875), to the millimetre (3.031, −0.519), away from every wall. */
const TARGET = { clientX: 565, clientY: 383 };

/** Opens Musterhaus from the start screen; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/** The Pet Palette, if open. */
function palette(): HTMLElement | null {
  return screen.queryByRole("toolbar", { name: "Pet Palette" });
}

/** The entries of the open Pet Palette: name, and whether it is the action on. */
function entries(): { name: string; active: boolean }[] {
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  return within(open)
    .getAllByRole("button")
    .map((entry) => ({
      name: entry.getAttribute("aria-label") ?? "",
      active: entry.getAttribute("aria-pressed") === "true",
    }));
}

test("a click on the body of a selected wall starts the move at once and opens the Pet Palette beside the pointer with the move on; the target click closes it", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, ON_WALL_002);
  expect(palette()).toBeNull();

  fireEvent.click(plan, ON_WALL_002);

  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(entries()).toEqual([
    { name: "Verschieben", active: true },
    // #144
    { name: "Drehen", active: false },
    // #145
    { name: "Spiegeln", active: false },
    // #146
    { name: "Erhöhen", active: false },
    // „Versetzen“ (#149).
    { name: "Versetzen", active: false },
    // #148
    { name: "Multiplizieren", active: false },
  ]);
  // Beside the click, in px from the top left corner of the plan.
  expect(palette()).toHaveStyle({ left: "560px", top: "305px" });
  fireEvent.click(plan, TARGET);
  expect(moveObjects).toHaveBeenCalledOnce();
  expect(palette()).toBeNull();
});

/** The entry `name` of the open Pet Palette. */
function entry(name: string): HTMLElement {
  const open = palette();
  if (open === null) {
    throw new Error("no Pet Palette is open");
  }
  return within(open).getByRole("button", { name });
}

test("at an end the palette offers „Ecke verschieben“, on, „Verschieben“, „Anpassen“ and „Schnittpunkt“; choosing „Verschieben“ moves the wall from the end clicked as its reference point, and the palette shows it on", async () => {
  const backend = musterhausBackend();
  const moveObjects = vi.spyOn(backend, "moveObjects");
  const moveCorner = vi.spyOn(backend, "moveCorner");
  const plan = await openPlan(backend);
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, ON_WALL_002);

  fireEvent.click(plan, AT_END_OF_WALL_002);
  expect(statusbar).toHaveTextContent("Neues Ende klicken, Escape bricht ab.");
  expect(entries()).toEqual([
    { name: "Ecke verschieben", active: true },
    { name: "Verschieben", active: false },
    // #152
    { name: "Anpassen", active: false },
    { name: "Schnittpunkt", active: false },
  ]);

  fireEvent.click(entry("Verschieben"));
  expect(statusbar).toHaveTextContent("Zielpunkt klicken, Escape bricht ab.");
  expect(entries()).toEqual([
    { name: "Ecke verschieben", active: false },
    { name: "Verschieben", active: true },
    { name: "Anpassen", active: false },
    { name: "Schnittpunkt", active: false },
  ]);
  fireEvent.click(plan, TARGET);

  // From the end (4, 0), where the click 1 px beside it snapped, to (3.031, −0.519).
  expect(moveObjects).toHaveBeenCalledExactlyOnceWith(["wall-002"], [-0.969, -0.519]);
  expect(moveCorner).not.toHaveBeenCalled();
  expect(palette()).toBeNull();
});

test("on the reference line the palette offers „Wand teilen“, on, „Verschieben“, „Teilen“ and „Kante krümmen“; Escape closes it with the action", async () => {
  const plan = await openPlan(musterhausBackend());
  const statusbar = screen.getByRole("contentinfo");
  fireEvent.click(plan, ON_WALL_002);

  fireEvent.click(plan, ON_LINE_OF_WALL_002);
  expect(entries()).toEqual([
    { name: "Wand teilen", active: true },
    { name: "Verschieben", active: false },
    { name: "Teilen", active: false },
    { name: "Kante krümmen", active: false },
  ]);

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(palette()).toBeNull();
  expect(statusbar).not.toHaveTextContent("Escape bricht ab.");
});

/** An entry of a Pet Palette rendered alone, possible and not on unless `entry` says so. */
function paletteEntry(entry: Partial<PetPaletteEntry> & { name: string }): PetPaletteEntry {
  return {
    shortcut: null,
    possible: true,
    reason: null,
    active: false,
    choose: () => {},
    ...entry,
  };
}

test("an entry shows its shortcut and its shortcut chooses it, before every other use of the key; one not possible is greyed out with the reason in its title and chooses nothing", () => {
  const rotate = vi.fn();
  const curve = vi.fn();
  const elsewhere = vi.fn();
  function WithOtherShortcut() {
    useShortcuts({ "Ctrl+E": elsewhere });
    return null;
  }
  render(
    <>
      <WithOtherShortcut />
      <PetPalette
        at={{ left: 100, top: 80 }}
        entries={[
          paletteEntry({ name: "Verschieben", active: true }),
          paletteEntry({ name: "Drehen", shortcut: "Ctrl+E", choose: rotate }),
          paletteEntry({
            name: "Kante krümmen",
            possible: false,
            reason: "Nur gerade Wände lassen sich krümmen.",
            choose: curve,
          }),
        ]}
      />
    </>,
  );

  expect(entry("Verschieben")).toHaveAttribute("aria-pressed", "true");
  expect(entry("Drehen")).toHaveTextContent("Strg+E");
  expect(entry("Drehen")).toHaveAttribute("title", "Drehen (Strg+E)");
  fireEvent.keyDown(document.body, { key: "e", ctrlKey: true });
  expect(rotate).toHaveBeenCalledOnce();
  expect(elsewhere).not.toHaveBeenCalled();

  expect(entry("Kante krümmen")).toHaveAttribute("aria-disabled", "true");
  expect(entry("Kante krümmen")).toHaveAttribute(
    "title",
    "Kante krümmen: Nur gerade Wände lassen sich krümmen.",
  );
  fireEvent.click(entry("Kante krümmen"));
  expect(curve).not.toHaveBeenCalled();
});
