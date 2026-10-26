import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";
import { clientPoint } from "./planSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };
/** On the body of wall-002, 5 px beside its reference line. */
const ON_BODY = { x: 3, y: -0.03125 };
/** On the reference line of wall-002. */
const ON_LINE = { x: 3, y: 0 };
/** 1 px from the end (4, 0) of wall-002. */
const AT_END = { x: 3.99375, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 and wall-002 on the Erdgeschoss (see `pet-palette.test.tsx`). */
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

/** Opens the Pet Palette of wall-002 with a second click at `hotspot`. */
async function openPaletteAt(hotspot: { x: number; y: number }): Promise<HTMLElement> {
  render(<App backend={musterhausBackend()} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  fireEvent.click(plan, clientPoint(plan, ON_BODY, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, hotspot, PLAN_CENTRE));
  return screen.getByRole("toolbar", { name: "Pet Palette" });
}

test.each([
  ["the end of a wall", AT_END],
  ["its reference line", ON_LINE],
  ["its body", ON_BODY],
])(
  "every entry of the Pet Palette at %s is a symbol without text, named and explained by its title",
  async (_kind, hotspot) => {
    const palette = await openPaletteAt(hotspot);

    const entries = within(palette).getAllByRole("button");
    expect(entries.length).toBeGreaterThan(2);
    const symbols = new Set<string>();
    for (const entry of entries) {
      const name = entry.getAttribute("aria-label") ?? "";
      expect(name).not.toBe("");
      expect(entry.textContent).toBe("");
      expect(entry.querySelector("svg")).not.toBeNull();
      expect(entry.getAttribute("title") ?? "").toContain(name);
      symbols.add(entry.querySelector("svg")?.innerHTML ?? "");
    }
    // Each action has a drawing of its own.
    expect(symbols.size).toBe(entries.length);
  },
);

test("the shortcut stands in the title and aria-keyshortcuts, not on the entry", async () => {
  const palette = await openPaletteAt(ON_BODY);

  const rotate = within(palette).getByRole("button", { name: "Drehen" });
  expect(rotate).toHaveAttribute("title", "Drehen (Strg+E)");
  expect(rotate).toHaveAttribute("aria-keyshortcuts", "Control+E");
  expect(rotate.textContent).toBe("");
});
