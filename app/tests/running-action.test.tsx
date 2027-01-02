import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ErrorMessage, ProjectState, Result, SceneSlab } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { clientPoint, type Metres } from "./planSupport";
import { chooseMethod, findToolButton, showOtherPanels, toolButton } from "./shellButtons";

// Fortschritt und Sperre einer langen Aktion (#502): Beim Öffnen zeigt ein Balken „120 / 501
// Bauteile“; so lange ändert nichts das Projekt, auch nicht über Tasten, Griffe, Infobox und
// KI-Chat, mit dem Grund daneben. Lesen und Bewegen im Plan bleiben frei. Dazu die Reihenfolge
// der Aufträge und der Antworten (#501).

const FOLDER = "C:\\Projekte\\Musterhaus";
const GARAGE = "C:\\Projekte\\Garage";
const TARGET = "C:\\Projekte\\Klon";
const REASON = "Gerade wird ein Projekt geöffnet. Änderungen sind danach wieder möglich.";
const PENDING = "Die letzte Änderung wird noch berechnet. Bitte danach noch einmal versuchen.";

afterEach(() => {
  vi.restoreAllMocks();
});

const SLAB: SceneSlab = {
  entityId: "slab-001",
  outline: [
    { point: [1, 1], bulge: 0 },
    { point: [5, 1], bulge: 0 },
    { point: [5, 3], bulge: 0 },
    { point: [1, 3], bulge: 0 },
  ],
  thickness: 0.25,
  top: 0,
};

/** Musterhaus with the wall-001 from (0, 2) to (0.5, 2) beside the slab-001. */
function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 2 }, end: { x: 0.5, y: 2 } },
  ]);
  scene.meshes.push(
    mockSlabMesh(
      SLAB.entityId,
      SLAB.outline.map(({ point }) => point),
      SLAB.top,
      SLAB.thickness,
    ),
  );
  scene.slabs = [SLAB];
  project.scenes = [scene];
  return project;
}

/** The middle of the view: the plan opens on the middle of what it shows, x 0 to 5, y 1 to 3. */
const CENTRE: Metres = { x: 2.5, y: 2 };
const IN_SLAB: Metres = { x: 3.6, y: 1.3 };

function at(plan: HTMLElement, point: Metres) {
  return clientPoint(plan, point, CENTRE);
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [
      { folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" },
      { folder: GARAGE, name: "Garage", lastOpened: "2026-10-17T09:30:00Z" },
    ],
    folders: {
      [FOLDER]: { project: musterhaus() },
      [GARAGE]: { project: mockProject(GARAGE, "Garage") },
      [TARGET]: { files: [] },
    },
    folderDialog: () => TARGET,
  });
}

type Opened = Result<ProjectState, ErrorMessage>;

/** Lets `method` of `backend` answer only when the test says so. */
function held(backend: MockBackendClient, method: "openProject" | "cloneProject") {
  let answer: (result: Opened) => void = () => {};
  let fail: (error: Error) => void = () => {};
  const spy = vi.spyOn(backend, method).mockImplementation(
    () =>
      new Promise<Opened>((resolve, reject) => {
        answer = resolve;
        fail = reject;
      }),
  );
  return {
    spy,
    answer: (result: Opened) => act(async () => answer(result)),
    fail: (error: Error) => act(async () => fail(error)),
  };
}

const failed = (message: string): Opened => ({ status: "error", error: { message } });

async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return plan;
}

/**
 * Starts „Von GitHub öffnen“ from the open project and closes its dialog: the clone goes on,
 * and the project behind it can be used. Runs `atOnce` in the first moment, before the bar
 * shows, and waits until it does.
 */
async function openAnotherMeanwhile(backend: MockBackendClient, atOnce: () => void = () => {}) {
  const clone = held(backend, "cloneProject");
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "Projekt" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Von GitHub öffnen…" }));
  const dialog = await screen.findByRole("dialog", { name: "Von GitHub öffnen" });
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Adresse" }), {
    target: { value: "https://github.com/erika/musterhaus.git" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Ordner wählen…" }));
  const open = within(dialog).getByRole("button", { name: "Öffnen" });
  await waitFor(() => expect(open).toBeEnabled());
  fireEvent.click(open);
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  atOnce();
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await screen.findByRole("progressbar");
  return clone;
}

function key(name: string, ctrlKey = false) {
  fireEvent.keyDown(document.body, { key: name, ctrlKey });
}

test("beim Öffnen vom Startbildschirm steht der Balken mit „120 / 501 Bauteile“ da und geht mit der Antwort", async () => {
  const backend = musterhausBackend();
  // The state of the mock itself: it has the meshes the UI then asks for (#620).
  const opened = await backend.openProject(FOLDER);
  const opening = held(backend, "openProject");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));

  const bar = await screen.findByRole("progressbar", { name: "Projekt wird geöffnet" });
  expect(bar).not.toHaveAttribute("aria-valuenow");
  act(() => backend.reportProgress({ action: "openProject", done: 120, total: 501 }));

  expect(screen.getByText("120 / 501 Bauteile")).toBeInTheDocument();
  expect(bar).toHaveAttribute("aria-valuenow", "120");
  expect(bar).toHaveAttribute("aria-valuemax", "501");

  await opening.answer(opened);
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(screen.queryByRole("progressbar")).toBeNull();
});

test("ein zweiter Klick auf Öffnen und einer auf ein anderes Projekt rufen das Backend nicht noch einmal", async () => {
  const backend = musterhausBackend();
  const opening = held(backend, "openProject");
  render(<App backend={backend} />);
  const entry = await screen.findByRole("button", { name: /Musterhaus/ });

  fireEvent.click(entry);
  fireEvent.click(entry);
  fireEvent.click(screen.getByRole("button", { name: /Garage/ }));
  fireEvent.click(screen.getByRole("button", { name: "Projekt öffnen" }));
  await screen.findByRole("progressbar");

  expect(opening.spy.mock.calls).toEqual([[FOLDER]]);
  expect(entry).toBeDisabled();
});

test("nach einem Fehler und nach einem Absturz beim Öffnen ist der Balken weg und nichts mehr gesperrt", async () => {
  // The start screen hands a crash on as an unhandled rejection; only the lock counts here.
  const ignore = (event: PromiseRejectionEvent) => event.preventDefault();
  const crashed = vi.fn();
  process.on("unhandledRejection", crashed);
  window.addEventListener("unhandledrejection", ignore);
  try {
    const backend = musterhausBackend();
    const opening = held(backend, "openProject");
    render(<App backend={backend} />);
    const entry = await screen.findByRole("button", { name: /Musterhaus/ });

    fireEvent.click(entry);
    await screen.findByRole("progressbar");
    await opening.answer(failed("Der Ordner fehlt."));
    expect(await screen.findByText("Der Ordner fehlt.")).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).toBeNull();

    fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
    await screen.findByRole("progressbar");
    await opening.fail(new Error("abgestürzt"));
    await waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());

    opening.spy.mockRestore();
    fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
    expect(await screen.findByRole("img", { name: "Grundriss Erdgeschoss" })).toBeInTheDocument();
  } finally {
    process.off("unhandledRejection", crashed);
    window.removeEventListener("unhandledrejection", ignore);
  }
});

test("ein kurzes Öffnen zeigt keinen Balken", async () => {
  const shown = vi.fn();
  const observer = new MutationObserver(() => {
    if (document.querySelector("[role=progressbar]") !== null) {
      shown();
    }
  });
  observer.observe(document.body, { childList: true, subtree: true });

  await openPlan(musterhausBackend());

  observer.disconnect();
  expect(shown).not.toHaveBeenCalled();
});

test("während der Aktion sind Werkzeuge und Befehle mit Änderung ausgegraut und sagen warum; danach gehen sie wieder", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  const clone = await openAnotherMeanwhile(backend);

  for (const name of ["Wand", "Decke", "Fenster", "Tür"] as const) {
    expect(toolButton(name)).toBeDisabled();
    expect(toolButton(name)).toHaveAttribute("title", `${name}: ${REASON}`);
  }
  const banner = screen.getByRole("banner");
  for (const name of ["Rückgängig", "Wiederholen", "Model Commit"]) {
    const button = within(banner).getByRole("button", { name });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("title", `${name}: ${REASON}`);
  }
  fireEvent.click(within(banner).getByRole("button", { name: "Projekt" }));
  for (const name of ["Von GitHub öffnen…", "Geschosse", "Projekt-Einstellungen"]) {
    expect(screen.getByRole("menuitem", { name })).toBeDisabled();
  }
  expect(screen.getByText(REASON, { selector: ".statusbar-hint" })).toBeInTheDocument();

  await clone.answer(failed("Keine Verbindung."));

  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(screen.queryByText(REASON)).toBeNull();
  expect(toolButton("Wand")).toBeEnabled();
  expect(within(banner).getByRole("button", { name: "Model Commit" })).toBeEnabled();
});

test("während der Aktion ändern auch Tasten, Griffe und die Infobox nichts und nennen den Grund", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  const undo = vi.spyOn(backend, "undo");
  const remove = vi.spyOn(backend, "deleteObjects");
  const thickness = await screen.findByRole("textbox", { name: "Dicke" });
  expect(thickness).not.toHaveAttribute("readonly");
  await openAnotherMeanwhile(backend);

  key("w");
  expect(toolButton("Wand")).toHaveAttribute("aria-pressed", "false");
  expect(await screen.findByRole("alert")).toHaveTextContent(REASON);
  key("z", true);
  key("Delete");
  // A handle of the selected slab.
  fireEvent.click(plan, at(plan, { x: 5, y: 3 }));
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();
  expect(screen.getByRole("textbox", { name: "Dicke" })).toHaveAttribute("readonly");
  expect(screen.getByRole("textbox", { name: "Dicke" })).toHaveAttribute("title", REASON);

  await act(async () => {});
  expect(undo).not.toHaveBeenCalled();
  expect(remove).not.toHaveBeenCalled();
});

test("während der Aktion bleiben Auswählen, Messen und Zoomen frei", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  await openAnotherMeanwhile(backend);

  fireEvent.click(plan, at(plan, IN_SLAB));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["slab-001"]);
  const zoom = screen.getByLabelText("Zoom").textContent;
  fireEvent.wheel(plan, { deltaY: -200, ...at(plan, IN_SLAB) });
  await waitFor(() => expect(screen.getByLabelText("Zoom").textContent).not.toBe(zoom));
  expect(toolButton("Messen")).toBeEnabled();
  key("m");
  expect(toolButton("Messen")).toHaveAttribute("aria-pressed", "true");
});

test("eine begonnene Wand geht nach der Aktion weiter, ein Klick währenddessen setzt keinen Punkt", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const createWall = vi.spyOn(backend, "createWall");
  key("w");
  fireEvent.click(plan, at(plan, { x: 1, y: 3.5 }));
  const clone = await openAnotherMeanwhile(backend);

  fireEvent.click(plan, at(plan, { x: 3, y: 3.5 }));
  await clone.answer(failed("Keine Verbindung."));
  expect(createWall).not.toHaveBeenCalled();
  fireEvent.click(plan, at(plan, { x: 4, y: 3.5 }));

  await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
  expect(createWall.mock.calls[0][0]).toMatchObject({ start: [1, 3.5], end: [4, 3.5] });
});

test.each([
  ["Fenster", "n", "createWindow"],
  ["Tür", "d", "createDoor"],
] as const)(
  "der gesetzte Ort von „%s“ bleibt während der Aktion; erst ein Klick danach legt an",
  async (_, shortcut, method) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const create = vi.spyOn(backend, method);
    key(shortcut);
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2 }));
    const clone = await openAnotherMeanwhile(backend);

    fireEvent.click(plan, at(plan, { x: 0.25, y: 2.05 }));
    await clone.answer(failed("Keine Verbindung."));
    expect(create).not.toHaveBeenCalled();
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2.05 }));

    await waitFor(() => expect(create).toHaveBeenCalledOnce());
  },
);

test.each([
  ["Wand", "w", "wall", "Dicke", "thickness"],
  ["Decke", "f", "slab", "Dicke", "thickness"],
  ["Fenster", "n", "window", "Breite", "width"],
  ["Tür", "d", "door", "Breite", "width"],
] as const)(
  "die Voreinstellung von „%s“ ändert das Projekt nicht und bleibt während der Aktion in Infobox und Menü frei",
  async (label, shortcut, tool, field, parameter) => {
    const backend = musterhausBackend();
    await openPlan(backend);
    const save = vi.spyOn(backend, "saveToolPresets");
    key(shortcut);
    await screen.findByRole("textbox", { name: field });
    await openAnotherMeanwhile(backend);

    const input = screen.getByRole("textbox", { name: field });
    expect(input).not.toHaveAttribute("readonly");
    fireEvent.change(input, { target: { value: "0.40" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(tool, [{ key: parameter, value: 0.4 }]),
    );
    fireEvent.click(
      within(screen.getByRole("banner")).getByRole("button", { name: "Einstellungen" }),
    );
    expect(
      screen.getByRole("menuitem", { name: `Werkzeug-Voreinstellungen: ${label}` }),
    ).toBeEnabled();
  },
);

test("Enter im Eingabefeld am Zeiger verwirft während der Aktion nichts: die Eingabe steht danach noch da", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const move = vi.spyOn(backend, "moveObjects");
  fireEvent.click(plan, at(plan, IN_SLAB));
  // The body of the selected slab starts „Verschieben“.
  fireEvent.click(plan, at(plan, IN_SLAB));
  fireEvent.pointerMove(plan, { ...at(plan, { x: 4.6, y: 1.3 }), pointerId: 1 });
  key("2");
  const length = () => screen.getByRole("textbox", { name: "Länge" });
  expect(length()).toHaveValue("2");
  const clone = await openAnotherMeanwhile(backend);

  fireEvent.keyDown(length(), { key: "Enter" });

  expect(await screen.findByRole("alert")).toHaveTextContent(REASON);
  expect(move).not.toHaveBeenCalled();
  expect(length()).toHaveValue("2");
  await clone.answer(failed("Keine Verbindung."));
  fireEvent.keyDown(length(), { key: "Enter" });
  await waitFor(() => expect(move).toHaveBeenCalledOnce());
  expect(move.mock.calls[0][0]).toEqual(["slab-001"]);
});

test.each(["Enter", "Klick"])(
  "eine begonnene Wand bleibt auch, wenn %s sie im ersten Moment der Aktion beenden soll",
  async (end) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const createWall = vi.spyOn(backend, "createWall");
    key("w");
    fireEvent.click(plan, at(plan, { x: 1, y: 3.5 }));
    fireEvent.pointerMove(plan, { ...at(plan, { x: 3, y: 3.5 }), pointerId: 1 });
    if (end === "Enter") {
      key("2");
    }
    const clone = await openAnotherMeanwhile(backend, () => {
      if (end === "Enter") {
        fireEvent.keyDown(screen.getByRole("textbox", { name: "Länge" }), { key: "Enter" });
      } else {
        fireEvent.click(plan, at(plan, { x: 3, y: 3.5 }));
      }
    });
    await clone.answer(failed("Keine Verbindung."));
    expect(createWall).not.toHaveBeenCalled();

    if (end === "Enter") {
      const length = screen.getByRole("textbox", { name: "Länge" });
      expect(length).toHaveValue("2");
      fireEvent.keyDown(length, { key: "Enter" });
    } else {
      fireEvent.click(plan, at(plan, { x: 3, y: 3.5 }));
    }

    await waitFor(() => expect(createWall).toHaveBeenCalledOnce());
    expect(createWall.mock.calls[0][0]).toMatchObject({ start: [1, 3.5], end: [3, 3.5] });
  },
);

test.each(["Klick", "Enter"])(
  "eine begonnene Decke bleibt, wenn %s sie im ersten Moment der Aktion schließen soll",
  async (end) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const createSlab = vi.spyOn(backend, "createSlab");
    fireEvent.click(toolButton("Decke"));
    const click = (x: number, y: number) => fireEvent.click(plan, at(plan, { x, y }));
    const close = () => (end === "Klick" ? click(1, 3.4) : key("Enter"));
    click(1, 3.4);
    click(3, 3.4);
    click(3, 4);
    const clone = await openAnotherMeanwhile(backend, close);
    await clone.answer(failed("Keine Verbindung."));
    expect(createSlab).not.toHaveBeenCalled();

    close();

    await waitFor(() => expect(createSlab).toHaveBeenCalledOnce());
  },
);

test.each([
  ["Fenster", "n", "createWindow"],
  ["Tür", "d", "createDoor"],
] as const)(
  "der gesetzte Ort von „%s“ bleibt, wenn ein Klick im ersten Moment der Aktion anlegen soll",
  async (_, shortcut, method) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const create = vi.spyOn(backend, method);
    key(shortcut);
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2 }));
    const side = () => fireEvent.click(plan, at(plan, { x: 0.25, y: 2.05 }));
    const clone = await openAnotherMeanwhile(backend, side);
    await clone.answer(failed("Keine Verbindung."));
    expect(create).not.toHaveBeenCalled();

    side();

    await waitFor(() => expect(create).toHaveBeenCalledOnce());
  },
);

test.each([
  ["Fenster", "n", "createWindow"],
  ["Tür", "d", "createDoor"],
] as const)(
  "der getippte Abstand von „%s“ steht nach der Aktion noch da, wenn Enter ihn im ersten Moment übernehmen soll",
  async (_, shortcut, method) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const create = vi.spyOn(backend, method);
    key(shortcut);
    fireEvent.pointerMove(plan, { ...at(plan, { x: 0.25, y: 2 }), pointerId: 1 });
    const distance = () => screen.getByRole("textbox", { name: "Länge" });
    await screen.findByRole("textbox", { name: "Länge" });
    fireEvent.change(distance(), { target: { value: "0.3" } });
    const enter = () => fireEvent.keyDown(distance(), { key: "Enter" });
    const clone = await openAnotherMeanwhile(backend, enter);
    await clone.answer(failed("Keine Verbindung."));
    expect(distance()).toHaveValue("0.3");

    enter();
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2.05 }));

    await waitFor(() => expect(create).toHaveBeenCalledOnce());
    expect(create.mock.calls[0][0]).toMatchObject({ distance: 0.3 });
  },
);

test("ein Wandzug bleibt, wenn Enter ihn im ersten Moment der Aktion beenden soll", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const createWalls = vi.spyOn(backend, "createWalls");
  key("w");
  await chooseMethod("Polywand");
  for (const [x, y] of [
    [1, 3.4],
    [3, 3.4],
    [3, 4],
  ]) {
    fireEvent.click(plan, at(plan, { x, y }));
  }
  const clone = await openAnotherMeanwhile(backend, () => key("Enter"));
  await clone.answer(failed("Keine Verbindung."));
  expect(createWalls).not.toHaveBeenCalled();

  key("Enter");

  await waitFor(() => expect(createWalls).toHaveBeenCalledOnce());
});

test("eine Notiz, deren Speichern die Aktion ablehnt, behält den Text und wird danach gespeichert", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await showOtherPanels();
  const panel = screen.getByRole("region", { name: "Notizblock" });
  fireEvent.click(await within(panel).findByRole("button", { name: "Neue Notiz" }));
  const text = await within(panel).findByRole("textbox", { name: "Text" });
  const clone = await openAnotherMeanwhile(backend);

  fireEvent.change(text, { target: { value: "Entwurf" } });
  fireEvent.blur(text);

  expect(await screen.findByRole("alert")).toHaveTextContent(REASON);
  expect(text).toHaveValue("Entwurf");
  await clone.answer(failed("Keine Verbindung."));
  fireEvent.blur(text);
  await waitFor(async () =>
    expect(await backend.notes()).toMatchObject({ data: [{ id: "note-001", text: "Entwurf" }] }),
  );
});

test("während der Aktion geht kein Auftrag an die KI, und der Text bleibt stehen", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  const send = vi.spyOn(backend, "sendAiOrder");
  const field = screen.queryByLabelText("Nachricht an die KI");
  if (field === null) {
    fireEvent.click(screen.getByRole("button", { name: /KI-Chat/ }));
  }
  const input = await screen.findByLabelText("Nachricht an die KI");
  fireEvent.change(input, { target: { value: "Zeichne eine Wand." } });
  await openAnotherMeanwhile(backend);

  const button = screen.getByRole("button", { name: "Senden" });
  expect(button).toBeDisabled();
  expect(button).toHaveAttribute("title", REASON);
  fireEvent.keyDown(input, { key: "Enter" });

  expect(send).not.toHaveBeenCalled();
  expect(input).toHaveValue("Zeichne eine Wand.");
});

test("Rückgängig gleich nach dem Zeichnen kommt nach der Wand, die noch ihre Voreinstellungen liest", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  const sent: string[] = [];
  const createWall = backend.createWall.bind(backend);
  const undo = backend.undo.bind(backend);
  vi.spyOn(backend, "createWall").mockImplementation((wall) => {
    sent.push("createWall");
    return createWall(wall);
  });
  vi.spyOn(backend, "undo").mockImplementation(() => {
    sent.push("undo");
    return undo();
  });
  let loaded: () => void = () => {};
  const toolPresets = backend.toolPresets.bind(backend);
  vi.spyOn(backend, "toolPresets").mockImplementation(async (tool) => {
    if (tool === "wall") {
      await new Promise<void>((resolve) => {
        loaded = resolve;
      });
    }
    return toolPresets(tool);
  });

  key("w");
  fireEvent.click(plan, at(plan, { x: 1, y: 3.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 3.5 }));
  key("z", true);
  await act(async () => loaded());

  await waitFor(() => expect(sent).toEqual(["createWall", "undo"]));
});

test.each([
  ["Fenster", "n", "window", "createWindow"],
  ["Tür", "d", "door", "createDoor"],
] as const)(
  "Rückgängig gleich nach „%s“ kommt nach dem Anlegen, das noch seine Voreinstellungen liest",
  async (_, shortcut, kind, method) => {
    const backend = musterhausBackend();
    const plan = await openPlan(backend);
    const sent: string[] = [];
    const undo = backend.undo.bind(backend);
    vi.spyOn(backend, method).mockImplementation(async () => {
      sent.push(method);
      return { status: "error" as const, error: { message: "Kein Platz." } };
    });
    vi.spyOn(backend, "undo").mockImplementation(() => {
      sent.push("undo");
      return undo();
    });
    let loaded: () => void = () => {};
    const toolPresets = backend.toolPresets.bind(backend);
    vi.spyOn(backend, "toolPresets").mockImplementation(async (tool) => {
      if (tool === kind) {
        await new Promise<void>((resolve) => {
          loaded = resolve;
        });
      }
      return toolPresets(tool);
    });

    key(shortcut);
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2 }));
    fireEvent.click(plan, at(plan, { x: 0.25, y: 2.05 }));
    key("z", true);
    await act(async () => loaded());

    await waitFor(() => expect(sent).toEqual([method, "undo"]));
  },
);

test("„Installieren und neu starten“ gleich nach dem Zeichnen kommt nach der Wand, die noch ihre Voreinstellungen liest", async () => {
  const backend = musterhausBackend();
  vi.spyOn(backend, "checkForUpdate").mockResolvedValue({
    status: "ok",
    data: { version: "0.1.1", notes: null },
  });
  const plan = await openPlan(backend);
  const sent: string[] = [];
  const createWall = backend.createWall.bind(backend);
  vi.spyOn(backend, "createWall").mockImplementation((wall) => {
    sent.push("createWall");
    return createWall(wall);
  });
  vi.spyOn(backend, "installUpdate").mockImplementation(() => {
    sent.push("installUpdate");
    return new Promise(() => {});
  });
  let loaded: () => void = () => {};
  const toolPresets = backend.toolPresets.bind(backend);
  vi.spyOn(backend, "toolPresets").mockImplementation(async (tool) => {
    if (tool === "wall") {
      await new Promise<void>((resolve) => {
        loaded = resolve;
      });
    }
    return toolPresets(tool);
  });

  key("w");
  fireEvent.click(plan, at(plan, { x: 1, y: 3.5 }));
  fireEvent.click(plan, at(plan, { x: 4, y: 3.5 }));
  fireEvent.click(screen.getByRole("button", { name: "Installieren und neu starten" }));
  expect(sent).toEqual([]);
  await act(async () => loaded());

  await waitFor(() => expect(sent).toEqual(["createWall", "installUpdate"]));
});

test("Rückgängig gleich nach dem Ausschneiden kommt nach dem Löschen, das noch auf die Kopie wartet", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  const sent: string[] = [];
  const remove = backend.deleteObjects.bind(backend);
  const undo = backend.undo.bind(backend);
  const copy = backend.copyToClipboard.bind(backend);
  vi.spyOn(backend, "deleteObjects").mockImplementation((ids) => {
    sent.push("deleteObjects");
    return remove(ids);
  });
  vi.spyOn(backend, "undo").mockImplementation(() => {
    sent.push("undo");
    return undo();
  });
  let copied: () => void = () => {};
  vi.spyOn(backend, "copyToClipboard").mockImplementation(async (ids) => {
    await new Promise<void>((resolve) => {
      copied = resolve;
    });
    return copy(ids);
  });

  key("x", true);
  key("z", true);
  await act(async () => copied());

  await waitFor(() => expect(sent).toEqual(["deleteObjects", "undo"]));
});

test("solange eine Änderung läuft, startet am Punkt einer Decke nichts: seine Nummer kann danach eine andere sein", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  fireEvent.click(plan, at(plan, IN_SLAB));
  const thickness = await screen.findByRole("textbox", { name: "Dicke" });
  let done: () => void = () => {};
  const change = backend.changeObjectParameters.bind(backend);
  vi.spyOn(backend, "changeObjectParameters").mockImplementation(async (ids, settings) => {
    await new Promise<void>((resolve) => {
      done = resolve;
    });
    return change(ids, settings);
  });
  fireEvent.change(thickness, { target: { value: "0.30" } });
  fireEvent.keyDown(thickness, { key: "Enter" });

  fireEvent.click(plan, at(plan, { x: 5, y: 3 }));
  expect(await screen.findByRole("alert")).toHaveTextContent(PENDING);
  expect(screen.queryByRole("toolbar", { name: "Pet Palette" })).toBeNull();

  await act(async () => done());
  await waitFor(() => {
    fireEvent.click(plan, at(plan, { x: 5, y: 3 }));
    expect(screen.getByRole("toolbar", { name: "Pet Palette" })).toBeInTheDocument();
  });
});
