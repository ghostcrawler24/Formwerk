import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type {
  AiChatLine,
  AiOpenEntry,
  AiOpenSet,
  AiPatch,
  AiPatchedField,
  ProjectState,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton } from "./shellButtons";

/*
 * AI Patch in den offenen Vorschlägen (#514): der Eintrag sagt in den Worten der Oberfläche,
 * was sich ändert (Feld, alter und neuer Wert), und nennt die Datei; „Details“ zeigt jedes Feld
 * mit seinem JSON Pointer und den ungekürzten Werten. Annehmen und Ablehnen rufen das Backend
 * wie bei einem Befehl.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 and wall-002 in the Erdgeschoss. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  return project;
}

/** A field with `value`s before and after; `undefined` for a field that is not there. */
function field(
  pointer: string,
  before: unknown,
  after: unknown,
  named: Partial<AiPatchedField> = {},
): AiPatchedField {
  const state = (value: unknown) =>
    value === undefined
      ? { state: "missing" as const }
      : ({ state: "set", value } as AiPatchedField["before"]);
  return { pointer, before: state(before), after: state(after), ...named };
}

/** The patch that renames the Layer „Wand“, which both walls use. */
const RENAMED_LAYER: AiPatch = {
  file: "cad/layers.json",
  entries: [
    {
      name: "Layer „Wand“",
      fields: [field("/entries/0/name", "Wand", "Mauer", { label: "Name", kind: "text" })],
    },
  ],
  components: ["wall-001", "wall-002"],
};

function patchEntry(patch: AiPatch, more: Partial<AiOpenEntry> = {}): AiOpenEntry {
  return {
    number: 1,
    title: `${patch.entries[0].name} ändern`,
    status: "open",
    acceptable: true,
    dependsOn: [],
    changes: [{ entityId: "layer-001", label: "layer-001", operation: "updated" }],
    warnings: [],
    patch,
    ...more,
  };
}

/** An open set with one entry that changes `fields` of the Surface „Putz“. */
function surfaceSet(fields: AiPatchedField[]): AiOpenSet {
  return openSet([
    patchEntry({
      file: "cad/surfaces.json",
      entries: [{ name: "Oberfläche „Putz“", fields }],
      components: [],
    }),
  ]);
}

function openSet(entries: AiOpenEntry[]): AiOpenSet {
  return {
    order: "Räum auf",
    entries,
    preview: { scenes: [], allStoreysScene: { parts: [], meshes: [], surfaces: [] } },
  };
}

/** Opens Musterhaus and sends „Räum auf“, answered with `reply`. */
async function order(reply: { openSet?: AiOpenSet; lines?: AiChatLine[] }) {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-29T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
    ai: {
      replies: [{ ...reply, lines: [{ kind: "ai", text: "Fertig." }, ...(reply.lines ?? [])] }],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Räum auf" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Fertig.");
  return { backend, plan };
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

/** The item of the entry `number` of the open set. */
async function entry(number: number): Promise<HTMLElement> {
  const show = await within(chat()).findByRole("button", {
    name: new RegExp(`^Eintrag ${number}:`),
  });
  return show.closest("li") as HTMLElement;
}

test("a patch says in words what changes, with its file, and not with its JSON Pointer", async () => {
  await order({ openSet: openSet([patchEntry(RENAMED_LAYER)]) });

  const item = await entry(1);
  expect(item).toHaveTextContent("Layer „Wand“ ändern");
  expect(item).toHaveTextContent("Name: „Wand“ → „Mauer“");
  expect(item).toHaveTextContent("Datei cad/layers.json");
  expect(item).toHaveTextContent("Verwendet von 2 Bauteilen");
  // Neither the pointer nor the bare ID of the Layer says anything to an architect.
  expect(item).not.toHaveTextContent("/entries/0/name");
  expect(item).not.toHaveTextContent("layer-001");
});

test("„Details“ shows every field with its JSON Pointer and its whole values", async () => {
  const long = "Kalkputz ".repeat(30).trim();
  await order({
    openSet: surfaceSet([
      field("/entries/0/note", long, { text: long, tags: ["a"] }),
      field("/entries/0/name", "Putz", undefined, { label: "Name", kind: "text" }),
    ]),
  });

  const item = await entry(1);
  expect(item).not.toHaveTextContent(long);
  const details = within(item).getByRole("button", { name: "Details" });
  expect(details).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(details);

  expect(details).toHaveAttribute("aria-expanded", "true");
  const list = within(item).getByRole("list", { name: "Felder von Eintrag 1" });
  const [note, name] = within(list).getAllByRole("listitem");
  expect(note).toHaveTextContent("/entries/0/note");
  expect(note).toHaveTextContent(`Vorher"${long}"`);
  expect(note).toHaveTextContent(`"text": "${long}"`);
  expect(name).toHaveTextContent("Oberfläche „Putz“: Name");
  expect(name).toHaveTextContent("Nachher(nicht vorhanden)");
  fireEvent.click(details);
  expect(within(item).queryByRole("list")).toBeNull();
});

test.each<[string, AiPatchedField, string]>([
  [
    "a field without a known name by its JSON Pointer",
    field("/entries/0/note", "a", "b"),
    "/entries/0/note: „a“ → „b“",
  ],
  [
    "a new field",
    field("/entries/0/folder", undefined, "Bestand", { label: "Ordner", kind: "text" }),
    "Ordner: (leer) → „Bestand“",
  ],
  [
    "a field emptied",
    field("/entries/0/texture", "builtin:brick", null, {
      label: "Textur",
      kind: "choice",
      beforeName: "Ziegel",
    }),
    "Textur: Ziegel → (leer)",
  ],
  [
    "a field removed",
    field("/entries/0/folder", "Bestand", undefined, { label: "Ordner", kind: "text" }),
    "Ordner: „Bestand“ → entfernt",
  ],
  [
    "a reference by the names of its entries",
    field("/entries/0/surfaceRef", "surface-a", "surface-b", {
      label: "Oberfläche",
      kind: "cadAttribute",
      beforeName: "Putz",
      afterName: "Holz",
    }),
    "Oberfläche: Putz → Holz",
  ],
  [
    "a switch",
    field("/entries/0/visible", true, false, { label: "Sichtbar", kind: "switch" }),
    "Sichtbar: an → aus",
  ],
  [
    "a length with its unit",
    field("/entries/0/layers/0/thickness", 0.2, 0.25, { label: "Schicht 1: Dicke", kind: "length" }),
    "Schicht 1: Dicke: 0.20 m → 0.25 m",
  ],
  [
    "a list by its number of entries",
    field("/entries/0/layers", [{}, {}], [{}], { label: "Schichten", kind: "table" }),
    "Schichten: 2 Einträge → 1 Eintrag",
  ],
  [
    "values that look the same once shortened",
    field("/entries/0/note", `${"a".repeat(200)}b`, `${"a".repeat(200)}c`),
    "(Unterschied in den Details)",
  ],
])("a patch shows %s", async (_, changed, text) => {
  await order({ openSet: surfaceSet([changed]) });

  expect(await entry(1)).toHaveTextContent(text);
});

test("a colour shows as a swatch beside its value", async () => {
  await order({
    openSet: surfaceSet([
      field("/entries/0/color", "#f5f5f0", "#aa3322", { label: "Farbe", kind: "color" }),
    ]),
  });

  const item = await entry(1);
  expect(item).toHaveTextContent("Farbe: #f5f5f0 → #aa3322");
  const swatches = [...item.querySelectorAll<HTMLElement>(".ai-patch-swatch")];
  expect(swatches.map((swatch) => swatch.style.backgroundColor)).toEqual([
    "rgb(245, 245, 240)",
    "rgb(170, 51, 34)",
  ]);
});

test("many fields are cut to five, grouped by their entry, and all stand in the details", async () => {
  const names = (count: number, from: number) =>
    Array.from({ length: count }, (_, index) =>
      field(`/entries/${from}/f${index}`, index, index + 1, { label: `Feld ${from}.${index}` }),
    );
  await order({
    openSet: openSet([
      patchEntry({
        file: "cad/surfaces.json",
        entries: [
          { name: "Oberfläche „Putz“", fields: names(4, 0) },
          { name: "Oberfläche „Holz“", fields: names(4, 1) },
        ],
        components: [],
      }),
    ]),
  });

  const item = await entry(1);
  expect(item).toHaveTextContent("Oberfläche „Holz“Feld 1.0: 0 → 1");
  expect(item).not.toHaveTextContent("Feld 1.1");
  expect(item).toHaveTextContent("und 3 weitere Felder");
  fireEvent.click(within(item).getByRole("button", { name: "Details" }));
  expect(within(item).getAllByRole("listitem")).toHaveLength(8);
});

test("a click on a patch of a CAD Attribute selects the components that use it", async () => {
  const { plan } = await order({ openSet: openSet([patchEntry(RENAMED_LAYER)]) });

  fireEvent.click(await within(chat()).findByRole("button", { name: /^Eintrag 1:/ }));

  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002"]),
  );
});

test("Annehmen and Ablehnen of a patch call the backend, one by one and together", async () => {
  const entries = [1, 2, 3, 4].map((number) => patchEntry(RENAMED_LAYER, { number }));
  const { backend } = await order({ openSet: openSet(entries) });
  const decide = vi.spyOn(backend, "decideAiEntries");

  fireEvent.click(within(await entry(1)).getByRole("button", { name: "Annehmen" }));
  await waitFor(() => expect(decide).toHaveBeenLastCalledWith([1], "accept"));
  await waitFor(() =>
    expect(within(chat()).queryByRole("button", { name: /^Eintrag 1:/ })).toBeNull(),
  );
  fireEvent.click(within(await entry(2)).getByRole("button", { name: "Ablehnen" }));
  await waitFor(() => expect(decide).toHaveBeenLastCalledWith([2], "reject"));
  await waitFor(() =>
    expect(within(chat()).queryByRole("button", { name: /^Eintrag 2:/ })).toBeNull(),
  );
  fireEvent.click(within(chat()).getByRole("button", { name: "Alle annehmen" }));
  await waitFor(() => expect(decide).toHaveBeenLastCalledWith([3, 4], "accept"));
  await waitFor(() =>
    expect(within(chat()).queryByRole("list", { name: "Vorschläge der KI" })).toBeNull(),
  );
});

test("a patch blocked by a locked Layer still says what it would change, and asks", async () => {
  const locked = patchEntry(RENAMED_LAYER, {
    status: "blocked",
    acceptable: false,
    changes: [],
    message: "Der Layer „Wand“ (layer-001) ist gesperrt",
    question: { entityIds: ["layer-001"], unlockable: false },
  });
  const { backend } = await order({ openSet: openSet([locked]) });
  const answer = vi.spyOn(backend, "answerAiLock");

  const item = await entry(1);
  expect(item).toHaveTextContent("✗ Layer „Wand“ ändern: blockiert");
  expect(item).toHaveTextContent("Name: „Wand“ → „Mauer“");
  expect(within(item).queryByRole("button", { name: "Sperre aufheben" })).toBeNull();
  fireEvent.click(within(item).getByRole("button", { name: "Einmalig erlauben" }));

  await waitFor(() => expect(answer).toHaveBeenCalledWith(1, "allowOnce"));
});

test("the summary of Full Access shows a patch like the proposals do", async () => {
  await order({
    lines: [
      {
        kind: "changeSet",
        entries: [
          {
            title: "Layer „Wand“ ändern",
            status: "accepted",
            changes: [{ entityId: "layer-001", label: "layer-001", operation: "updated" }],
            warnings: [],
            patch: RENAMED_LAYER,
          },
        ],
      },
    ],
  });

  const summary = await within(chat()).findByRole("list", { name: "Änderungen der KI" });
  expect(summary).toHaveTextContent("✓ Layer „Wand“ ändern");
  expect(summary).toHaveTextContent("Name: „Wand“ → „Mauer“");
  expect(summary).not.toHaveTextContent("layer-001");
  fireEvent.click(within(summary).getByRole("button", { name: "Details" }));
  expect(summary).toHaveTextContent("/entries/0/name");
});
