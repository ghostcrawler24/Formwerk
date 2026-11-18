import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MergeEntry, MergeState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { findToolButton } from "./shellButtons";

// Merge von CAD-Attributen, Einstellungen und übrigen Dateien (#370): Ihre Zeilen stehen in den
// Schritten wie die eines Bauteils, benannt nach dem, was sie sind („Layer Fassade“, „Stift 3
// von Stiftset Standard“, „Projekteinstellungen“, „Datei“); haben beide Branches eine Datei
// geändert, ist das ein Widerspruch der ganzen Datei.

const FOLDER = "C:\\Projekte\\Musterhaus";

const TAB = "Merge variante → main";

afterEach(() => {
  vi.restoreAllMocks();
});

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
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

/** Musterhaus opened with the branch `variante` beside `main`, which is current. */
async function withVariante(backend: MockBackendClient): Promise<void> {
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
  await screen.findByRole("button", { name: "Branch variante" });
  await branchMenu("main", "Wechseln");
  await screen.findByRole("button", { name: "Branch main" });
}

function entry(fields: Partial<MergeEntry> & Pick<MergeEntry, "key" | "entityId" | "name">): MergeEntry {
  return {
    kind: "updated",
    hostId: null,
    shown: [fields.entityId],
    parameters: [],
    conflicts: [],
    against: [],
    status: { status: "open" },
    ...fields,
  };
}

/** A merge whose rows are a new Layer, a pen, the Project Settings and a file. */
const MERGE: MergeState = {
  source: "variante",
  target: "main",
  step1: [
    entry({ key: "new:layer-002", entityId: "layer-002", name: "Layer Fassade", kind: "created" }),
    entry({
      key: "chg:pen-set-001/pen-3",
      entityId: "pen-set-001/pen-3",
      name: "Stift 3 von Stiftset Standard",
      hostId: "pen-set-001",
      parameters: [
        { path: "width", before: { state: "set", value: 0.25 }, after: { state: "set", value: 0.35 } },
      ],
    }),
    entry({ key: "chg:notizen.txt", entityId: "notizen.txt", name: "Datei" }),
  ],
  step2: [],
  step1Done: false,
  step2Done: false,
  result: null,
  notes: [],
};

/** {@link MERGE} with step 1 kept and in step 2 a file both branches changed. */
const STEP_2: MergeState = {
  ...MERGE,
  step1: MERGE.step1.map((row) => ({ ...row, status: { status: "decided", answer: "keep" } })),
  step1Done: true,
  step2: [
    entry({
      key: "chg:project.json",
      entityId: "project.json",
      name: "Projekteinstellungen",
      parameters: [
        { path: "name", before: { state: "set", value: "Merge" }, after: { state: "set", value: "Musterhaus" } },
      ],
    }),
    entry({
      key: "chg:notizen.txt",
      entityId: "notizen.txt",
      name: "Datei",
      conflicts: [
        {
          path: "",
          base: { state: "set", value: "Erdgeschoss" },
          target: { state: "set", value: "Erdgeschoss mit Keller" },
          incoming: { state: "set", value: "Erdgeschoss ohne Keller" },
          answer: null,
        },
      ],
    }),
  ],
};

test("rows of CAD Attributes, Project Settings and files stand in the steps, a file both branches changed is a contradiction of the whole file", async () => {
  const backend = musterhausBackend();
  await withVariante(backend);
  vi.spyOn(backend, "mergeStart").mockResolvedValue({ status: "ok", data: MERGE });
  vi.spyOn(backend, "mergeState").mockResolvedValue({ status: "ok", data: MERGE });
  const answer = vi
    .spyOn(backend, "mergeKeepAll")
    .mockResolvedValue({ status: "ok", data: STEP_2 });
  const conflictAnswer = vi
    .spyOn(backend, "mergeAnswer")
    .mockResolvedValue({ status: "ok", data: STEP_2 });

  await branchMenu("variante", "In main mergen");
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: TAB })).toHaveAttribute("aria-selected", "true"),
  );
  const tab = screen.getByRole("region", { name: TAB });
  const step1 = within(tab).getByRole("list", { name: "Schritt 1" });
  expect(Array.from(step1.children, (row) => row.firstElementChild?.textContent)).toEqual([
    "Layer Fassade layer-002 erstellt (offen)",
    "Stift 3 von Stiftset Standard pen-set-001/pen-3 in pen-set-001 geändert (offen)",
    "Datei notizen.txt geändert (offen)",
  ]);
  expect(within(step1).getByRole("list", { name: "Parameter von pen-set-001/pen-3" })).toHaveTextContent(
    "width: 0.25 → 0.35",
  );

  fireEvent.click(within(tab).getByRole("button", { name: "Alle behalten" }));
  await waitFor(() => expect(answer).toHaveBeenCalled());
  const step2 = await within(tab).findByRole("list", { name: "Schritt 2" });
  const file = within(step2).getByRole("group", { name: "ganze Datei" });
  fireEvent.click(within(file).getByRole("button", { name: "wie variante: Erdgeschoss ohne Keller" }));
  await waitFor(() =>
    expect(conflictAnswer).toHaveBeenLastCalledWith("chg:notizen.txt|", "incoming"),
  );
  expect(within(file).getByRole("button", { name: "wie main: Erdgeschoss mit Keller" })).toBeInTheDocument();
});
