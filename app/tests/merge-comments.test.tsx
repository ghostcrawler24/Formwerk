import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { branchMenu, newBranchButton, switchToBranch } from "./branchSupport";
import { findToolButton } from "./shellButtons";

// Kommentare im Merge (#395): ein Comment Thread ist eine Zeile ohne Host („Kommentar
// comment-001 geändert“); die Antworten beider Branches kommen ohne Widerspruch zusammen, und
// „Erledigt“ in variante kommt mit.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

/** The project Musterhaus with the wall wall-001, as last committed on `main`. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

/** The first line of each row of the list `name` in the merge tab `tab`. */
function rows(tab: HTMLElement, name: string): (string | null | undefined)[] {
  const list = within(tab).getByRole("list", { name });
  return Array.from(list.children, (row) => row.firstElementChild?.textContent);
}

test("a Comment Thread both branches replied to is one row without host and comes together without a contradiction", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  const accepted = async (result: Promise<{ status: string }>) =>
    expect((await result).status).toBe("ok");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  await accepted(backend.createComment(["wall-001"], "Brüstung prüfen"));
  await accepted(backend.modelCommit("Kommentar", ""));
  fireEvent.click(newBranchButton());
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  await waitFor(() =>
    expect(within(dialog).getByRole("button", { name: "Anlegen" })).toBeEnabled(),
  );
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await screen.findByRole("button", { name: "Branch variante" });
  await accepted(backend.replyToComment("comment-001", "In variante geprüft"));
  await accepted(backend.resolveComment("comment-001", true));
  await accepted(backend.modelCommit("Geprüft", ""));
  await switchToBranch("main");
  await screen.findByRole("button", { name: "Branch main" });
  await accepted(backend.replyToComment("comment-001", "Auf main nachgemessen"));
  await accepted(backend.modelCommit("Nachgemessen", ""));

  await branchMenu("variante", "In main mergen");

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  expect(rows(tab, "Schritt 1")).toEqual(["Kommentar comment-001 geändert (offen)"]);
  // The reply of main is a new entry of `entries`, by its key, shown as the reply it is.
  expect(
    within(tab).getByRole("list", { name: "Parameter von comment-001" }),
  ).toHaveTextContent(/^Antwort von Erika Mustermann: Auf main nachgemessen$/);

  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await within(tab).findByRole("list", { name: "Schritt 2" });
  expect(rows(tab, "Schritt 2")).toEqual(["Kommentar comment-001 geändert (offen)"]);
  const step2 = within(tab).getByRole("list", { name: "Schritt 2" });
  const parameters = within(step2).getByRole("list", { name: "Parameter von comment-001" });
  expect(Array.from(parameters.children, (row) => row.textContent)).toEqual([
    "Status: offen → erledigt",
    "Antwort von Erika Mustermann: In variante geprüft",
  ]);
  expect(
    within(step2).queryByRole("list", { name: "Widersprüche von comment-001" }),
    "a reply on each side is no contradiction",
  ).toBeNull();

  fireEvent.click(within(tab).getByRole("button", { name: "Alle ohne Widerspruch übernehmen" }));
  const result = await within(tab).findByRole("list", { name: "Ergebnis" });
  expect(result).toHaveTextContent("Kommentar comment-001");
  fireEvent.click(within(tab).getByRole("button", { name: "Merge abschließen" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: TAB })).toBeNull());

  const threads = await backend.commentThreads();
  // Entries of the same second go by their key; the order by time is a test of the panel.
  expect(
    threads.status === "ok"
      ? threads.data.map(({ id, resolved, entries }) => ({
          id,
          resolved,
          texts: entries.map(({ text }) => text).sort(),
        }))
      : threads,
  ).toEqual([
    {
      id: "comment-001",
      resolved: true,
      texts: ["Auf main nachgemessen", "Brüstung prüfen", "In variante geprüft"],
    },
  ]);
});
