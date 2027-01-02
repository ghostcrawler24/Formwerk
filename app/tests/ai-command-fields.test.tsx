import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { AiChatLine, AiEntryChange, AiOpenSet } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Befehle in den Vorschlägen der KI (#612): unter jedem geänderten Bauteil stehen die
 * geänderten Felder mit Name, altem und neuem Wert, wie die Felder eines AI Patch, in den
 * offenen Vorschlägen und in der Zusammenfassung des Chats.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

type Field = NonNullable<AiEntryChange["parameters"]>[number];

function field(path: string, label: string, kind: Field["kind"], before: unknown, after: unknown) {
  const state = (value: unknown) =>
    value === undefined ? { state: "missing" } : { state: "set", value };
  return {
    path,
    label,
    kind,
    before: state(before),
    after: state(after),
  } as Field;
}

const WIDTH = field("parameters.width", "Laufbreite", "length", 1, 1.2);

function stair(parameters: Field[], entityId = "stair-001"): AiEntryChange {
  return {
    entityId,
    label: `Treppe ${entityId}`,
    operation: "updated",
    parameters,
  };
}

/** Opens Musterhaus and sends „Breiter“, answered with `reply`. */
async function order(reply: { openSet?: AiOpenSet; lines?: AiChatLine[] }) {
  const backend = new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-12-29T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
    ai: {
      replies: [
        {
          ...reply,
          lines: [{ kind: "ai", text: "Fertig." }, ...(reply.lines ?? [])],
        },
      ],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  const input = within(chat()).getByRole("textbox", {
    name: "Nachricht an die KI",
  });
  fireEvent.change(input, { target: { value: "Breiter" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Fertig.");
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

async function openEntry(changes: AiEntryChange[]): Promise<HTMLElement> {
  await order({
    openSet: {
      order: "Breiter",
      entries: [
        {
          number: 1,
          title: "Einstellungen ändern",
          status: "open",
          acceptable: true,
          dependsOn: [],
          changes,
          warnings: [],
        },
      ],
      preview: { scenes: [], allStoreysScene: { parts: [], meshes: [], surfaces: [] } },
    },
  });
  const show = await within(chat()).findByRole("button", {
    name: /^Eintrag 1:/,
  });
  return show.closest("li") as HTMLElement;
}

test("a proposed command shows each changed field with its old and new value", async () => {
  const item = await openEntry([
    stair([
      WIDTH,
      field("parameters.riserCountOverride", "Steigungen überschreiben", "integer", undefined, 17),
      field("parameters.construction", "Konstruktionsart", "choice", "solid", "stringer"),
    ]),
  ]);

  expect(item).toHaveTextContent("Treppe stair-001 geändert");
  expect(item).toHaveTextContent("Laufbreite: 1.00 m → 1.20 m");
  expect(item).toHaveTextContent("Steigungen überschreiben: (leer) → 17");
  expect(item).toHaveTextContent("Konstruktionsart: solid → stringer");
});

test("a changed Walking Line is written as its points", async () => {
  const item = await openEntry([
    stair([
      field(
        "placement.walkingLine",
        "Lauflinie",
        "axis",
        [
          [1, 2],
          [5.2, 2],
        ],
        [
          [1, 2],
          [3.5, 2],
          [3.5, 5],
        ],
      ),
    ]),
  ]);

  expect(item).toHaveTextContent(
    "Lauflinie: (1.00, 2.00) – (5.20, 2.00) → (1.00, 2.00) – (3.50, 2.00) – (3.50, 5.00)",
  );
});

test("beyond five fields of an entry the others are counted, as with a patch", async () => {
  const two = [
    field("parameters.a", "Feld A", "integer", 1, 2),
    field("parameters.b", "Feld B", "integer", 1, 2),
    field("parameters.c", "Feld C", "integer", 1, 2),
    field("parameters.d", "Feld D", "integer", 1, 2),
  ];
  const item = await openEntry([stair(two), stair(two, "stair-002")]);

  expect(item).toHaveTextContent("Treppe stair-002 geändert");
  expect(item.querySelectorAll(".ai-patch-field")).toHaveLength(5);
  expect(item).toHaveTextContent("und 3 weitere Felder");
});

test("the summary of the chat shows the fields too", async () => {
  await order({
    lines: [
      {
        kind: "changeSet",
        entries: [
          {
            title: "Einstellungen ändern",
            status: "accepted",
            changes: [stair([WIDTH])],
            warnings: [],
          },
        ],
      },
    ],
  });

  expect(chat()).toHaveTextContent("Laufbreite: 1.00 m → 1.20 m");
});
