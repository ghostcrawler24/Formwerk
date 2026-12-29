import { expect, test } from "vitest";

import { mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  EDIT_ACTIONS,
  MULTIPLY_ACTIONS,
  contextMenuActions,
  petPaletteActions,
  type EditActionDescription,
  type OfferedEditAction,
} from "../src/workspace/EditActions";

/*
 * Edit Actions (#250): die Liste der Edit Actions leitet für eine Auswahl ab, was die Pet
 * Palette an jeder Art von Hotspot anbietet (in der Reihenfolge der Liste, der erste ist der,
 * den ein Klick sofort startet) und welche Einträge das Kontextmenü zeigt, jeweils mit dem
 * Grund, aus dem eine Edit Action für die Auswahl nicht geht. Ohne `<App>`: reine Funktionen.
 */

/** Two walls meeting at a right angle: wall-001 along x, wall-002 along y, from (0, 0). */
const WALLS = mockStoreyScene("storey-ground", [
  { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  { entityId: "wall-002", start: { x: 0, y: 0 }, end: { x: 0, y: 3 } },
]).walls;

const ONE = new Set(["wall-001"]);
const BOTH = new Set(["wall-001", "wall-002"]);

/** What the Pet Palette or the context menu shows of each: name, key and why it is refused. */
function shown(offered: readonly OfferedEditAction[]): (string | null)[][] {
  return offered.map(({ action, reason }) => [action.name, action.shortcut, reason]);
}

test("the Pet Palette offers the Edit Actions of the list on each kind of hotspot, the direct one first", () => {
  expect(shown(petPaletteActions("endpoint", ONE, WALLS))).toEqual([
    ["Ecke verschieben", null, null],
    ["Verschieben", null, null],
    ["Anpassen", null, null],
    ["Schnittpunkt", null, "Schnittpunkt braucht genau zwei ausgewählte Wände."],
  ]);
  expect(shown(petPaletteActions("referenceLine", ONE, WALLS))).toEqual([
    ["Wand teilen", null, null],
    ["Verschieben", null, null],
    ["Teilen", null, null],
    ["Kante krümmen", null, null],
  ]);
  expect(shown(petPaletteActions("body", BOTH, WALLS))).toEqual([
    ["Verschieben", null, null],
    ["Drehen", "Ctrl+E", null],
    ["Spiegeln", "Ctrl+M", null],
    ["Erhöhen", null, null],
    ["Versetzen", null, "Nur eine Wand auf einmal lässt sich versetzen."],
    ["Multiplizieren", "Ctrl+U", null],
    // #310: refused beyond a slab only where the hotspot is known.
    ["Polygon addieren", null, "Nur an einer Decke."],
    ["Polygon abziehen", null, "Nur an einer Decke."],
    // #315 and #314: only at one slab.
    ["Teilungslinie", null, "Nur an einer Decke auf einmal lässt sich eine Teilungslinie setzen."],
    ["Gefälle", null, "Nur an einer Decke auf einmal lässt sich ein Gefälle setzen."],
  ]);
  expect(shown(petPaletteActions("body", ONE, WALLS)).at(-1)).toEqual([
    "Gefälle",
    null,
    "Nur an einer Decke lässt sich ein Gefälle setzen.",
  ]);
  // #315: at the line of a slope divider of a selected slab; „Drehen“ since US 50.
  expect(shown(petPaletteActions("slopeDivider", new Set(["slab-001"]), WALLS))).toEqual([
    ["Verschieben", null, null],
    ["Drehen", null, null],
    ["Löschen", null, null],
  ]);
  // #314: at the shaft of a slope arrow of a selected slab.
  expect(shown(petPaletteActions("slopeArrow", new Set(["slab-001"]), WALLS))).toEqual([
    ["Verschieben", null, null],
    ["Drehen", null, null],
    ["Löschen", null, null],
  ]);
  expect(shown(petPaletteActions("endpoint", BOTH, WALLS)).at(-1)).toEqual([
    "Schnittpunkt",
    null,
    null,
  ]);
});

test("the context menu shows the Edit Actions of the list for the selection, refused ones with their reason", () => {
  expect(shown(contextMenuActions(BOTH, WALLS))).toEqual([
    ["Löschen", null, null],
    ["Bezugsseite", null, null],
    ["Schnittpunkt", null, null],
  ]);
  expect(shown(contextMenuActions(ONE, WALLS))).toEqual([
    ["Löschen", null, null],
    ["Bezugsseite", null, null],
    ["Schnittpunkt", null, "Schnittpunkt braucht genau zwei ausgewählte Wände."],
  ]);
});

test("the actions of „Multiplizieren“ are the Edit Actions of the list that can multiply", () => {
  expect(MULTIPLY_ACTIONS).toEqual([
    { value: "move", label: "Verschieben" },
    { value: "rotate", label: "Drehen" },
    { value: "mirror", label: "Spiegeln" },
    { value: "raise", label: "Erhöhen" },
  ]);
});

test("a new Edit Action is one entry of the list: the Pet Palette and the context menu take it", () => {
  const probe: EditActionDescription = {
    id: "probe",
    name: "Probe",
    icon: "move",
    shortcut: null,
    kinds: ["wall"],
    hotspots: ["body"],
    contextMenu: true,
    refusal: (selection) => (selection.size === 1 ? null : "Nur eine Wand."),
    use: () => {
      throw new Error("not used here");
    },
  };
  const actions = [...EDIT_ACTIONS, probe];

  expect(shown(petPaletteActions("body", ONE, WALLS, actions)).at(-1)).toEqual([
    "Probe",
    null,
    null,
  ]);
  expect(shown(petPaletteActions("endpoint", ONE, WALLS, actions)).map(([name]) => name)).not.toContain(
    "Probe",
  );
  expect(shown(contextMenuActions(BOTH, WALLS, actions)).at(-1)).toEqual([
    "Probe",
    null,
    "Nur eine Wand.",
  ]);
});
