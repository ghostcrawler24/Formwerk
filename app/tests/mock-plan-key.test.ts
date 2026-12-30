import { expect, test } from "vitest";

import type {
  ChangeResult,
  ErrorMessage,
  ProjectState,
  Result,
  StoreyScene,
} from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import {
  MOCK_ATTRIBUTES,
  MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS,
  MOCK_SUPPLIED,
} from "../src/backend/mock/Attributes";
import { windowAndSlabBackend } from "./branchSupport";

const FOLDER = "C:\\Projekte\\Musterhaus";

/*
 * Plan Key des Mocks (#624): Wie im Kern nennt jede Szene den Grundriss jedes ihrer Bauteile mit
 * einem Schlüssel, der für dieselben Teile und dieselbe Darstellung überall gleich ist.
 */

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

/** The state after a change that must be accepted. */
function accepted(result: Result<ChangeResult, ErrorMessage>): ProjectState {
  const change = ok(result);
  expect(change.status).toBe("accepted");
  return change.state;
}

const keysOf = (scene: StoreyScene | null | undefined) =>
  Object.fromEntries((scene?.planKeys ?? []).map(({ entityId, planKey }) => [entityId, planKey]));

const keys = (state: ProjectState) => keysOf(state.scenes[0]);

/** The components with another key in `after` than in `before`. */
const changed = (before: Record<string, string>, after: Record<string, string>) =>
  Object.keys({ ...before, ...after })
    .filter((id) => before[id] !== after[id])
    .sort();

/** Musterhaus opened: wall-001 with a window and slab-001. */
async function opened() {
  const backend = windowAndSlabBackend();
  const state = ok(await backend.openProject(FOLDER));
  const before = keys(state);
  expect(Object.keys(before).sort()).toEqual(["slab-001", "wall-001", "window-001"]);
  return { backend, before };
}

test("a component of the mock has a Plan Key of 128 bits that only its floor plan changes", async () => {
  const { backend, before } = await opened();
  for (const key of Object.values(before)) {
    expect(key).toMatch(/^[0-9a-f]{32}$/);
  }
  expect(new Set(Object.values(before)).size).toBe(3);

  const locked = accepted(await backend.changeAiAccess(["wall-001"], "locked"));
  expect(keys(locked)).toEqual(before);

  const moved = accepted(await backend.moveObjects(["wall-001"], [0, 1]));
  expect(changed(before, keys(moved))).toEqual(["wall-001", "window-001"]);
  expect(keys(ok(await backend.undo()).state)).toEqual(before);
});

test("another pen and the colours of „Umbau“ are part of the Plan Key of the mock", async () => {
  const penSet = (id: string, name: string, more = {}) => ({
    id,
    values: { ...MOCK_SUPPLIED.penSet!.find((supplied) => supplied.name === name)!.values, ...more },
  });
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
      { entityId: "wall-002", start: { x: 0, y: 3 }, end: { x: 4, y: 3 } },
    ]),
  ];
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project } },
    attributes: {
      penSet: [
        ...MOCK_ATTRIBUTES.penSet,
        penSet("pen-set-002", "Entwurf"),
        penSet("pen-set-003", "Umbau", MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS),
      ],
    },
  });
  const before = keys(ok(await backend.openProject(FOLDER)));
  const drawnWith = async (id: string | null) =>
    keys(ok(await backend.choosePlanPenSet("storey-ground", id)));

  expect(changed(before, await drawnWith("pen-set-002"))).toEqual(["wall-001", "wall-002"]);
  const renovation = await drawnWith("pen-set-003");
  expect(changed(before, renovation)).toEqual(["wall-001", "wall-002"]);
  const demolished = accepted(
    await backend.changeObjectParameters(
      ["wall-001"],
      [{ key: "renovationStatus", value: "demolish" }],
    ),
  );
  expect(changed(renovation, keys(demolished))).toEqual(["wall-001"]);
  // Without the colours the status shows nowhere.
  expect(await drawnWith(null)).toEqual(before);
});

test("a branch names the same floor plan by the key the project had", async () => {
  const { backend, before } = await opened();
  accepted(await backend.moveObjects(["wall-001"], [0, 1]));

  expect(keysOf(ok(await backend.branchScene("main", "storey-ground")))).toEqual(before);
});
