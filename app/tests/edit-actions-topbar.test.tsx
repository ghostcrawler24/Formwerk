import { screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { EDIT_ACTIONS } from "../src/workspace/EditActions";
import { openFloorPlan } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Edit Actions in der Topbar (#250): die Edit Actions mit eigener Aktion stehen unter den
 * Befehlen der Topbar in derselben Reihenfolge wie vor der Liste der Edit Actions, auch wenn
 * die Liste (Pet Palette, Kontextmenü) eine andere Reihenfolge hat.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

test("the actions of the Edit Actions stand in the topbar in their old order", async () => {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
  await openFloorPlan(backend);
  await findToolButton("Wand");

  const names = EDIT_ACTIONS.map((action) => action.name);
  const commands = [...screen.getByRole("banner").querySelectorAll(".shell-commands button")]
    .map((button) => button.getAttribute("aria-label") ?? "")
    .filter((name) => names.includes(name));
  expect(commands).toEqual([
    "Teilen",
    "Anpassen",
    "Löschen",
    "Schnittpunkt",
    "Auf Geschoss",
    "Bezugsseite",
    "In Block aufnehmen",
    "Aus Block lösen",
    "Detail fördern",
    "Detail zurücknehmen",
  ]);
});
