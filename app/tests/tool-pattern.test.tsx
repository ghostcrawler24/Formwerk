import { afterEach, expect, test, vi } from "vitest";

import type { ActionIcon } from "../src/layout/contract";
import { EDIT_ACTIONS } from "../src/workspace/EditActions";
import { methodField } from "../src/workspace/ToolMethod";
import {
  DRAWING_TOOLS,
  type DrawingTool,
  type ToolInstance,
} from "../src/workspace/ToolRegistry";
import { missingParts, PAGE_SECTIONS, patternBackend, toolPage } from "./toolPattern";

// Das Werkzeug-Muster (#561, Regel *Werkzeug-Muster* in docs/plan.md): Jedes Werkzeug der Tool
// Registry, das Bauteile zeichnet, hat dieselben Teile. Ein neues Werkzeug prüft der erste Test
// ohne Änderung mit; die übrigen zeigen je Teil an einem nachgebauten Werkzeug, dem genau dieser
// fehlt, dass die Meldung Werkzeug und Teil nennt.

afterEach(() => {
  vi.restoreAllMocks();
});

test.each(DRAWING_TOOLS.map((tool) => [tool.action.label, tool] as const))(
  "the tool „%s“ has every part of the Werkzeug-Muster",
  async (_, tool) => {
    expect(await missingParts(tool)).toEqual([]);
  },
);

const WINDOW = DRAWING_TOOLS.find(({ id }) => id === "window")!;

/** „Fenster“ rebuilt: each of its instances is changed by `change`. */
function rebuilt(change: (instance: ToolInstance) => ToolInstance): DrawingTool {
  return { ...WINDOW, use: (context) => change(WINDOW.use(context)) };
}

test("a tool without a symbol is named with that part", async () => {
  const action = { ...WINDOW.action, icon: undefined as unknown as ActionIcon };
  expect(await missingParts({ ...WINDOW, action })).toEqual(["Werkzeug Fenster: Symbol fehlt"]);
});

test("a tool without a key, or with that of another tool or Edit Action, is named with that part", async () => {
  expect(await missingParts({ ...WINDOW, shortcut: null })).toEqual([
    "Werkzeug Fenster: Kürzel fehlt",
  ]);
  expect(await missingParts({ ...WINDOW, shortcut: "W" })).toEqual([
    "Werkzeug Fenster: Kürzel W hat schon Wand",
  ]);
  expect(await missingParts({ ...WINDOW, shortcut: "Ctrl+E" })).toEqual([
    "Werkzeug Fenster: Kürzel Ctrl+E hat schon Drehen",
  ]);
});

test("a tool without the field „Methode“, or with it after others, is named with that part", async () => {
  expect(await missingParts(rebuilt((instance) => ({ ...instance, method: undefined })))).toEqual([
    "Werkzeug Fenster: Feld Methode fehlt",
  ]);
  const last = rebuilt(({ method, ...instance }) => ({
    ...instance,
    infobox: [...instance.infobox, methodField(method!)],
  }));
  expect(await missingParts(last)).toEqual([
    "Werkzeug Fenster: Feld Methode ist nicht das erste der Infobox",
  ]);
});

test("a tool without the fields of its presets in the infobox is named with that part", async () => {
  expect(await missingParts(rebuilt((instance) => ({ ...instance, infobox: [] })))).toEqual([
    "Werkzeug Fenster: Felder der Voreinstellung in der Infobox fehlen",
  ]);
});

test("a tool without presets to open is named with that part", async () => {
  expect(await missingParts(rebuilt((instance) => ({ ...instance, presets: undefined })))).toEqual([
    "Werkzeug Fenster: Voreinstellung fehlt",
  ]);
});

test("a tool whose components have no settings is named with that part", async () => {
  const backend = patternBackend();
  vi.spyOn(backend, "objectParameters").mockResolvedValue({
    status: "error",
    error: { message: "Das Bauteil hat keine Einstellungen." },
  });
  expect(await missingParts(WINDOW, { backend })).toEqual([
    "Werkzeug Fenster: Einstellungsdialog fehlt",
  ]);
});

test("a tool whose kind no Edit Action is for is named with that part", async () => {
  const before = EDIT_ACTIONS.map(({ kinds }) => kinds);
  const setKinds = (index: number, kinds: (typeof before)[number]) =>
    Object.assign(EDIT_ACTIONS[index], { kinds });
  try {
    before.forEach((kinds, index) =>
      setKinds(
        index,
        kinds.filter((kind) => kind !== "window"),
      ),
    );
    expect(await missingParts(WINDOW)).toEqual([
      "Werkzeug Fenster: Pet Palette mit Befehlen der Art window fehlt",
    ]);
  } finally {
    before.forEach((kinds, index) => setKinds(index, kinds));
  }
});

test("a tool that draws nothing is named with its kind", async () => {
  const idle = rebuilt((instance) => ({ ...instance, onPointer: () => {} }));
  expect(await missingParts(idle)).toEqual([
    "Werkzeug Fenster: Bauteil der Art window lässt sich nicht zeichnen",
  ]);
});

/** The page of „Fenster“ with `replacement` in the place of its section `heading`. */
function pageWith(heading: string, replacement: string): string {
  const text = toolPage(WINDOW.draws.page)!;
  const section = new RegExp(`^## ${heading}\\r?\\n[^]*?(?=^## )`, "m");
  expect(text).toMatch(section);
  return text.replace(section, replacement);
}

test.each(PAGE_SECTIONS)(
  "a tool whose page lacks the section „%s“ is named with that part",
  async (heading) => {
    const page = pageWith(heading, "");
    expect(await missingParts(WINDOW, { page: () => page })).toEqual([
      `Werkzeug Fenster: Abschnitt ${heading} fehlt in fenster-tuer.md`,
    ]);
  },
);

test("a tool whose page has a section with headings only is named with that part", async () => {
  const page = pageWith("Feldtabelle", "## Feldtabelle\n\n### Feldtabelle Fenster\n\n");
  expect(await missingParts(WINDOW, { page: () => page })).toEqual([
    "Werkzeug Fenster: Abschnitt Feldtabelle ist leer in fenster-tuer.md",
  ]);
});

test("a tool whose page does not exist is named with the page", async () => {
  const draws = { ...WINDOW.draws, page: "gibt-es-nicht.md" };
  expect(await missingParts({ ...WINDOW, draws })).toEqual([
    "Werkzeug Fenster: Werkzeugseite gibt-es-nicht.md fehlt",
  ]);
});
