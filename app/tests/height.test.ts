import { expect, test } from "vitest";

import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Keeps the mock of `changeHeight` („Höhe ändern“) from drifting away from the kernel. */
test("the mock gives a wall a new height with its mesh as one Undo Step, undoes it and blocks a height of zero like the kernel", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  const opened = await backend.openProject(FOLDER);
  expect(opened.status === "ok" && opened.data.scenes[0].walls[0].height).toBe(2.8);

  const changed = await backend.changeHeight("wall-001", 3.2);

  expect(changed.status === "ok" && changed.data.status).toBe("accepted");
  const state = changed.status === "ok" ? changed.data.state : null;
  expect(state?.undoSteps[0]).toBe("Höhe ändern");
  expect(state?.scenes[0].walls[0].height).toBe(3.2);
  const zs = (state?.scenes[0].meshes[0].positions ?? []).filter((_, index) => index % 3 === 2);
  expect([Math.min(...zs), Math.max(...zs)]).toEqual([0, expect.closeTo(3.2, 9)]);

  const zero = await backend.changeHeight("wall-001", 0);
  expect(zero.status === "ok" && zero.data.status).toBe("blocked");
  expect(zero.status === "ok" && zero.data.report.map((diagnostic) => diagnostic.message)).toEqual(
    ["wall wall-001 parameters.height must be greater than zero"],
  );

  const undone = await backend.undo();
  expect(undone.status === "ok" && undone.data.state.scenes[0].walls[0].height).toBe(2.8);
});
