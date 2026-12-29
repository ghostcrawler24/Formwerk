import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { mockSlabMesh } from "../src/backend/mock/Scene";
import { viewportContent } from "../src/viewport";
import { branchMenu, selectInPanel, withVariante } from "./branchSupport";

// Ein Bauteil, das kein Werkzeug zeichnet (Freiform, `genericObject`), hat keine Einstellungen
// (#557): Der Einstellungsdialog sagt das, statt die Parameterliste der Wand zu laden, im Projekt
// wie auf einem anderen Model Branch.

const FOLDER = "C:\\Projekte\\Musterhaus";
const FREEFORM = "freeform-001";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Musterhaus with wall-001 on y = 0, 4 m long, and a box from (1, 2) to (3, 3) no tool draws. */
function freeformBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  const box: [number, number][] = [
    [1, 2],
    [3, 2],
    [3, 3],
    [1, 3],
  ];
  project.scenes = [{ ...scene, meshes: [...scene.meshes, mockSlabMesh(FREEFORM, box, 1, 1)] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: FREEFORM, objectType: "genericObject", storeyId: "storey-ground" },
        ],
      },
    },
  });
}

/** Strg+T, and the settings dialog once it says that the Freiform has no settings. */
async function refusedSettings(): Promise<HTMLElement> {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    `„${FREEFORM}“ hat keine Einstellungen.`,
  );
  expect(within(dialog).queryByRole("group")).toBeNull();
  expect(within(dialog).queryByRole("textbox")).toBeNull();
  // Nothing to confirm, only to close.
  expect(within(dialog).queryByRole("button", { name: "OK" })).toBeNull();
  expect(within(dialog).getByRole("button", { name: "Schließen" })).toBeEnabled();
  return dialog;
}

test("a component no tool draws gets no settings of the wall, also selected together with a wall", async () => {
  const backend = freeformBackend();
  const lists = vi.spyOn(backend, "parameterList");
  const plan = await withVariante(backend, "Höher", async () => {
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
  });
  await selectInPanel(FREEFORM);
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual([FREEFORM]));
  lists.mockClear();

  const dialog = await refusedSettings();
  expect(lists).not.toHaveBeenCalled();
  fireEvent.click(within(dialog).getByRole("button", { name: "Schließen" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  // With the wall first in the selection its list must not stand for both either.
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toHaveLength(2));
  lists.mockClear();

  await refusedSettings();
  expect(lists).not.toHaveBeenCalled();
});

test("nor does it in the view on another Model Branch", async () => {
  const backend = freeformBackend();
  const lists = vi.spyOn(backend, "branchParameterList");
  await withVariante(backend, "Höher", async () => {
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value: 3 }]);
  });
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toContain(FREEFORM));
  await selectInPanel(FREEFORM);
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual([FREEFORM]));

  const dialog = await refusedSettings();

  expect(within(dialog).getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  expect(lists).not.toHaveBeenCalled();
});
