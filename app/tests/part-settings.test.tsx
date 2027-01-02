import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { ParameterSetting, SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { branchMenu, selectInPanel, withVariante } from "./branchSupport";
import { openThreeD } from "./compareSupport";
import { openFloorPlan } from "./planSupport";
import { findToolButton, showOtherPanels } from "./shellButtons";

/*
 * Infobox und Einstellungsdialog für ein gefördertes Detail (#648): nur die Felder des eigenen
 * Details, dieselben Werte wie am Fenster, der Host mit „Host auswählen“, Werte aus dem Typ,
 * Mehrfachauswahl und die Ansicht eines anderen Branch.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";
const HOST = "Host auswählen";

/** An opening 1.2 m wide round `centre` along wall-001. */
function openingAt(
  entityId: string,
  centre: number,
  kind: SceneOpening["kind"] = "window",
): SceneOpening {
  return {
    entityId,
    hostId: "wall-001",
    kind,
    centerDistance: centre,
    width: 1.2,
    bottom: kind === "door" ? 0 : 0.9,
    top: 2.3,
    ends: [
      [centre - 0.6, 0],
      [centre + 0.6, 0],
    ],
    exteriorSide: kind === "door" ? null : "left",
    ...(kind === "door" ? { hingeSide: "left", swingSide: "left" } : {}),
    locked: false,
    aiAccess: "free",
  };
}

const part = (id: string, hostId: string, detail: string) => ({
  id,
  objectType: "part",
  hostId,
  detail,
});

/**
 * Musterhaus with window-001, window-002 and door-001 in wall-001 and their promoted details:
 * the frames part-001 and part-002, the glazing part-003 of window-001 and the leaf part-004.
 * The Window Type F01 has a frame 9 cm deep.
 */
function musterhaus(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 8, y: 0 } },
  ]);
  project.scenes = [
    {
      ...scene,
      openings: [
        openingAt("window-001", 3),
        openingAt("window-002", 5),
        openingAt("door-001", 7, "door"),
      ],
    },
  ];
  const storeyId = "storey-ground";
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-12-30T09:30:00Z" }],
    attributes: {
      windowType: [
        { id: "window-type-001", values: { code: "F01", name: "Holz-Metall", "frame.depth": 0.09 } },
      ],
    },
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId },
          { id: "window-001", objectType: "window", hostId: "wall-001", storeyId },
          { id: "window-002", objectType: "window", hostId: "wall-001", storeyId },
          { id: "door-001", objectType: "door", hostId: "wall-001", storeyId },
          part("part-001", "window-001", "frame"),
          part("part-002", "window-002", "frame"),
          part("part-003", "window-001", "glazing"),
          part("part-004", "door-001", "leaf"),
          { id: "freeform-001", objectType: "freeform", storeyId },
        ],
      },
    },
  });
}

async function opened(backend: MockBackendClient): Promise<HTMLElement> {
  const plan = await openFloorPlan(backend);
  await findToolButton("Wand");
  return plan;
}

const infobox = () => within(screen.getByRole("banner")).getByRole("group", { name: "Infobox" });

/** The labels of the fields of the infobox that can be typed into or chosen from. */
const fields = () =>
  [...infobox().querySelectorAll("input, select")].map((field) =>
    field.getAttribute("aria-label"),
  );

/** Selects exactly `ids`, by *Suchen & Auswählen*, whose answer they are. */
async function selectAll(backend: MockBackendClient, ids: string[]): Promise<void> {
  await showOtherPanels();
  const search = screen.getByRole("region", { name: "Suchen & Auswählen" });
  const answer = vi.spyOn(backend, "selectByCriteria").mockResolvedValue({ status: "ok", data: ids });
  fireEvent.click(within(search).getByRole("button", { name: "Auswählen" }));
  await waitFor(() =>
    expect(document.querySelector(".statusbar-hint")).toHaveTextContent(
      `${ids.length} Bauteile ausgewählt`,
    ),
  );
  answer.mockRestore();
}

/** Strg+T with the selection as it is. */
async function openDialog(): Promise<HTMLElement> {
  fireEvent.keyDown(document.body, { key: "t", ctrlKey: true });
  return screen.findByRole("dialog", { name: "Einstellungen" });
}

const groups = (dialog: HTMLElement) =>
  [...dialog.querySelectorAll("fieldset > legend")].map(({ textContent }) => textContent);

async function change(backend: MockBackendClient, ids: string[], settings: ParameterSetting[]) {
  expect(await backend.changeObjectParameters(ids, settings)).toMatchObject({
    status: "ok",
    data: { status: "accepted" },
  });
}

/** The value `key` of `id` as the backend has it now. */
async function valueOf(backend: MockBackendClient, id: string, key: string) {
  const values = await backend.objectParameters([id]);
  return values.status === "ok" ? values.data.find((value) => value.key === key)?.value : undefined;
}

function type(field: HTMLElement, text: string): void {
  fireEvent.change(field, { target: { value: text } });
  fireEvent.keyDown(field, { key: "Enter" });
}

test("the infobox of a promoted frame has the fields of the frame alone; a change is one of its window too", async () => {
  const backend = musterhaus();
  await opened(backend);
  await selectInPanel("part-001");

  const depth = await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" });
  expect(infobox()).toHaveTextContent("DetailRahmen");
  expect(fields()).toEqual(["Ansichtsbreiten", "Ansichtsbreite", "Rahmentiefe", "Baustoff Rahmen"]);

  type(depth, "0.12");
  await waitFor(async () => expect(await valueOf(backend, "window-001", "frame.depth")).toBe(0.12));
  expect(await valueOf(backend, "window-002", "frame.depth")).not.toBe(0.12);

  // The conditions of the window: with a width per side the coupled one is gone.
  fireEvent.change(within(infobox()).getByRole("combobox", { name: "Ansichtsbreiten" }), {
    target: { value: "perSide" },
  });
  await within(infobox()).findByRole("textbox", { name: "Ansichtsbreite links" });
  expect(within(infobox()).queryByRole("textbox", { name: "Ansichtsbreite" })).toBeNull();
});

test("the infobox of a detail whose values the core could not give shows them after the next state", async () => {
  const backend = musterhaus();
  await opened(backend);
  const values = vi.spyOn(backend, "objectParameters");
  values.mockResolvedValue({ status: "error", error: { message: "Das ging nicht." } });
  await selectInPanel("part-001");
  await waitFor(() => expect(values).toHaveBeenCalledWith(["part-001"]));
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));
  expect(within(infobox()).queryByRole("textbox", { name: "Rahmentiefe" })).toBeNull();
  values.mockRestore();

  // A note changes no component; only the failed question is asked again.
  const noted = backend.createNote("Fenstermaße", "prüfen");
  vi.spyOn(backend, "undo").mockImplementationOnce(() => noted);
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });

  expect(
    await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" }),
  ).toBeInTheDocument();
});

test("the infobox of a detail follows every change of its window, also „Rückgängig“ and „Wiederholen“", async () => {
  const backend = musterhaus();
  await opened(backend);
  await selectInPanel("part-001");
  const shown = () => within(infobox()).queryByRole<HTMLInputElement>("textbox", { name: "Rahmentiefe" })?.value;
  await waitFor(() => expect(shown()).toBeDefined());
  const before = shown();

  type(within(infobox()).getByRole("textbox", { name: "Rahmentiefe" }), "0.12");
  await waitFor(async () => expect(await valueOf(backend, "window-001", "frame.depth")).toBe(0.12));
  await waitFor(() => expect(shown()).toBe("0.12"));

  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(shown()).toBe(before));
  fireEvent.keyDown(document.body, { key: "Z", ctrlKey: true, shiftKey: true });
  await waitFor(() => expect(shown()).toBe("0.12"));
});

test.each(["part-001", "window-001"])("after Enter the field of %s keeps what was typed until the new values are there, without the old one in between (#652)", async (id) => {
  const backend = musterhaus();
  await opened(backend);
  await selectInPanel(id);
  const depth = await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" });
  // The values come late, as from the core.
  let answer = () => {};
  const late = new Promise<void>((resolve) => {
    answer = resolve;
  });
  const values = backend.objectParameters.bind(backend);
  vi.spyOn(backend, "objectParameters").mockImplementation(async (ids) => {
    await late;
    return values(ids);
  });
  const change = vi.spyOn(backend, "changeObjectParameters");

  type(depth, "0.12");
  await waitFor(() => expect(change).toHaveBeenCalled());
  await act(async () => {
    await change.mock.results[0]!.value;
    await new Promise((resolve) => setTimeout(resolve, 50));
  });
  expect(depth).toHaveValue("0.12");

  await act(async () => answer());
  await waitFor(() =>
    expect(within(infobox()).getByRole("textbox", { name: "Rahmentiefe" })).toHaveValue("0.12"),
  );
});

test("the infobox of the window shows and changes the same values", async () => {
  const backend = musterhaus();
  await opened(backend);
  await selectInPanel("part-001");
  type(await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" }), "0.12");
  await waitFor(async () => expect(await valueOf(backend, "part-001", "frame.depth")).toBe(0.12));

  fireEvent.click(within(infobox()).getByRole("button", { name: HOST }));
  // The window has its width, the frame has not.
  await within(infobox()).findByRole("textbox", { name: "Breite" });
  const depth = within(infobox()).getByRole("textbox", { name: "Rahmentiefe" });
  expect(depth).toHaveValue("0.12");
  type(depth, "0.1");
  await waitFor(async () => expect(await valueOf(backend, "part-001", "frame.depth")).toBe(0.1));

  await selectInPanel("part-001");
  await waitFor(() =>
    expect(within(infobox()).queryByRole("textbox", { name: "Breite" })).toBeNull(),
  );
  expect(await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" })).toHaveValue("0.10");
});

test("„Host auswählen“ in the infobox selects the door of a leaf", async () => {
  const plan = await opened(musterhaus());
  await selectInPanel("part-004");

  await within(infobox()).findByRole("textbox", { name: "Blattdicke" });
  expect(infobox()).toHaveTextContent("DetailTürblatt");
  const host = within(infobox()).getByRole("group", { name: "Host door-001" });
  fireEvent.click(within(host).getByRole("button", { name: HOST }));

  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["door-001"]));
});

test("the infobox tells the values of the type from its own, which it gives back to the type or resets", async () => {
  const backend = musterhaus();
  await opened(backend);
  await change(backend, ["window-001"], [{ key: "typeRef", value: "window-type-001" }]);
  await change(backend, ["part-001"], [{ key: "frame.width", value: 0.08 }]);
  await selectInPanel("part-001");

  const depth = await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" });
  expect(depth).toHaveValue("0.09");
  expect(depth).toHaveAccessibleDescription("Aus dem Typ F01 Holz-Metall von window-001");
  expect(infobox()).toHaveTextContent("TypF01 Holz-Metall");
  expect(within(infobox()).queryByRole("group", { name: /Rahmentiefe.*überschrieben/ })).toBeNull();
  // Its own width overrides what a frame of the type has.
  expect(
    within(infobox()).getByRole("group", { name: "Ansichtsbreite: überschrieben" }),
  ).toBeVisible();

  type(depth, "0.12");
  const own = await within(infobox()).findByRole("group", { name: "Rahmentiefe: überschrieben" });
  expect(within(own).getByRole("textbox")).not.toHaveAccessibleDescription();
  expect(within(own).getByRole("button", { name: "In Typ übernehmen" })).toBeEnabled();
  fireEvent.click(within(own).getByRole("button", { name: "Auf Typ zurücksetzen" }));

  await waitFor(() =>
    expect(
      within(infobox()).queryByRole("group", { name: /Rahmentiefe.*überschrieben/ }),
    ).toBeNull(),
  );
  expect(within(infobox()).getByRole("textbox", { name: "Rahmentiefe" })).toHaveValue("0.09");
  expect(await valueOf(backend, "window-001", "frame.depth")).toBe(0.09);
});

test("3D shows the infobox of a promoted detail too", async () => {
  await opened(musterhaus());
  const view = await openThreeD();
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toContain("window-001"));
  await selectInPanel("part-003");

  await within(infobox()).findByRole("textbox", { name: "Glasdicke" });
  fireEvent.click(within(infobox()).getByRole("button", { name: HOST }));
  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toContain("window-001"));
  expect(within(infobox()).queryByRole("textbox", { name: "Glasdicke" })).toBeNull();
});

test("the settings dialog of a promoted detail has its fields alone, marks and resets what overrides the type, and selects the host", async () => {
  const backend = musterhaus();
  const plan = await opened(backend);
  await change(backend, ["window-001"], [{ key: "typeRef", value: "window-type-001" }]);
  await change(backend, ["part-001"], [{ key: "frame.depth", value: 0.12 }]);
  await selectInPanel("part-001");
  const dialog = await openDialog();

  const depth = await within(dialog).findByRole("textbox", { name: "Rahmentiefe (m)" });
  expect(depth).toHaveValue("0.12");
  expect(groups(dialog)).toEqual(["Rahmen", "Allgemein"]);
  expect(within(dialog).getByRole("combobox", { name: "Detail" })).toHaveDisplayValue("Rahmen");
  expect(within(dialog).getByRole("combobox", { name: "Detail" })).toBeDisabled();
  expect(dialog).toHaveTextContent("Typ: F01 Holz-Metall");
  const own = within(dialog).getByRole("group", { name: "Rahmentiefe (m): überschrieben" });
  fireEvent.click(within(own).getByRole("button", { name: "Auf Typ zurücksetzen" }));
  await waitFor(() =>
    expect(within(dialog).getByRole("textbox", { name: "Rahmentiefe (m)" })).toHaveValue("0.09"),
  );

  fireEvent.click(within(dialog).getByRole("button", { name: HOST }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(viewportContent(plan)?.highlightedIds).toEqual(["window-001"]));
});

test("the dialog changes the frames of several windows at once", async () => {
  const backend = musterhaus();
  await opened(backend);
  await change(backend, ["part-001"], [{ key: "frame.depth", value: 0.12 }]);
  await selectAll(backend, ["part-001", "part-002"]);
  const dialog = await openDialog();

  const depth = await within(dialog).findByRole("textbox", { name: "Rahmentiefe (m)" });
  expect(depth).toHaveAttribute("placeholder", "verschieden");
  expect(groups(dialog)).toEqual(["Rahmen", "Allgemein"]);
  // They have no one host.
  expect(within(dialog).queryByRole("button", { name: HOST })).toBeNull();
  fireEvent.change(depth, { target: { value: "0.1" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(await valueOf(backend, "window-001", "frame.depth")).toBe(0.1);
  expect(await valueOf(backend, "window-002", "frame.depth")).toBe(0.1);
});

test("of different components the dialog has what they share with the detail", async () => {
  const backend = musterhaus();
  await opened(backend);

  // Two details of one window: only the description.
  await selectAll(backend, ["part-001", "part-003"]);
  let dialog = await openDialog();
  const description = await within(dialog).findByRole("textbox", { name: "Beschreibung" });
  expect(groups(dialog)).toEqual(["Allgemein"]);
  fireEvent.change(description, { target: { value: "Eiche" } });
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(await valueOf(backend, "part-001", "description")).toBe("Eiche");
  expect(await valueOf(backend, "part-003", "description")).toBe("Eiche");

  // A frame and another window: the frame, whichever comes first.
  await selectAll(backend, ["window-002", "part-001"]);
  dialog = await openDialog();
  fireEvent.change(await within(dialog).findByRole("textbox", { name: "Rahmentiefe (m)" }), {
    target: { value: "0.11" },
  });
  expect(groups(dialog)).toEqual(["Rahmen", "Allgemein"]);
  expect(within(dialog).queryByRole("combobox", { name: "Detail" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(await valueOf(backend, "part-001", "frame.depth")).toBe(0.11);
  expect(await valueOf(backend, "window-002", "frame.depth")).toBe(0.11);

  // A Freiform still has no settings.
  await selectAll(backend, ["part-001", "freeform-001"]);
  dialog = await openDialog();
  expect(await within(dialog).findByRole("alert")).toHaveTextContent(
    "„freeform-001“ hat keine Einstellungen.",
  );
});

test("on another branch infobox and dialog show the values there, only to look at", async () => {
  const backend = musterhaus();
  await withVariante(backend, "Tieferer Rahmen", async () => {
    await change(backend, ["part-001"], [{ key: "frame.depth", value: 0.12 }]);
  });
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "Grundriss Erdgeschoss · variante" });
  await waitFor(() => expect(viewportContent(view)?.objectIds).toContain("window-001"));
  await selectInPanel("part-001");

  const depth = await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" });
  expect(depth).toHaveValue("0.12");
  expect(depth).toHaveAttribute("readonly");
  expect(within(infobox()).getByRole("combobox", { name: "Ansichtsbreiten" })).toBeDisabled();

  const dialog = await openDialog();
  const shown = await within(dialog).findByRole("textbox", { name: "Rahmentiefe (m)" });
  expect(shown).toHaveValue("0.12");
  expect(shown).toHaveAttribute("readonly");
  expect(within(dialog).getByRole("note")).toHaveTextContent("Nur lesbar: variante");
  expect(within(dialog).queryByRole("button", { name: "OK" })).toBeNull();

  fireEvent.click(within(dialog).getByRole("button", { name: HOST }));
  await waitFor(() => expect(viewportContent(view)?.highlightedIds).toEqual(["window-001"]));
  expect(await valueOf(backend, "part-001", "frame.depth")).not.toBe(0.12);
});

test("in 3D on another branch a click on the glass shows the values there, only to look at", async () => {
  const backend = musterhaus();
  await withVariante(backend, "Dickeres Glas", async () => {
    await change(backend, ["part-003"], [{ key: "glazing.thickness", value: 0.05 }]);
  });
  await openThreeD();
  await branchMenu("variante", "View auf Branch öffnen");
  const view = await screen.findByRole("img", { name: "3D · variante" });
  await waitFor(() => expect(modelViewportContent(view)?.objectIds).toContain("window-001"));
  // Where the glass is depends on the camera: the first point of a grid that hits it.
  const hint = () => document.querySelector(".statusbar-hint")?.textContent;
  for (let at = 0; at < 1200 && hint() !== "part-003"; at += 1) {
    fireEvent.click(view, { button: 0, clientX: (at % 40) * 20, clientY: Math.floor(at / 40) * 20 });
  }
  expect(hint()).toBe("part-003");

  const thickness = await within(infobox()).findByRole("textbox", { name: "Glasdicke" });
  expect(thickness).toHaveValue("0.05");
  expect(thickness).toHaveAttribute("readonly");
  fireEvent.click(within(infobox()).getByRole("button", { name: HOST }));
  await waitFor(() => expect(modelViewportContent(view)?.highlightedIds).toContain("window-001"));
  expect(within(infobox()).queryByRole("textbox", { name: "Glasdicke" })).toBeNull();
});

test("the infobox of a detail breaks into rows instead of scrolling sideways", async () => {
  await opened(musterhaus());
  await selectInPanel("part-001");
  await within(infobox()).findByRole("textbox", { name: "Rahmentiefe" });
  expect(infobox()).toHaveClass("infobox-rows");

  await selectInPanel("window-001");
  await within(infobox()).findByRole("textbox", { name: "Breite" });
  expect(infobox()).not.toHaveClass("infobox-rows");
});
