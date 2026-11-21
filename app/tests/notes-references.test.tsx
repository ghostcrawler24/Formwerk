import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { tabOf } from "./compareSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Notizblock: Verweise, @ und Compare-Knopf (#396, Seam C): `#wall-001` im Text einer Notiz ist
 * ein Knopf, der das Bauteil auswählt (wie bei Kommentaren und im KI-Chat), auf seinem Geschoss
 * (Story 42), `@` im Textfeld öffnet die Auswahlliste der Bauteile und fügt die ID ein, und im
 * Compare Mode blendet ein Knopf *Notizblock* im Kopf der View das Panel ein und aus.
 */

const FOLDER = "C:\Projekte\Musterhaus";

/** Musterhaus with wall-001 and wall-002 on the Erdgeschoss and wall-010 on the Obergeschoss. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
  ];
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
    mockStoreyScene("storey-upper", [
      { entityId: "wall-010", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** Opens Musterhaus; returns the plan and the panel „Notizblock“ with a new note chosen. */
async function openNote(): Promise<{ plan: HTMLElement; panel: HTMLElement }> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await showOtherPanels();
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  const panel = within(right).getByRole("region", { name: "Notizblock" });
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  await within(panel).findByRole("textbox", { name: "Text" });
  return { plan, panel };
}

function textField(panel: HTMLElement): HTMLTextAreaElement {
  return within(panel).getByRole("textbox", { name: "Text" }) as HTMLTextAreaElement;
}

test("a # reference in the text of a note is a button that selects its component", async () => {
  const { plan, panel } = await openNote();
  fireEvent.change(textField(panel), {
    target: { value: "Gleiche Höhe wie #wall-002, nicht wie #wall-077" },
  });
  fireEvent.blur(textField(panel));

  fireEvent.click(await within(panel).findByRole("button", { name: "#wall-002" }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]));
  expect(within(panel).getByText("#wall-077")).toHaveClass("ai-ref-unknown");
});

test("a # reference to a component of another Storey shows its floor plan with the component selected", async () => {
  const { panel } = await openNote();
  fireEvent.change(textField(panel), { target: { value: "Treppe an #wall-010" } });
  fireEvent.blur(textField(panel));

  fireEvent.click(await within(panel).findByRole("button", { name: "#wall-010" }));

  const upper = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  await waitFor(() => expect(viewportContent(upper)?.highlightedIds).toEqual(["wall-010"]));
});

test("@ in the text of a note opens the list of the components and a pick puts its ID in", async () => {
  const { panel } = await openNote();
  const field = textField(panel);
  fireEvent.change(field, { target: { value: "Prüfen: @wall-00", selectionStart: 16 } });

  const list = within(panel).getByRole("listbox", { name: "Vorschläge für Referenzen" });
  const options = within(list).getAllByRole("option");
  // Only the components (Story 55): no parameters, unlike the chat with the AI.
  expect(options.map((option) => option.textContent)).toEqual([
    expect.stringContaining("#wall-001"),
    expect.stringContaining("#wall-002"),
  ]);
  fireEvent.click(options[1]);

  expect(field.value).toBe("Prüfen: #wall-002 ");
  expect(within(panel).queryByRole("listbox")).toBeNull();
});

test("@ in the text of a note offers no Storey and no parameter", async () => {
  const { panel } = await openNote();
  const field = textField(panel);

  fireEvent.change(field, { target: { value: "@storey", selectionStart: 7 } });
  expect(within(panel).queryByRole("listbox")).toBeNull();

  fireEvent.change(field, { target: { value: "@height", selectionStart: 7 } });
  expect(within(panel).queryByRole("listbox")).toBeNull();
});

test("in the Compare Mode the head of the view has a button „Notizblock“ that shows and hides the panel", async () => {
  const { plan, panel } = await openNote();
  const head = tabOf(plan);
  expect(within(head).queryByRole("button", { name: "Notizblock" })).toBeNull();

  fireEvent.click(within(head).getByRole("button", { name: "Vergleich" }));
  const button = await within(head).findByRole("button", { name: "Notizblock" });
  expect(button).toHaveAttribute("aria-pressed", "true");
  expect(panel).toBeVisible();

  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-pressed", "false");
  expect(panel).not.toBeVisible();

  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-pressed", "true");
  expect(panel).toBeVisible();
});

test("the head of the 3D view in the Compare Mode has the button „Notizblock“ too", async () => {
  const { panel } = await openNote();
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  const view = await screen.findByRole("img", { name: "3D" });
  const head = tabOf(view);
  expect(within(head).queryByRole("button", { name: "Notizblock" })).toBeNull();

  fireEvent.click(within(head).getByRole("button", { name: "Vergleich" }));
  const button = await within(head).findByRole("button", { name: "Notizblock" });
  expect(button).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-pressed", "false");
  expect(panel).not.toBeVisible();
});
