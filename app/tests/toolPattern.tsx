/**
 * The checker of the Werkzeug-Muster (rule *Werkzeug-Muster* in `docs/plan.md`, #561): what a
 * tool that draws components lacks of the parts every one has. It knows no tool by name: it uses
 * the tool in the rendered app over the mock, draws a component with it, and reads its page.
 */

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";

import { App } from "../src/App";
import type { BackendClient, ComponentEntry, ErrorMessage, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import type { ActionIcon } from "../src/layout/contract";
import { viewportContent } from "../src/viewport";
import { EDIT_ACTIONS } from "../src/workspace/EditActions";
import {
  DEFAULT_TOOL,
  DRAWING_TOOLS,
  TOOLS,
  type DrawingTool,
  type ToolDescription,
} from "../src/workspace/ToolRegistry";
import { selectInPanel } from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, type ToolName } from "./shellButtons";

const FOLDER = "C:\\Projekte\\Musterhaus";
const PAGES = resolve(__dirname, "../../Documentation/zeichenwerkzeuge");

/** The sections every page of a tool has, each with content. */
export const PAGE_SECTIONS = ["KI", "Feldtabelle", "Flächennamen", "Voreinstellung"] as const;

/** The middle of the view: the middle of wall-001. */
const CENTRE: Metres = { x: 3, y: 0 };

/**
 * The clicks that draw a component with any tool, one after the other until there is one: at a
 * point of wall-001 (what stands at a point), beside it (what has two points, or sits in a wall
 * and asks for a side), and on around a triangle back to the first (what has an outline). After
 * each click Enter ends what goes on until it is ended (the Walking Line of a stair).
 */
const DRAWING_CLICKS: readonly Metres[] = [
  { x: 1.2, y: 0 },
  { x: 1.2, y: 0.9 },
  { x: 2.4, y: 0.9 },
  { x: 1.2, y: 0 },
];

/** Where the component so drawn may be hit: in the wall, between two points, in the triangle. */
const HITS: readonly Metres[] = [
  { x: 1.2, y: 0.05 },
  { x: 1.2, y: 0.6 },
  { x: 1.5, y: 0.7 },
];

/** What a rebuilt tool may lack outside its description; without them the real ones. */
export interface PatternSources {
  readonly backend?: BackendClient;
  /** The text of the page `name`, `null` without that page. */
  readonly page?: (name: string) => string | null;
}

/**
 * The mock with Musterhaus: wall-001 from (0, 0) to (6, 0), and a Storey above, for what leads to
 * another one.
 */
export function patternBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys.push({ id: "storey-001", name: "Obergeschoss", elevation: 3, height: 3 });
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 6, y: 0 } },
    ]),
    mockStoreyScene("storey-001"),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-29T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** The text of the page `name` of `Documentation/zeichenwerkzeuge/`, `null` without it. */
export function toolPage(name: string): string | null {
  const file = resolve(PAGES, name);
  return existsSync(file) ? readFileSync(file, "utf8") : null;
}

/**
 * What `tool` lacks of the Werkzeug-Muster, one message per part with the tool and the part, e.g.
 * „Werkzeug Fenster: Feld Methode fehlt“; empty if it has all. While it checks, `tool` stands in
 * the Tool Registry in the place of the one with its ID.
 */
export async function missingParts(
  tool: DrawingTool,
  { backend = patternBackend(), page = toolPage }: PatternSources = {},
): Promise<string[]> {
  const missing = [
    ...missingShortcut(tool),
    ...(await missingInApp(tool, backend)),
    ...missingInPage(tool.draws.page, page(tool.draws.page)),
  ];
  return missing.map((part) => `Werkzeug ${tool.action.label}: ${part}`);
}

function missingShortcut({ id, shortcut }: DrawingTool): string[] {
  if (shortcut === null) {
    return ["Kürzel fehlt"];
  }
  const others = [
    ...(TOOLS as readonly ToolDescription[])
      .filter((other) => other.id !== id)
      .map((other) => ({ name: other.action.label, shortcut: other.shortcut })),
    ...EDIT_ACTIONS,
  ];
  return others
    .filter((other) => other.shortcut === shortcut)
    .map(({ name }) => `Kürzel ${shortcut} hat schon ${name}`);
}

function missingInPage(name: string, text: string | null): string[] {
  if (text === null) {
    return [`Werkzeugseite ${name} fehlt`];
  }
  const sections = new Map(
    text
      .split(/^## /m)
      .slice(1)
      .map((section) => {
        const [heading, ...lines] = section.split(/\r?\n/);
        return [heading.trim(), lines.filter((line) => !/^(#|\s*$)/.test(line))];
      }),
  );
  return PAGE_SECTIONS.flatMap((heading) => {
    const lines = sections.get(heading);
    return lines === undefined
      ? [`Abschnitt ${heading} fehlt in ${name}`]
      : lines.length === 0
        ? [`Abschnitt ${heading} ist leer in ${name}`]
        : [];
  });
}

/** What `tool` lacks in the app over `client`: the parts only its instance has. */
async function missingInApp(tool: DrawingTool, client: BackendClient): Promise<string[]> {
  const missing: string[] = [];
  const { kind } = tool.draws;
  const label = tool.action.label as ToolName;
  const { backend, settled } = observed(client);
  // The shell refuses an action without a symbol: the other parts are checked with any one.
  const icon = tool.action.icon as ActionIcon | undefined;
  const restore = install({ ...tool, action: { ...tool.action, icon: icon ?? "select" } });
  try {
    render(<App backend={backend} />);
    fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
    const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
    const button = await findToolButton(label);
    if (icon === undefined || !button.querySelector("svg")?.hasChildNodes()) {
      missing.push("Symbol fehlt");
    }

    fireEvent.click(button);
    await settled();
    const infobox = within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
    const method = within(infobox).queryByRole("group", { name: "Methode" });
    if (method === null) {
      missing.push("Feld Methode fehlt");
    } else if (infobox.firstElementChild !== method) {
      missing.push("Feld Methode ist nicht das erste der Infobox");
    }
    const presets = await presetLabels(client, kind);
    const shown = [...infobox.querySelectorAll(".infobox-label")].map((field) => field.textContent);
    if (!shown.some((name) => name !== null && presets.has(name))) {
      missing.push("Felder der Voreinstellung in der Infobox fehlen");
    }
    if (!(await opensSettings("Werkzeug-Voreinstellungen", settled))) {
      missing.push("Voreinstellung fehlt");
    }

    const entityId = await draw(plan, client, kind, settled);
    fireEvent.click(await findToolButton(TOOLS[0].action.label));
    if (entityId === null) {
      return [...missing, `Bauteil der Art ${kind} lässt sich nicht zeichnen`];
    }
    // The list names a component by its name, else by its ID.
    const listed = dataOf(await client.componentList()).find(({ id }) => id === entityId);
    const listName = listed?.name ?? entityId;
    await selectInPanel(listName);
    await settled();
    if (!(await opensSettings("Einstellungen", settled))) {
      missing.push("Einstellungsdialog fehlt");
    }
    if (!(await opensPetPalette(plan, entityId, listName, kind, settled))) {
      missing.push(`Pet Palette mit Befehlen der Art ${kind} fehlt`);
    }
    return missing;
  } finally {
    cleanup();
    restore();
  }
}

/** Puts `tool` into the Tool Registry in the place of the one with its ID; gives the way back. */
function install(tool: DrawingTool): () => void {
  const undo = [TOOLS, DRAWING_TOOLS].map((list) => {
    const tools = list as unknown as ToolDescription[];
    const index = tools.findIndex(({ id }) => id === tool.id);
    if (index < 0 || tool.id === DEFAULT_TOOL) {
      throw new Error(`„${tool.id}“ is no drawing tool of the Tool Registry.`);
    }
    const before = tools[index];
    tools[index] = tool;
    return () => {
      tools[index] = before;
    };
  });
  return () => undo.forEach((step) => step());
}

/**
 * `client` with a count of its open answers, and `settled`, which waits until there is none and
 * the app has shown the last. So what is missing then stays missing, however busy the machine.
 */
function observed(client: BackendClient): {
  backend: BackendClient;
  settled: () => Promise<void>;
} {
  let open = 0;
  const backend = new Proxy(client, {
    get(target, name) {
      const member: unknown = Reflect.get(target, name, target);
      if (typeof member !== "function") {
        return member;
      }
      return (...args: unknown[]) => {
        const answer: unknown = member.apply(target, args);
        if (answer instanceof Promise) {
          open += 1;
          const closed = () => {
            open -= 1;
          };
          answer.then(closed, closed);
        }
        return answer;
      };
    },
  });
  const settled = async () => {
    // Several turns: an answer may lead to the next question only after a render.
    for (let quiet = 0; quiet < 5; ) {
      await act(() => new Promise<void>((done) => setTimeout(done)));
      quiet = open === 0 ? quiet + 1 : 0;
    }
  };
  return { backend, settled };
}

/** The labels of the parameters the presets of `kind` have. */
async function presetLabels(client: BackendClient, kind: string): Promise<ReadonlySet<string>> {
  const keys = new Set(dataOf(await client.toolPresets(kind)).map(({ key }) => key));
  return new Set(
    dataOf(await client.parameterList(kind))
      .filter(({ key }) => keys.has(key))
      .map(({ label }) => label),
  );
}

function dataOf<T>(result: Result<T[], ErrorMessage>): T[] {
  return result.status === "ok" ? result.data : [];
}

/** Whether Strg+T opens the dialog `name` with fields; closes it again. */
async function opensSettings(name: string, settled: () => Promise<void>): Promise<boolean> {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  await settled();
  const dialog = screen.queryByRole("dialog", { name });
  if (dialog === null) {
    return false;
  }
  const fields = dialog.querySelectorAll("input, select").length;
  fireEvent.click(within(dialog).getByRole("button", { name: /^(Abbrechen|Schließen)$/ }));
  await settled();
  return fields > 0;
}

function click(plan: HTMLElement, point: Metres): void {
  const at = clientPoint(plan, point, CENTRE);
  fireEvent.pointerMove(plan, { ...at, pointerId: 1 });
  fireEvent.click(plan, at);
}

/** Draws a component of `kind` with the tool on; gives its ID, `null` if none came of it. */
async function draw(
  plan: HTMLElement,
  client: BackendClient,
  kind: string,
  settled: () => Promise<void>,
): Promise<string | null> {
  const ofKind = async (): Promise<ComponentEntry[]> =>
    dataOf(await client.componentList()).filter(({ objectType }) => objectType === kind);
  const before = new Set((await ofKind()).map(({ id }) => id));
  for (const point of DRAWING_CLICKS) {
    for (const step of [
      () => click(plan, point),
      () => fireEvent.keyDown(document.body, { key: "Enter" }),
    ]) {
      step();
      await settled();
      const drawn = (await ofKind()).find(({ id }) => !before.has(id));
      if (drawn !== undefined) {
        return drawn.id;
      }
    }
  }
  return null;
}

/**
 * Whether a click on the selected component `entityId`, listed as `listName`, opens the Pet Palette
 * with an Edit Action that is for `kind` and possible there.
 */
async function opensPetPalette(
  plan: HTMLElement,
  entityId: string,
  listName: string,
  kind: string,
  settled: () => Promise<void>,
): Promise<boolean> {
  const names = new Set(
    EDIT_ACTIONS.filter(({ kinds }) => (kinds as readonly string[]).includes(kind)).map(
      ({ name }) => name,
    ),
  );
  for (const point of HITS) {
    click(plan, point);
    await settled();
    const palette = screen.queryByRole("toolbar", { name: "Pet Palette" });
    const selected = viewportContent(plan)?.highlightedIds ?? [];
    if (palette !== null && selected.length === 1 && selected[0] === entityId) {
      return within(palette)
        .queryAllByRole("button")
        .some(
          (entry) =>
            entry.getAttribute("aria-disabled") !== "true" &&
            names.has(entry.getAttribute("aria-label") ?? ""),
        );
    }
    // Beside it: the click may have selected another one.
    fireEvent.keyDown(document.body, { key: "Escape" });
    await selectInPanel(listName);
    await settled();
  }
  return false;
}
