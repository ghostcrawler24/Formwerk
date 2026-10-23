import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { ProjectState } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { previewContent } from "../src/preview";
import { findToolButton } from "./shellButtons";

/*
 * Panel *Oberflächen-Katalog* (#189): die mitgelieferten Oberflächen mit Suche und Vorschau;
 * „Übernehmen“ legt die gewählte als neuen Eintrag an, im Undo-Schritt „Oberfläche
 * übernehmen“, und danach steht sie in den Auswahllisten.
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

function musterhaus(): ProjectState {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return project;
}

function musterhausBackend(): MockBackendClient {
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: musterhaus() } },
  });
}

async function openPlan(backend: MockBackendClient): Promise<void> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
}

function banner(): HTMLElement {
  return screen.getByRole("banner");
}

/** The panel „Oberflächen-Katalog“ once its surfaces are listed. */
async function catalogue(): Promise<HTMLElement> {
  const panel = screen.getByRole("region", { name: "Oberflächen-Katalog" });
  await within(panel).findByRole("option", { name: "Sichtbeton glatt" });
  return panel;
}

test("the panel Oberflächen-Katalog stands on the right, its command in the menu Attribute shows it, and it previews each surface as a sphere", async () => {
  await openPlan(musterhausBackend());
  const right = screen.getByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("heading", { name: "Oberflächen-Katalog" })).toBeInTheDocument();
  fireEvent.click(within(banner()).getByRole("button", { name: "Rechtes Panel" }));
  expect(screen.queryByRole("complementary", { name: "Rechtes Panel" })).toBeNull();

  fireEvent.click(within(banner()).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Oberflächen-Katalog" }));

  await screen.findByRole("complementary", { name: "Rechtes Panel" });
  const panel = await catalogue();
  const listed = within(panel)
    .getAllByRole("option")
    .map((option) => [option.textContent, previewContent(option)]);
  expect(listed).toEqual([
    [
      "Sichtbeton glatt",
      { kind: "surface", surfaceId: "", color: "#b4b4b0", texture: "builtin:beton" },
    ],
    [
      "Lochblech verzinkt",
      { kind: "surface", surfaceId: "", color: "#b8bcc0", texture: "builtin:lochblech" },
    ],
    ["Glas klar", { kind: "surface", surfaceId: "", color: "#dfeff2", texture: null }],
  ]);
});

test("the search narrows the catalogue; „Übernehmen“ creates the chosen surface as „Oberfläche übernehmen“, and then the lists offer it", async () => {
  const backend = musterhausBackend();
  const change = vi.spyOn(backend, "changeCadAttributes");
  await openPlan(backend);
  const panel = await catalogue();
  const take = within(panel).getByRole("button", { name: "Übernehmen" });
  expect(take).toBeDisabled();

  fireEvent.change(within(panel).getByRole("searchbox", { name: "Katalog durchsuchen" }), {
    target: { value: "loch" },
  });

  expect(within(panel).getAllByRole("option").map((option) => option.textContent)).toEqual([
    "Lochblech verzinkt",
  ]);
  fireEvent.click(within(panel).getByRole("option", { name: "Lochblech verzinkt" }));
  expect(within(panel).getByRole("option", { name: "Lochblech verzinkt" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  fireEvent.click(take);

  await waitFor(() =>
    expect(within(banner()).getByRole("button", { name: "Rückgängig" })).toHaveAttribute(
      "title",
      "Rückgängig: Oberfläche übernehmen (Strg+Z)",
    ),
  );
  expect(change).toHaveBeenCalledExactlyOnceWith(
    [
      {
        action: "create",
        kind: "surface",
        settings: expect.arrayContaining([
          { key: "name", value: "Lochblech verzinkt" },
          { key: "texture", value: "builtin:lochblech" },
          { key: "textureAlpha", value: true },
        ]),
      },
    ],
    "Oberfläche übernehmen",
  );

  fireEvent.click(within(banner()).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Oberflächen" }));
  const editor = await screen.findByRole("dialog", { name: "Oberflächen" });
  expect(
    await within(within(editor).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
      name: "Lochblech verzinkt",
    }),
  ).toBeInTheDocument();
});

test("the Surface editor reaches the catalogue: „Katalog“ closes it and shows the panel", async () => {
  await openPlan(musterhausBackend());
  fireEvent.click(within(banner()).getByRole("button", { name: "Rechtes Panel" }));
  fireEvent.click(within(banner()).getByRole("button", { name: "Attribute" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Oberflächen" }));
  const editor = await screen.findByRole("dialog", { name: "Oberflächen" });
  await within(within(editor).getByRole("listbox", { name: "Einträge" })).findByRole("option", {
    name: "Beton",
  });
  // „Neu“ starts a plain new surface, without a menu of the catalogue.
  expect(within(editor).getByRole("button", { name: "Neu" })).not.toHaveAttribute(
    "aria-haspopup",
  );

  fireEvent.click(within(editor).getByRole("button", { name: "Katalog" }));

  expect(screen.queryByRole("dialog", { name: "Oberflächen" })).toBeNull();
  const right = await screen.findByRole("complementary", { name: "Rechtes Panel" });
  expect(within(right).getByRole("region", { name: "Oberflächen-Katalog" })).toBeInTheDocument();
});
