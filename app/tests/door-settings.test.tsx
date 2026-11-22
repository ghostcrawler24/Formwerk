import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { App } from "../src/App";
import type { SceneOpening } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton } from "./shellButtons";

// Die Tür im Detail (#336): die Gruppen Türblatt, Zarge und Aufschlag im Einstellungsdialog
// einer Tür, nur mit den passenden Feldern (Anteil des Gangflügels nur zweiflügelig, der
// Glasausschnitt nur bei diesem Blatt, die Zargentiefe nur bei der Blockzarge), und das lichte
// Maß einer zweiflügeligen Tür, das der Gangflügel hat.

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The middle of the view: the middle of wall-001 and of door-001. */
const CENTRE: Metres = { x: 2, y: 0 };

/** In the hole of door-001, beside the axis of the wall. */
const ON_DOOR: Metres = { x: 2, y: 0.05 };

/** door-001 of wall-001: 1.0 m wide round 2 m along it, 2.1 m high from the floor. */
const DOOR: SceneOpening = {
  entityId: "door-001",
  hostId: "wall-001",
  kind: "door",
  centerDistance: 2,
  width: 1,
  bottom: 0,
  top: 2.1,
  ends: [
    [1.5, 0],
    [2.5, 0],
  ],
  exteriorSide: null,
  hingeSide: "left",
  swingSide: "left",
  locked: false,
  aiAccess: "free",
};

/** The mock with Musterhaus: wall-001 from (0, 0) to (4, 0) with door-001 in its middle. */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  const scene = mockStoreyScene("storey-ground", [
    { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
  ]);
  project.scenes = [{ ...scene, openings: [DOOR] }];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-11-04T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** The settings of door-001 in Musterhaus, opened with a double click into its hole. */
async function doorSettings(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Tür");
  const point = clientPoint(plan, ON_DOOR, CENTRE);
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
  fireEvent.dblClick(plan, point);
  const dialog = await screen.findByRole("dialog", { name: "Einstellungen" });
  await within(dialog).findByRole("textbox", { name: "Breite (m)" });
  return dialog;
}

function choose(dialog: HTMLElement, name: string, value: string): void {
  fireEvent.change(within(dialog).getByRole("combobox", { name }), { target: { value } });
}

test("the settings of a door have the groups Türblatt, Zarge and Aufschlag with only the fields that fit", async () => {
  const dialog = await doorSettings(musterhausBackend());

  const legends = within(dialog)
    .getAllByRole("group")
    .map((group) => group.querySelector("legend")?.textContent);
  expect(legends).toEqual(expect.arrayContaining(["Türblatt", "Zarge", "Aufschlag"]));
  const leaf = within(dialog).getByRole("group", { name: "Türblatt" });
  expect(within(leaf).getByRole("combobox", { name: "Art der Tür" })).toHaveValue("single");
  expect(within(leaf).getByRole("combobox", { name: "Blattart" })).toHaveValue("plain");
  expect(within(leaf).getByRole("checkbox", { name: "Griff" })).toBeChecked();
  expect(within(leaf).getByRole("textbox", { name: "Bodenluft (m)" })).toHaveValue("0.01");
  expect(within(leaf).queryByRole("textbox", { name: /Anteil Gangflügel/ })).toBeNull();
  expect(within(leaf).queryByRole("textbox", { name: "Breite Ausschnitt (m)" })).toBeNull();
  const frame = within(dialog).getByRole("group", { name: "Zarge" });
  expect(within(frame).getByRole("textbox", { name: "Zargentiefe (m)" })).toBeVisible();
  const swing = within(dialog).getByRole("group", { name: "Aufschlag" });
  expect(within(swing).getByRole("combobox", { name: "Aufschlagbogen" })).toHaveValue("solid");

  choose(dialog, "Art der Tür", "double");
  choose(dialog, "Blattart", "glazedCutout");
  choose(dialog, "Zargenart", "wraparound");

  expect(within(leaf).getByRole("textbox", { name: /Anteil Gangflügel/ })).toHaveValue("0.5");
  expect(within(leaf).getByRole("textbox", { name: "Breite Ausschnitt (m)" })).toHaveValue("0.40");
  expect(within(frame).queryByRole("textbox", { name: "Zargentiefe (m)" })).toBeNull();
});

test("the clear width of a double door is that of its active leaf", async () => {
  const backend = musterhausBackend();
  const dialog = await doorSettings(backend);

  choose(dialog, "Art der Tür", "double");
  const share = within(dialog).getByRole("textbox", { name: /Anteil Gangflügel/ });
  fireEvent.change(share, { target: { value: "0.6" } });
  fireEvent.blur(share);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  const values = await backend.objectParameters(["door-001"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((setting) => setting.key === key)?.value : undefined;
  expect(value("doorKind")).toBe("double");
  // 0.88 m between the jambs, 60 % of it.
  expect(value("clearWidth")).toBe(0.528);
});

test("a panelled leaf shows its rows, columns, stile width and depth, and panels that do not fit are refused", async () => {
  // #444: the Blattart Kassetten with its fields, only while it is chosen.
  const backend = musterhausBackend();
  const dialog = await doorSettings(backend);
  const leaf = within(dialog).getByRole("group", { name: "Türblatt" });
  expect(within(leaf).queryByRole("textbox", { name: "Friesbreite (m)" })).toBeNull();

  choose(dialog, "Blattart", "panelled");

  expect(within(leaf).getByRole("combobox", { name: "Blattart" })).toHaveDisplayValue("Kassetten");
  expect(within(leaf).getByRole("textbox", { name: "Kassettenzeilen" })).toHaveValue("2");
  expect(within(leaf).getByRole("textbox", { name: "Kassettenspalten" })).toHaveValue("1");
  expect(within(leaf).getByRole("textbox", { name: "Friesbreite (m)" })).toHaveValue("0.12");
  expect(within(leaf).getByRole("textbox", { name: "Kassettentiefe (m)" })).toHaveValue("0.01");
  const columns = within(leaf).getByRole("textbox", { name: "Kassettenspalten" });
  fireEvent.change(columns, { target: { value: "2" } });
  fireEvent.blur(columns);
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  const values = await backend.objectParameters(["door-001"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((setting) => setting.key === key)?.value : undefined;
  expect(value("leaf.kind")).toBe("panelled");
  expect(value("leaf.panels.columns")).toBe(2);
  // 0.88 m between the jambs: five stiles of 0.2 m leave no panel.
  const refused = await backend.changeObjectParameters(["door-001"], [
    { key: "leaf.panels.columns", value: 4 },
    { key: "leaf.panels.stileWidth", value: 0.2 },
  ]);
  expect(refused.status === "ok" && refused.data.status).toBe("blocked");
  expect(refused.status === "ok" && refused.data.report.map(({ code }) => code)).toEqual(["panelsDoNotFit"]);
});

test("the kind of door Schiebetür shows its direction, its overlap and its kind and takes the fields of a hinged door away (#442)", async () => {
  const backend = musterhausBackend();
  const dialog = await doorSettings(backend);
  const swing = within(dialog).getByRole("group", { name: "Aufschlag" });
  expect(within(swing).getByRole("combobox", { name: "Bandseite" })).toBeVisible();
  expect(within(dialog).queryByRole("combobox", { name: "Schieberichtung" })).toBeNull();
  expect(within(dialog).queryByRole("textbox", { name: "Überdeckung (m)" })).toBeNull();

  choose(dialog, "Art der Tür", "sliding");

  expect(within(dialog).getByRole("combobox", { name: "Laufart" })).toHaveValue("surface");
  expect(within(swing).getByRole("combobox", { name: "Schieberichtung" })).toHaveValue("left");
  expect(within(dialog).getByRole("textbox", { name: "Überdeckung (m)" })).toHaveValue("0.05");
  // The wall side stays, what belongs to a swing goes.
  expect(within(swing).getByRole("combobox", { name: "Aufschlagseite" })).toBeVisible();
  expect(within(swing).queryByRole("combobox", { name: "Bandseite" })).toBeNull();
  expect(within(swing).queryByText("Drehrichtung")).toBeNull();
  expect(within(swing).queryByRole("combobox", { name: "Aufschlagbogen" })).toBeNull();
  expect(within(swing).queryByRole("textbox", { name: "Öffnungswinkel (°)" })).toBeNull();

  choose(dialog, "Schieberichtung", "right");
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const values = await backend.objectParameters(["door-001"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((setting) => setting.key === key)?.value : undefined;
  expect(value("doorKind")).toBe("sliding");
  expect(value("slideTo")).toBe("right");
});

test("a sliding door runs into the wall with the kind of running In die Wand (#443)", async () => {
  const backend = musterhausBackend();
  const dialog = await doorSettings(backend);
  const swing = within(dialog).getByRole("group", { name: "Aufschlag" });
  expect(within(swing).getByRole("combobox", { name: "Aufschlagseite" })).toBeVisible();

  choose(dialog, "Art der Tür", "sliding");
  const kind = within(dialog).getByRole("combobox", { name: "Laufart" });
  expect(within(kind).getByRole("option", { name: "In die Wand" })).toBeInTheDocument();
  choose(dialog, "Laufart", "pocket");
  // Into the wall the door opens to neither side of it: no swing side (Review M5.1).
  expect(within(swing).queryByRole("combobox", { name: "Aufschlagseite" })).toBeNull();
  expect(within(swing).getByRole("combobox", { name: "Schieberichtung" })).toBeVisible();
  fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const values = await backend.objectParameters(["door-001"]);
  const value = (key: string) =>
    values.status === "ok" ? values.data.find((setting) => setting.key === key)?.value : undefined;
  expect(value("slidingKind")).toBe("pocket");
  // Like the kernel, the swing side does not apply to it.
  const refused = await backend.changeObjectParameters(["door-001"], [{ key: "swingSide", value: "right" }]);
  expect(refused.status === "error" && refused.error.message).toMatch(/swingSide does not apply/);
});
