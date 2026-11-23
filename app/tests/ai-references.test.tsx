import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ComponentEntry, ProjectState } from "../src/backend/BackendClient";
import type { MockAiReply } from "../src/backend/MockAi";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { findToolButton, showAiTab, showOtherPanels } from "./shellButtons";

/*
 * Referenzen im KI-Chat (#228): `#storey-ground`, `#wall-001` und `#wall-001.height` im
 * Auftrag. `@` öffnet eine Auswahlliste über Storeys, Bauteile und Parameter und fügt die
 * Referenz ein; *Auswahl übernehmen* fügt die IDs der Auswahl der aktiven View ein. Die
 * Referenzen des Textes erscheinen als Chips, unbekannte rot; Referenzen in Nachrichten sind
 * anklickbar und wählen das Bauteil aus.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 to wall-003 in the Erdgeschoss and wall-004 in the Obergeschoss. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    ...project.storeys,
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
      { entityId: "wall-003", start: { x: 4, y: 0 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-004", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

const COMPONENTS: ComponentEntry[] = [
  { id: "wall-001", objectType: "wall", name: "Südwand", storeyId: "storey-ground" },
  { id: "window-001", objectType: "window", name: "Fenster Süd", hostId: "wall-001" },
  { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
  { id: "wall-003", objectType: "wall", name: "Ostwand", storeyId: "storey-ground" },
  { id: "wall-004", objectType: "wall", storeyId: "storey-upper" },
];

function musterhausBackend(replies: MockAiReply[] = []): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus(), components: COMPONENTS } },
    ai: { replies },
  });
}

/** Opens Musterhaus; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

function input(): HTMLTextAreaElement {
  return within(chat()).getByRole("textbox", {
    name: "Nachricht an die KI",
  }) as HTMLTextAreaElement;
}

/** Types `value` into the field of the chat. */
function type(value: string): void {
  fireEvent.change(input(), { target: { value } });
}

/** The suggestions the list after `@` offers, by their text. */
function suggestions(): string[] {
  return within(within(chat()).getByRole("listbox", { name: "Vorschläge für Referenzen" }))
    .getAllByRole("option")
    .map((option) => option.textContent ?? "");
}

/** The chips of the field: its references. */
function chips(): HTMLElement {
  return within(chat()).getByRole("list", { name: "Referenzen im Auftrag" });
}

test("@ searches Storeys, components and parameters and a pick puts #id or #id.parameter into the text", async () => {
  await openPlan(musterhausBackend());
  // The parameters of the walls come with the list of the components.
  await within(chat()).findByRole("button", { name: "Auswahl übernehmen" });

  type("Setze @obergesch");
  await waitFor(() => expect(suggestions()).toEqual([expect.stringContaining("#storey-upper")]));
  fireEvent.click(within(chat()).getByRole("option", { name: /#storey-upper/ }));
  expect(input()).toHaveValue("Setze #storey-upper ");
  expect(within(chat()).queryByRole("listbox")).toBeNull();

  type("Name @süd");
  await waitFor(() =>
    expect(suggestions()).toEqual([
      expect.stringContaining("#wall-001"),
      expect.stringContaining("#window-001"),
    ]),
  );
  fireEvent.click(within(chat()).getByRole("option", { name: /#wall-001/ }));
  expect(input()).toHaveValue("Name #wall-001 ");

  type("Mach @höhe");
  await waitFor(() =>
    expect(suggestions()).toEqual(
      [
        "wall-001.height",
        "window-001.height",
        // The computed frame size of the window (#333) is a parameter too.
        "window-001.frameHeight",
        // The rise of an arched window (#439): the list of the type, whatever its shape.
        "window-001.archRise",
        // The reference, the anchor and the head height of the window (#334) too.
        "window-001.heightReference",
        "window-001.heightAnchor",
        "window-001.sillHeight",
        "window-001.headHeight",
        "wall-002.height",
        "wall-003.height",
        "wall-004.height",
      ].map((reference) => expect.stringContaining(`#${reference}`)),
    ),
  );
  fireEvent.click(within(chat()).getByRole("option", { name: /#wall-003\.height/ }));
  expect(input()).toHaveValue("Mach #wall-003.height ");
});

test("the keys move through the suggestions, Enter and Tab pick one (Enter does not send), Escape closes the list", async () => {
  const backend = musterhausBackend();
  const send = vi.spyOn(backend, "sendAiOrder");
  await openPlan(backend);
  await within(chat()).findByRole("button", { name: "Auswahl übernehmen" });

  type("@wall");
  await waitFor(() => expect(suggestions().length).toBeGreaterThan(1));
  fireEvent.keyDown(input(), { key: "ArrowDown" });
  expect(fireEvent.keyDown(input(), { key: "Enter" })).toBe(false);

  expect(input()).toHaveValue("#wall-002 ");
  expect(send).not.toHaveBeenCalled();

  type("#wall-002 @wall-004");
  // The component first, then its parameters.
  await waitFor(() => expect(suggestions()[0]).toContain("#wall-004"));
  expect(fireEvent.keyDown(input(), { key: "Tab" })).toBe(false);
  expect(input()).toHaveValue("#wall-002 #wall-004 ");

  type("#wall-002 #wall-004 @wall");
  await waitFor(() => expect(suggestions().length).toBeGreaterThan(1));
  fireEvent.keyDown(input(), { key: "Escape" });
  expect(within(chat()).queryByRole("listbox")).toBeNull();
});

test("Auswahl übernehmen puts the IDs of the selection of the active view into the text", async () => {
  const plan = await openPlan(musterhausBackend());
  const button = await within(chat()).findByRole("button", { name: "Auswahl übernehmen" });
  // Nothing selected: nothing to take.
  expect(button).toBeDisabled();

  // The panel „Suchen & Auswählen“ (tab „Panels“) selects every wall of the floor plan.
  await showOtherPanels();
  fireEvent.click(
    within(screen.getByRole("region", { name: "Suchen & Auswählen" })).getByRole("button", {
      name: "Auswählen",
    }),
  );
  await showAiTab();
  await waitFor(() =>
    expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  await waitFor(() => expect(button).toBeEnabled());
  type("Mach diese höher:");

  fireEvent.click(button);

  expect(input()).toHaveValue("Mach diese höher: #wall-001 #wall-002 #wall-003 ");
  expect(within(chips()).getAllByRole("listitem").map((chip) => chip.textContent)).toEqual([
    "#wall-001",
    "#wall-002",
    "#wall-003",
  ]);
});

test("the references of the text are chips, an unknown one is red", async () => {
  await openPlan(musterhausBackend());
  await within(chat()).findByRole("button", { name: "Auswahl übernehmen" });

  type("Vergleiche #wall-001.height mit #wall-099 und #wall-001.gibtesnicht in #storey-upper.");

  await waitFor(() =>
    expect(within(chips()).getAllByRole("listitem").map((chip) => chip.textContent)).toEqual([
      "#wall-001.height",
      "#wall-099",
      "#wall-001.gibtesnicht",
      "#storey-upper",
    ]),
  );
  const unknown = within(chips())
    .getAllByRole("listitem")
    .filter((chip) => chip.classList.contains("ai-ref-unknown"))
    .map((chip) => chip.textContent);
  expect(unknown).toEqual(["#wall-099", "#wall-001.gibtesnicht"]);
  expect(within(chips()).getByText("#wall-099")).toHaveAttribute("title", "Unbekannte Referenz");

  // A sentence's full stop is no part of the reference.
  expect(within(chips()).getByText("#storey-upper")).not.toHaveClass("ai-ref-unknown");
});

test("a reference in a message of the AI selects the component in the view shown", async () => {
  const backend = musterhausBackend([
    { lines: [{ kind: "ai", text: "Die Wand #wall-003.thickness ist dick, #wall-099 gibt es nicht." }] },
  ]);
  const plan = await openPlan(backend);
  await within(chat()).findByRole("button", { name: "Auswahl übernehmen" });
  type("Wie dick ist die Ostwand?");
  fireEvent.keyDown(input(), { key: "Enter" });

  const history = await within(chat()).findByRole("list", { name: "Verlauf" });
  const reference = await within(history).findByRole("button", { name: "#wall-003.thickness" });
  fireEvent.click(reference);

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]));
  // An unknown reference is red and selects nothing.
  const unknown = within(history).getByText("#wall-099");
  expect(unknown).toHaveClass("ai-ref-unknown");
  fireEvent.click(unknown);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-003"]);
});
