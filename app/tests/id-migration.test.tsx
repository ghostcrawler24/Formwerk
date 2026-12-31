import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { expectCurrentBranch, gitPanel } from "./branchSupport";
import { baseChoice, compareSwitch, headOf, violetSwitch } from "./compareSupport";
import { findToolButton } from "./shellButtons";

// Migration beim Öffnen (#465): Ist der aktuelle Branch noch im alten ID-System und hat Working
// Changes, stellt das Öffnen ihn nicht um, sondern fragt wie vor einem Branch-Wechsel: Erst
// committen…, Verwerfen und umstellen, Abbrechen. Die Frage nennt nur „das neue Format“, denn sie
// gilt auch für eine Freiform aus der Zeit vor M5.3 (#553) und fehlende Views (#579). Bei Abbrechen bleibt er im alten
// Format; nach Verwerfen steht der Commit „ID-System umgestellt“ im Verlauf.

const FOLDER = "C:\\Projekte\\Musterhaus";
const QUESTION =
  "Der Branch „variante“ wird auf das neue Format umgestellt. Die Änderungen im Projekt lassen sich vorher committen oder verwerfen.";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus, offen auf dem Branch `variante` aus der Zeit vor dem ID-System, mit Working Changes. */
function oldBranchBackend(change: (project: ProjectState) => void = () => {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  change(project);
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project, idMigrationPending: "variante" } },
  });
}

/** The Branch Code of the branch `name`, as the list of the branch button has it. */
async function codeOf(backend: MockBackendClient, name: string): Promise<string | null> {
  const branches = await backend.branches();
  if (branches.status !== "ok") {
    throw new Error(branches.error.message);
  }
  return branches.data.find((branch) => branch.name === name)?.branchCode ?? null;
}

async function openMusterhaus(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
  return screen.findByRole("dialog", { name: "Du hast Änderungen, die nicht committet sind" });
}

test("Working Changes im Branch aus der Zeit vor dem ID-System: Abbrechen lässt ihn im alten Format", async () => {
  const backend = oldBranchBackend();
  const migrate = vi.spyOn(backend, "migrateCurrentBranch");

  const dialog = await openMusterhaus(backend);

  expect(within(dialog).getByText(QUESTION)).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(migrate).not.toHaveBeenCalled();
  await expectCurrentBranch("variante");
  expect(await codeOf(backend, "variante")).toBeNull();
});

test("Verwerfen und umstellen stellt den Branch um, mit dem Commit „ID-System umgestellt“", async () => {
  const backend = oldBranchBackend();
  const migrate = vi.spyOn(backend, "migrateCurrentBranch");
  const dialog = await openMusterhaus(backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen und umstellen" }));
  expect(
    within(dialog).getByText(
      "Alle Änderungen seit dem letzten Commit gehen verloren, auch neue Dateien. Wirklich verwerfen und „variante“ umstellen?",
    ),
  ).toBeInTheDocument();
  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen" }));

  await waitFor(() => expect(dialog).not.toBeInTheDocument());
  expect(migrate).toHaveBeenCalledExactlyOnceWith({ kind: "discard" });
  const history = within(gitPanel()).getByRole("list", { name: "Verlauf" });
  expect(
    await within(history).findByRole("button", { name: "ID-System umgestellt" }),
  ).toBeInTheDocument();
  const state = await backend.projectState();
  expect(state.status === "ok" && state.data.idMigrationPending).toBeUndefined();
  expect(await codeOf(backend, "variante")).toBe("VA");
});

const NO_AUTHOR =
  "Für den Autor des Model Commits fehlen in der Git-Konfiguration user.name und user.email.";

/** Musterhaus mit dem Branch `variante`, dessen Umstellung an {@link NO_AUTHOR} scheiterte (#678). */
function failedBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: { project, idMigrationPending: "variante", idMigrationFailure: NO_AUTHOR },
    },
  });
}

async function openFailed(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  return screen.findByRole("dialog", { name: "Der Branch ist noch im alten Format" });
}

test("scheiterte die Umstellung, nennt der Dialog den Grund statt der Working Changes (#678)", async () => {
  const dialog = await openFailed(failedBackend());

  expect(within(dialog).getByRole("alert")).toHaveTextContent(NO_AUTHOR);
  expect(within(dialog).queryByRole("button", { name: "Erst committen…" })).toBeNull();
  expect(within(dialog).queryByRole("button", { name: "Verwerfen und umstellen" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
});

test("Erneut versuchen fragt danach nach den Working Changes, die noch im Weg stehen (#678)", async () => {
  const backend = failedBackend();
  const migrate = vi.spyOn(backend, "migrateCurrentBranch");
  const dialog = await openFailed(backend);

  fireEvent.click(within(dialog).getByRole("button", { name: "Erneut versuchen" }));

  const question = await screen.findByRole("dialog", {
    name: "Du hast Änderungen, die nicht committet sind",
  });
  expect(await within(question).findByText(QUESTION)).toBeInTheDocument();
  expect(migrate).toHaveBeenCalledExactlyOnceWith(null);
});

test("scheitert die Umstellung nach dem Verwerfen, nennt der Dialog danach den Grund (#678)", async () => {
  const backend = oldBranchBackend();
  const dialog = await openMusterhaus(backend);
  const state = await backend.projectState();
  if (state.status !== "ok") {
    throw new Error(state.error.message);
  }
  vi.spyOn(backend, "migrateCurrentBranch").mockResolvedValue({
    status: "ok",
    data: { ...state.data, idMigrationFailure: NO_AUTHOR },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen und umstellen" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen" }));

  const reason = await screen.findByText(NO_AUTHOR);
  await waitFor(() =>
    expect(within(dialog).queryByRole("button", { name: "Verwerfen" })).toBeNull(),
  );
  expect(reason).toBeInTheDocument();
});

test("scheitert der neue Versuch, bleibt der Dialog mit dem neuen Grund offen (#678)", async () => {
  const backend = failedBackend();
  const dialog = await openFailed(backend);
  vi.spyOn(backend, "migrateCurrentBranch").mockResolvedValue({
    status: "error",
    error: { message: "Der Branch ließ sich nicht lesen." },
  });

  fireEvent.click(within(dialog).getByRole("button", { name: "Erneut versuchen" }));

  await waitFor(() =>
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Der Branch ließ sich nicht lesen."),
  );
});

/** Lässt `backend` beim Umstellen jedem Geschoss seine View geben, wie der Kern (#579). */
function givesViews(backend: MockBackendClient): void {
  const original = backend.migrateCurrentBranch.bind(backend);
  vi.spyOn(backend, "migrateCurrentBranch").mockImplementation(async (choice) => {
    const result = await original(choice);
    if (result.status !== "ok") {
      return result;
    }
    const views = result.data.storeys.map((storey, index) => ({
      id: `view-00${index + 1}`,
      viewType: "floorPlan" as const,
      name: storey.name,
      storeyId: storey.id,
    }));
    return { status: "ok", data: { ...result.data, views } };
  });
}

/** Antwortet auf die Frage mit „Verwerfen und umstellen“. */
async function discard(dialog: HTMLElement): Promise<void> {
  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen und umstellen" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Verwerfen" }));
  await waitFor(() => expect(dialog).not.toBeInTheDocument());
}

test("eine View auf einem Branch bleibt offen, wenn ihr Geschoss beim Umstellen seine View bekommt (#579)", async () => {
  const backend = oldBranchBackend();
  await backend.openProject(FOLDER);
  // Before the migration the ID of the Storey stands for its View.
  await backend.rememberViewBranch("storey-ground", "main");
  await backend.closeProject();
  const forget = vi.spyOn(backend, "forgetViewBranch");
  givesViews(backend);
  const dialog = await openMusterhaus(backend);
  const tab = { name: "Grundriss Erdgeschoss · main" };
  await screen.findByRole("tab", tab);

  await discard(dialog);

  expect(screen.getAllByRole("tab", tab)).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Grundriss Erdgeschoss · main schließen" }));
  expect(screen.queryByRole("tab", tab)).toBeNull();
  expect(forget).toHaveBeenCalledExactlyOnceWith("view-001", "main");
});

test("der offene Grundriss bleibt offen und aktiv, mit seinem Papiermaßstab (#579)", async () => {
  const backend = oldBranchBackend((project) => {
    project.storeys.push({
      id: "storey-upper",
      name: "Obergeschoss",
      elevation: 3,
      height: 3,
    });
    project.scenes.push(mockStoreyScene("storey-upper", []));
  });
  givesViews(backend);
  const dialog = await openMusterhaus(backend);
  fireEvent.click(await screen.findByRole("tab", { name: "Grundriss Obergeschoss · variante" }));
  const plan = await screen.findByRole("img", { name: "Grundriss Obergeschoss" });
  const scale = screen.getByRole("combobox", { name: "Maßstab" });
  fireEvent.change(scale, { target: { value: "50" } });
  expect(scale).toHaveValue("50");

  await discard(dialog);

  const centre = within(screen.getByRole("main"));
  expect(centre.getByRole("tab", { selected: true })).toHaveTextContent(
    "Grundriss Obergeschoss · variante",
  );
  // The same drawing, not a new one: section and zoom stay too.
  expect(screen.getByRole("img", { name: "Grundriss Obergeschoss" })).toBe(plan);
  expect(screen.getByRole("combobox", { name: "Maßstab" })).toHaveValue("50");
});

test("Vergleich und Überlagerung bleiben am Grundriss, wenn sein Geschoss beim Umstellen seine View bekommt (#579)", async () => {
  const backend = oldBranchBackend();
  givesViews(backend);
  const dialog = await openMusterhaus(backend);
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  const overlaid = () =>
    within(screen.getByRole("group", { name: "Überlagern" })).getByRole("checkbox", {
      name: "main",
    });
  fireEvent.click(compareSwitch(plan));
  const base = await baseChoice(plan);
  const main = within(base).getByRole<HTMLOptionElement>("option", { name: /main/ });
  fireEvent.change(base, { target: { value: main.value } });
  const violet = await violetSwitch(plan);
  const was = violet.getAttribute("aria-pressed");
  fireEvent.click(violet);
  fireEvent.click(overlaid());
  expect(overlaid()).toBeChecked();

  await discard(dialog);

  expect(headOf(plan)).toBeInTheDocument();
  expect(compareSwitch(plan)).toHaveAttribute("aria-pressed", "true");
  expect(await baseChoice(plan)).toHaveValue(main.value);
  expect(await violetSwitch(plan)).not.toHaveAttribute("aria-pressed", was);
  expect(overlaid()).toBeChecked();
});
