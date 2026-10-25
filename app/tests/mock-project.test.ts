import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ProjectState,
  Result,
} from "../src/backend/BackendClient";
import { mockProject, mockStoreyScene, type MockFolder } from "../src/backend/MockBackendClient";
import {
  MockProject,
  blockedBy,
  changedTo,
  invalid,
  noChange,
  type MockChange,
} from "../src/backend/mock/MockProject";

/*
 * Das Projekt-Modul des Mocks (#256): Zustand, Undo und Change Entries des offenen Projekts,
 * mit derselben Schnittstelle wie das Anwenden im Orchestrator: eine Änderung mit dem Namen
 * ihres Undo-Schritts und dem Grund, wenn sie nicht ausgeführt wird, ergibt ein `ChangeResult`.
 */

const FOLDER = "C:/Projekte/Musterhaus";

/** The disk of the mock with the project „Musterhaus“ in {@link FOLDER}, without walls. */
function disk(): Map<string, MockFolder> {
  return new Map([[FOLDER, { project: mockProject(FOLDER, "Musterhaus") }]]);
}

/** A change that puts the wall `wall-001` from (0, 0) to (4, 0) on the ground floor. */
const ADD_WALL: MockChange = (state) =>
  changedTo(
    {
      ...state,
      project: {
        ...state.project,
        scenes: [
          mockStoreyScene("storey-ground", [
            { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
          ]),
        ],
      },
    },
    { numbers: { wall: 1 } },
  );

function accepted(result: Result<ChangeResult, ErrorMessage>): ChangeResult {
  expect(result.status).toBe("ok");
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

const wallIds = (state: ProjectState) =>
  state.scenes.flatMap((scene) => scene.walls.map((wall) => wall.entityId));

test("an applied change is an Undo Step with its Change Entries, written to its folder", () => {
  const folders = disk();
  const project = new MockProject(FOLDER, folders);

  const result = accepted(project.apply(ADD_WALL, "Wand anlegen", "Die Wand wurde nicht angelegt"));

  expect(result.status).toBe("accepted");
  expect(result.entries).toEqual([
    { entityId: "wall-001", operation: "created", recordPath: "objects/wall-001/object.json" },
  ]);
  expect(result.state.undo).toBe("Wand anlegen");
  expect(result.state.redo).toBeNull();
  expect(wallIds(result.state)).toEqual(["wall-001"]);
  const written = folders.get(FOLDER);
  expect(written !== undefined && "project" in written && written.workingChanges).toBe(true);
  expect(written !== undefined && "project" in written && wallIds(written.project)).toEqual([
    "wall-001",
  ]);
});

test("a blocked change names why it was not done and changes nothing", () => {
  const project = new MockProject(FOLDER, disk());
  const error = {
    severity: "error" as const,
    entityId: "wall-001",
    recordPath: "objects/wall-001/object.json",
    message: "wall wall-001 placement.axis must have a length greater than zero in plan",
  };

  const result = accepted(
    project.apply(() => blockedBy([error]), "Wand anlegen", "Die Wand wurde nicht angelegt"),
  );

  expect(result.status).toBe("blocked");
  expect(result.message).toBe(
    "Die Wand wurde nicht angelegt: wall wall-001 placement.axis must have a length greater than zero in plan.",
  );
  expect(result.report).toEqual([error]);
  expect(result.entries).toEqual([]);
  expect(result.state.undo).toBeNull();
  expect(project.undo()).toEqual({
    status: "error",
    error: { message: "Es gibt nichts rückgängig zu machen." },
  });
});

test("an invalid change is an error, and one that changes nothing is no Undo Step", () => {
  const project = new MockProject(FOLDER, disk());

  const unknown = () => invalid("invalid change: wall-009 is no wall");
  expect(project.apply(unknown, "Löschen", "")).toEqual({
    status: "error",
    error: { message: "invalid change: wall-009 is no wall" },
  });
  const unchanged = accepted(project.apply(() => noChange("Nichts zu tun."), "Verschieben", ""));
  expect(unchanged.status).toBe("accepted");
  expect(unchanged.notice).toBe("Nichts zu tun.");
  expect(unchanged.entries).toEqual([]);
  expect(unchanged.state.undo).toBeNull();
});

test("Rückgängig and Wiederholen go back and forth with the Change Entries of that way", () => {
  const project = new MockProject(FOLDER, disk());
  accepted(project.apply(ADD_WALL, "Wand anlegen", "Die Wand wurde nicht angelegt"));

  const undone = accepted(project.undo());
  expect(undone.entries).toEqual([
    { entityId: "wall-001", operation: "deleted", recordPath: "objects/wall-001/object.json" },
  ]);
  expect(wallIds(undone.state)).toEqual([]);
  expect(undone.state.undo).toBeNull();
  expect(undone.state.redo).toBe("Wand anlegen");

  const redone = accepted(project.redo());
  expect(redone.entries).toEqual([
    { entityId: "wall-001", operation: "created", recordPath: "objects/wall-001/object.json" },
  ]);
  expect(wallIds(redone.state)).toEqual(["wall-001"]);
  expect(redone.state.redo).toBeNull();
  expect(project.redo()).toEqual({
    status: "error",
    error: { message: "Es gibt nichts zu wiederholen." },
  });
});

test("Rückgängig restores the whole state of the project, but gives out no ID again", () => {
  const project = new MockProject(FOLDER, disk());
  const renameLayer: MockChange = (state) =>
    changedTo({
      ...state,
      attributes: {
        ...state.attributes,
        layer: [{ id: "layer-001", values: { name: "Tragwerk", visible: true } }],
      },
    });
  accepted(project.apply(ADD_WALL, "Wand anlegen", "Die Wand wurde nicht angelegt"));
  const renamed = accepted(project.apply(renameLayer, "Attribute ändern", ""));
  expect(renamed.entries).toEqual([
    { entityId: "layer-001", operation: "updated", recordPath: "cad/layers.json" },
  ]);

  accepted(project.undo());
  expect(project.state.attributes.layer[0].values.name).toBe("Wand");
  accepted(project.undo());
  expect(project.numbers.wall).toBe(1);
  expect(accepted(project.redo()).state.undoSteps).toEqual(["Wand anlegen"]);
});

test("a new change after Rückgängig empties Wiederholen", () => {
  const project = new MockProject(FOLDER, disk());
  accepted(project.apply(ADD_WALL, "Wand anlegen", "Die Wand wurde nicht angelegt"));
  accepted(project.undo());

  const again = accepted(project.apply(ADD_WALL, "Wand anlegen", "Die Wand wurde nicht angelegt"));

  expect(again.state.redo).toBeNull();
  expect(again.state.undoSteps).toEqual(["Wand anlegen"]);
});
