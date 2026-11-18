import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MergeEntry, ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

// Merge, gleiche neue ID umnummerieren (#367): die Zeile eines umnummerierten Bauteils in
// Schritt 2 nennt seinen alten Namen („hieß in variante wall-002“).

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

/** The part „Branches“ of the panel Git. */
function branchesPart(): HTMLElement {
  return within(screen.getByRole("region", { name: "Git" })).getByRole("region", {
    name: "Branches",
  });
}

/** The entry `name` of the context menu of the branch `branch`. */
async function branchMenu(branch: string, name: string): Promise<void> {
  const list = await within(branchesPart()).findByRole("list", { name: "Branches" });
  fireEvent.contextMenu(await within(list).findByRole("button", { name: branch }));
  fireEvent.click(await screen.findByRole("menuitem", { name }));
}

function entry(partial: Partial<MergeEntry> & Pick<MergeEntry, "key" | "entityId">): MergeEntry {
  return {
    kind: "created",
    name: "Wand",
    hostId: null,
    shown: [partial.entityId],
    parameters: [],
    conflicts: [],
    against: [],
    status: { status: "open" },
    ...partial,
  };
}

test("the row of a renumbered wall in step 2 names the ID it had in the incoming branch", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
  vi.spyOn(backend, "mergeStart").mockResolvedValue({
    status: "ok",
    data: {
      source: "variante",
      target: "main",
      step1: [],
      step2: [
        entry({ key: "new:wall-003", entityId: "wall-003", renamedFrom: "wall-002" }),
        entry({ key: "new:window-001", entityId: "window-001", name: "Fenster", hostId: "wall-003" }),
      ],
      step1Done: true,
      step2Done: false,
      result: null,
      notes: [],
    },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  fireEvent.click(within(branchesPart()).getByRole("button", { name: "Neuer Branch…" }));
  const dialog = await screen.findByRole("dialog", { name: "Neuer Branch" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), {
    target: { value: "variante" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Anlegen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  await branchMenu("main", "Wechseln");

  await waitFor(() =>
    expect(within(branchesPart()).getByRole("button", { name: "main" })).toHaveAttribute(
      "aria-current",
      "true",
    ),
  );
  await branchMenu("variante", "In main mergen");

  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  fireEvent.click(within(tab).getByRole("button", { name: /^Schritt 2/ }));
  const rows = [...within(tab).getByRole("list", { name: "Schritt 2" }).children] as HTMLElement[];
  expect(rows[0]).toHaveTextContent("Wand wall-003");
  expect(rows[0]).toHaveTextContent("hieß in variante wall-002");
  expect(rows[1]).not.toHaveTextContent("hieß in");
});
