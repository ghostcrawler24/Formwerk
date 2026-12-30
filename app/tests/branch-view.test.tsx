import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { CadAttributeKind, ParameterSetting } from "../src/backend/BackendClient";
import { viewportContent } from "../src/viewport";
import {
  branchMenu,
  createBranch,
  expectCurrentBranch,
  selectInPanel,
  switchToBranch,
  twoWallsBackend,
  varianteHigherWithoutWall002,
  windowAndSlabBackend,
  withVariante,
} from "./branchSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, showOtherPanels, toolButton } from "./shellButtons";

// Eine View auf einen anderen Model Branch (#385): „View auf Branch öffnen“ im Kontextmenü eines
// Branch öffnet den Grundriss desselben Geschosses als eigenen Tab „Grundriss Erdgeschoss ·
// variante“, mit der Farbe des Branch, ohne Checkout. Die View ist nur lesbar: die Werkzeuge
// sind ausgegraut außer Auswahl und Messen, ein Hinweisband nennt den Branch und wechselt mit
// „Zu variante wechseln“ wie die Liste der Branches; Auswahl und Infobox zeigen die Werte des
// Branch nur zum Ansehen.

const VIEW = "Grundriss Erdgeschoss · variante";

afterEach(() => {
  vi.restoreAllMocks();
});

/** On the body of wall-001, beside its axis, in {@link musterhaus}. */
const ON_WALL_001: Metres = { x: 2, y: 0.04 };

/** The tab `name` in the middle. */
function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name });
}

/** The colour that marks the tab `name` beside its title; `null` without a mark. */
function accentOf(name: string): string | null {
  const mark = tab(name).querySelector<HTMLElement>(".shell-tab-accent");
  return mark === null ? null : mark.style.getPropertyValue("--tab-accent");
}

/** The floor plan of the view on variante, once it is shown. */
function findView(): Promise<HTMLElement> {
  return screen.findByRole("img", { name: VIEW });
}

/** A click on `at` in `plan`, at the view it shows now. */
function clickAt(plan: HTMLElement, at: Metres): void {
  fireEvent.click(plan, clientPoint(plan, at, viewportContent(plan)?.centre));
}

function infobox(): HTMLElement {
  return within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });
}

test("„View auf Branch öffnen“ shows the floor plan of the branch in a tab of its own, with its colour, without a checkout", async () => {
  const backend = twoWallsBackend();
  const scene = vi.spyOn(backend, "branchScene");
  const switchBranch = vi.spyOn(backend, "switchBranch");
  await varianteHigherWithoutWall002(backend);
  switchBranch.mockClear();

  await branchMenu("variante", "View auf Branch öffnen");

  const view = await findView();
  expect(tab(VIEW)).toHaveAttribute("aria-selected", "true");
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));
  expect(scene).toHaveBeenCalledWith("variante", "storey-ground", null);
  expect(accentOf(VIEW)).not.toBe("");
  expect(accentOf(VIEW)).not.toBeNull();
  expect(accentOf(VIEW)).not.toBe(accentOf("Grundriss Erdgeschoss · main"));
  // No checkout: main stays the current branch and its floor plan shows both walls.
  expect(switchBranch).not.toHaveBeenCalled();
  await expectCurrentBranch("main");
  fireEvent.click(tab("Grundriss Erdgeschoss · main"));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001", "wall-002"]);
});

test("each branch keeps the colour of its first view for the session, another branch gets the next one", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await createBranch("skizze");
  await expectCurrentBranch("skizze");
  await switchToBranch("main");
  await expectCurrentBranch("main");

  await branchMenu("variante", "View auf Branch öffnen");
  await findView();
  const variante = accentOf(VIEW);
  await branchMenu("skizze", "View auf Branch öffnen");
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss · skizze" });

  expect(accentOf("Grundriss Erdgeschoss · skizze")).not.toBe(variante);
  // Closed and opened again, the view on variante has its colour still, and only one tab.
  fireEvent.click(screen.getByRole("button", { name: `${VIEW} schließen` }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: VIEW })).toBeNull());
  await branchMenu("variante", "View auf Branch öffnen");
  await findView();
  expect(screen.getAllByRole("tab", { name: VIEW })).toHaveLength(1);
  expect(accentOf(VIEW)).toBe(variante);
});

test("every tab names the branch it shows, with its colour; a view can be fixed on the current branch too", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  // The floor plan and 3D show the current branch.
  await waitFor(() => expect(accentOf("Grundriss Erdgeschoss · main")).not.toBeNull());
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  await screen.findByRole("img", { name: "3D" });
  expect(accentOf("3D · main")).toBe(accentOf("Grundriss Erdgeschoss · main"));
  fireEvent.click(tab("Grundriss Erdgeschoss · main"));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });

  await branchMenu("main", "View auf Branch öffnen");

  // Fixed on main, the current branch: a tab of its own, like the floor plan of main.
  const fixed = screen.getAllByRole("tab", { name: "Grundriss Erdgeschoss · main" });
  expect(fixed).toHaveLength(2);
  expect(fixed[1]).toHaveAttribute("aria-selected", "true");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · main" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001", "wall-002"]));
  expect(screen.queryByRole("note")).toBeNull();
  expect(toolButton("Wand")).toBeEnabled();

  // After a switch the floor plan names the new current branch, the fixed view stays on main,
  // now only to look at.
  await switchToBranch("variante");
  await expectCurrentBranch("variante");
  await waitFor(() => expect(tab("Grundriss Erdgeschoss · variante")).toBeInTheDocument());
  expect(accentOf("Grundriss Erdgeschoss · variante")).not.toBe(
    accentOf("Grundriss Erdgeschoss · main"),
  );
  fireEvent.click(tab("Grundriss Erdgeschoss · main"));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss · main" });
  expect(await screen.findByRole("note")).toHaveTextContent("Nur lesbar: main");
});

test("the view on another branch is read only: the band names it, the tools are greyed out but Auswahl and Messen", async () => {
  const backend = twoWallsBackend();
  const deleteObjects = vi.spyOn(backend, "deleteObjects");
  await varianteHigherWithoutWall002(backend);
  deleteObjects.mockClear();
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await findView();
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));

  const band = screen.getByRole("note");
  expect(band).toHaveTextContent("Nur lesbar: variante");
  expect(within(band).getByRole("button", { name: "Zu variante wechseln" })).toBeEnabled();
  for (const name of ["Wand", "Decke", "Fenster", "Tür", "Treppe", "Markierungsbereich"] as const) {
    expect(toolButton(name)).toBeDisabled();
  }
  expect(toolButton("Auswahl")).toBeEnabled();
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  // The key of a tool that changes the project does nothing.
  fireEvent.keyDown(document.body, { key: "w" });
  expect(toolButton("Auswahl")).toHaveAttribute("aria-pressed", "true");
  // A selected wall is not deleted.
  clickAt(view, ON_WALL_001);
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]));
  fireEvent.keyDown(document.body, { key: "Delete" });
  expect(deleteObjects).not.toHaveBeenCalled();
  // Messen goes.
  fireEvent.click(toolButton("Messen"));
  expect(toolButton("Messen")).toHaveAttribute("aria-pressed", "true");
});

test("the infobox shows the values of the selected wall on the branch, only to look at", async () => {
  const backend = twoWallsBackend();
  const values = vi.spyOn(backend, "branchObjectParameters");
  await varianteHigherWithoutWall002(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await findView();
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));

  clickAt(view, ON_WALL_001);

  const height = await within(infobox()).findByRole("textbox", { name: "Höhe" });
  // On variante wall-001 is 3 m high, on main 2.8 m.
  expect(height).toHaveValue("3.00");
  expect(height).toHaveAttribute("readonly");
  expect(values).toHaveBeenCalledWith("variante", ["wall-001"]);
  for (const label of ["Konturstift", "Oberfläche"]) {
    expect(within(infobox()).getByRole("combobox", { name: label })).toBeDisabled();
  }
  expect(within(infobox()).getByRole("button", { name: "Bezugsseite weiterschalten" })).toBeDisabled();
});

test("*Suchen & Auswählen* selects in the view on another branch what it shows", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await findView();
  await waitFor(() => expect(viewportContent(view)?.objectIds).toEqual(["wall-001"]));
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });

  // „Typ ist Wand“: on variante only wall-001 is there.
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["wall-001"]));
  expect(within(search).getByRole("status")).toHaveTextContent("1 Treffer");
});

test("*Suchen & Auswählen* also finds an empty window on another branch, which has no mesh", async () => {
  const backend = windowAndSlabBackend();
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  const empty = [{ key: "windowKind", value: "empty" }];
  expect((await backend.changeObjectParameters(["window-001"], empty)).status).toBe("ok");
  expect((await backend.modelCommit("Leeres Fenster", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await findView();
  await waitFor(() => expect(viewportContent(view)?.objectIds).toContain("window-001"));
  const drawn = await backend.branchScene("variante", "storey-ground", null);
  const meshes = drawn.status === "ok" ? drawn.data.meshes : [];
  expect(meshes.map(({ entityId }) => entityId)).toEqual(["wall-001", "slab-001"]);
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  vi.spyOn(backend, "selectByCriteria").mockResolvedValue({ status: "ok", data: ["window-001"] });

  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));

  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["window-001"]));
  expect(within(search).getByRole("status")).toHaveTextContent("1 Treffer");
});

test("the infobox shows the values of a selected window or slab on the branch, only to look at", async () => {
  const backend = windowAndSlabBackend();
  const values = vi.spyOn(backend, "branchObjectParameters");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  await createBranch("variante");
  await expectCurrentBranch("variante");
  const width = [{ key: "width", value: 1.5 }];
  expect((await backend.changeObjectParameters(["window-001"], width)).status).toBe("ok");
  const thickness = [{ key: "thickness", value: 0.3 }];
  expect((await backend.changeObjectParameters(["slab-001"], thickness)).status).toBe("ok");
  expect((await backend.modelCommit("Breiter, dicker", "")).status).toBe("ok");
  await switchToBranch("main");
  await expectCurrentBranch("main");
  await branchMenu("variante", "View auf Branch öffnen");
  await findView();

  await selectInPanel("window-001");

  const shown = await within(infobox()).findByRole("textbox", { name: "Breite" });
  // On variante window-001 is 1.5 m wide, on main 1.2 m.
  await waitFor(() => expect(shown).toHaveValue("1.50"));
  expect(shown).toHaveAttribute("readonly");
  expect(values).toHaveBeenCalledWith("variante", ["window-001"]);

  await selectInPanel("slab-001");

  const slab = await within(infobox()).findByRole("textbox", { name: "Dicke" });
  await waitFor(() => expect(slab).toHaveValue("0.30"));
  expect(slab).toHaveAttribute("readonly");
  for (const label of ["Konturstift", "Oberfläche"]) {
    expect(within(infobox()).getByRole("combobox", { name: label })).toBeDisabled();
  }
});

test("„Zu variante wechseln“ switches like the list of branches and shows the floor plan of the Storey, now editable, beside the view that stays", async () => {
  const backend = twoWallsBackend();
  const switchBranch = vi.spyOn(backend, "switchBranch");
  await varianteHigherWithoutWall002(backend);
  switchBranch.mockClear();
  await branchMenu("variante", "View auf Branch öffnen");
  await findView();

  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));

  await expectCurrentBranch("variante");
  expect(switchBranch).toHaveBeenCalledWith("variante", null);
  // The view stays on its branch (#393); the floor plan of the current branch, now named
  // like it, is shown.
  const [floorPlanTab, viewTab] = screen.getAllByRole("tab", { name: VIEW });
  expect(viewTab).toBeInTheDocument();
  expect(floorPlanTab).toHaveAttribute("aria-selected", "true");
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(toolButton("Wand")).toBeEnabled();
});

test("„Zu variante wechseln“ asks about Working Changes first, like the list of branches", async () => {
  const backend = twoWallsBackend();
  await varianteHigherWithoutWall002(backend);
  await branchMenu("variante", "View auf Branch öffnen");
  await findView();
  expect((await backend.deleteObjects(["wall-002"])).status).toBe("ok");

  fireEvent.click(screen.getByRole("button", { name: "Zu variante wechseln" }));

  const dialog = await screen.findByRole("dialog", {
    name: "Du hast Änderungen, die nicht committet sind",
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Abbrechen" }));
  await expectCurrentBranch("main");
  expect(tab(VIEW)).toBeInTheDocument();
});

test("the infobox names an Assembly, a Surface and a Layer that are only on the branch", async () => {
  const backend = windowAndSlabBackend();
  await withVariante(backend, "Lehm", async () => {
    const create = (kind: CadAttributeKind, settings: ParameterSetting[]) => ({
      action: "create" as const,
      kind,
      settings,
    });
    const created = await backend.changeCadAttributes([
      create("layer", [
        { key: "name", value: "Lehmbau" },
        { key: "visible", value: true },
      ]),
      create("surface", [
        { key: "name", value: "Lehmputz" },
        { key: "color", value: "#b08a5a" },
      ]),
      create("assembly", [
        { key: "name", value: "Lehmwand" },
        {
          key: "layers",
          value: [
            [
              { key: "materialRef", value: "material-001" },
              { key: "thickness", value: 0.3 },
            ],
          ],
        },
      ]),
    ]);
    expect(created.status === "ok" && created.data.status).toBe("accepted");
    const attributes = await backend.cadAttributes();
    const idOf = (kind: CadAttributeKind, name: string) =>
      (attributes.status === "ok" ? attributes.data : [])
        .find((list) => list.kind === kind)
        ?.entries.find((entry) => entry.name === name)?.id ?? "";
    for (const [id, settings] of [
      [
        "wall-001",
        [
          { key: "assemblyRef", value: idOf("assembly", "Lehmwand") },
          { key: "surface", value: idOf("surface", "Lehmputz") },
        ],
      ],
      [
        "slab-001",
        [
          { key: "layerRef", value: idOf("layer", "Lehmbau") },
          { key: "surface", value: idOf("surface", "Lehmputz") },
        ],
      ],
    ] as const) {
      const set = await backend.changeObjectParameters([id], [...settings]);
      expect(set.status === "ok" && set.data.status).toBe("accepted");
    }
  });
  await branchMenu("variante", "View auf Branch öffnen");
  await findView();
  const expectShown = async (names: readonly (readonly [string, string])[]) => {
    for (const [label, name] of names) {
      await waitFor(() =>
        expect(within(infobox()).getByRole("combobox", { name: label })).toHaveDisplayValue(name),
      );
      expect(within(infobox()).getByRole("combobox", { name: label })).toBeDisabled();
    }
  };

  await selectInPanel("wall-001");
  await expectShown([
    ["Aufbau", "Lehmwand"],
    ["Oberfläche", "Lehmputz"],
  ]);

  await selectInPanel("slab-001");
  await expectShown([
    ["Layer", "Lehmbau"],
    ["Oberfläche", "Lehmputz"],
  ]);
});
