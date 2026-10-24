import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { AiLockQuestion, AiOpenSet, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

/*
 * Nachfrage bei Sperren (#226): ein Eintrag des AI Change Set, der ein für die KI gesperrtes
 * Bauteil ändern würde, steht blockiert in „Vorschläge der KI“ und fragt: „Einmalig erlauben“
 * und „Sperre aufheben“ bei AI Access, nur „Einmalig erlauben“ bei gesperrtem Layer. Nach der
 * Antwort ist der Eintrag annehmbar; „Sperre aufheben“ gibt das Bauteil für die KI frei.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

beforeEach(() => {
  // jsdom lays nothing out: the plan gets 800 × 600 px.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
});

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

/** The open set of „Verschiebe die Wand“: entry 1 would move wall-001, locked by `question`. */
function lockedSet(question: AiLockQuestion, message: string): AiOpenSet {
  return {
    order: "Verschiebe die Wand",
    entries: [
      {
        number: 1,
        title: "Verschieben",
        status: "blocked",
        acceptable: false,
        dependsOn: [],
        changes: [],
        warnings: [],
        message,
        question,
      },
    ],
    preview: { scenes: [], allStoreysScene: { meshes: [], surfaces: [] } },
  };
}

function musterhausBackend(openSet: AiOpenSet): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project: musterhaus(),
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground", aiAccess: "locked" },
          { id: "wall-002", objectType: "wall", storeyId: "storey-ground" },
        ],
      },
    },
    ai: { replies: [{ lines: [{ kind: "ai", text: "Die Wand ist gesperrt." }], openSet }] },
  });
}

function chat(): HTMLElement {
  return screen.getByRole("region", { name: "KI" });
}

/** Opens Musterhaus, sends „Verschiebe die Wand“ and returns its entry in „Vorschläge der KI“. */
async function orderAgainstLock(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  const input = within(chat()).getByRole("textbox", { name: "Nachricht an die KI" });
  fireEvent.change(input, { target: { value: "Verschiebe die Wand" } });
  fireEvent.keyDown(input, { key: "Enter" });
  await within(chat()).findByText("Die Wand ist gesperrt.");
  return entry();
}

async function entry(): Promise<HTMLElement> {
  const list = await within(chat()).findByRole("list", { name: "Vorschläge der KI" });
  return within(list).getAllByRole("listitem")[0];
}

const AI_ACCESS: AiLockQuestion = { entityIds: ["wall-001"], unlockable: true };

test("a lock by AI Access asks with both buttons, and allowing once makes the entry acceptable", async () => {
  const backend = musterhausBackend(
    lockedSet(AI_ACCESS, "Die Wand wall-001 ist für die KI gesperrt"),
  );
  const answer = vi.spyOn(backend, "answerAiLock");
  const blocked = await orderAgainstLock(backend);

  expect(within(blocked).getByText("Die Wand wall-001 ist für die KI gesperrt")).toBeVisible();
  expect(within(blocked).getByRole("button", { name: "Einmalig erlauben" })).toBeEnabled();
  expect(within(blocked).getByRole("button", { name: "Sperre aufheben" })).toBeEnabled();
  expect(within(blocked).queryByRole("button", { name: "Annehmen" })).toBeNull();

  fireEvent.click(within(blocked).getByRole("button", { name: "Einmalig erlauben" }));

  expect(answer).toHaveBeenLastCalledWith(1, "allowOnce");
  await waitFor(async () =>
    expect(within(await entry()).getByRole("button", { name: "Annehmen" })).toBeEnabled(),
  );
  expect(within(await entry()).queryByRole("button", { name: "Einmalig erlauben" })).toBeNull();
  // Allowed once, the component stays locked.
  expect(screen.getByRole("button", { name: "Für KI gesperrt: wall-001" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("lifting the lock frees the component for the AI", async () => {
  const backend = musterhausBackend(
    lockedSet(AI_ACCESS, "Die Wand wall-001 ist für die KI gesperrt"),
  );
  const answer = vi.spyOn(backend, "answerAiLock");
  const blocked = await orderAgainstLock(backend);
  expect(screen.getByRole("button", { name: "Für KI gesperrt: wall-001" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  fireEvent.click(within(blocked).getByRole("button", { name: "Sperre aufheben" }));

  expect(answer).toHaveBeenLastCalledWith(1, "unlock");
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Für KI gesperrt: wall-001" })).toHaveAttribute(
      "aria-pressed",
      "false",
    ),
  );
  expect(within(await entry()).getByRole("button", { name: "Annehmen" })).toBeEnabled();
});

test("a locked Layer asks only „Einmalig erlauben“", async () => {
  const backend = musterhausBackend(
    lockedSet(
      { entityIds: ["wall-001"], unlockable: false },
      "Die Wand wall-001 liegt auf dem gesperrten Layer „Wand“",
    ),
  );
  const blocked = await orderAgainstLock(backend);

  expect(within(blocked).getByRole("button", { name: "Einmalig erlauben" })).toBeEnabled();
  expect(within(blocked).queryByRole("button", { name: "Sperre aufheben" })).toBeNull();
});
