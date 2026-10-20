import { expect, test } from "vitest";

import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

const FOLDER = "C:\\Projekte\\Musterhaus";

/**
 * Keeps the mock of `changeThickness`, which the infobox calls (see infobox.test.tsx), from
 * drifting away from the kernel.
 */
test("the mock gives a wall a new thickness with its mesh as one Undo Step and blocks a thickness of zero like the kernel", async () => {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({ folders: { [FOLDER]: { project } } });
  await backend.openProject(FOLDER);

  const changed = await backend.changeThickness("wall-001", 0.3);

  expect(changed.status === "ok" && changed.data.status).toBe("accepted");
  const state = changed.status === "ok" ? changed.data.state : null;
  expect(state?.undoSteps[0]).toBe("Dicke ändern");
  expect(state?.scenes[0].walls[0].thickness).toBe(0.3);
  // The mesh lies around the same axis, 0.15 m to each side.
  const ys = (state?.scenes[0].meshes[0].positions ?? []).filter((_, index) => index % 3 === 1);
  expect([Math.min(...ys), Math.max(...ys)]).toEqual([
    expect.closeTo(-0.15, 9),
    expect.closeTo(0.15, 9),
  ]);

  const zero = await backend.changeThickness("wall-001", 0);
  expect(zero.status === "ok" && zero.data.status).toBe("blocked");
  expect(zero.status === "ok" && zero.data.report.map((diagnostic) => diagnostic.message)).toEqual(
    ["wall wall-001 parameters.thickness must be greater than zero"],
  );
});
