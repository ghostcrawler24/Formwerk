import { vi } from "vitest";

import { mockSlabMesh } from "../src/backend/mock/Scene";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

// Projects whose core puts off what nobody sees (#667), for the tests of its deliveries.

export const FOLDER = "C:\\Projekte\\Musterhaus";
/** A second project of the mock, with wall-001 alone. */
export const OTHER_FOLDER = "C:\\Projekte\\Gartenhaus";

/**
 * Musterhaus with a wall on each of three Storeys: wall-001 on the Erdgeschoss, wall-002 on the
 * Obergeschoss and wall-003 on the Dachgeschoss. With `defersDrawing`, the mock answers like the
 * desktop app; without it, every answer has all. With `cellar`, wall-004 stands on a Keller below;
 * with `freeform`, freeform-001 on the Erdgeschoss, of which a scene has nothing but its body.
 */
export function musterhausBackend({
  defersDrawing = true,
  cellar = false,
  freeform = false,
} = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.storeys = [
    { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
    { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
    { id: "storey-roof", name: "Dachgeschoss", elevation: 6, height: 3 },
    ...(cellar ? [{ id: "storey-cellar", name: "Keller", elevation: -3, height: 3 }] : []),
  ];
  project.views = project.storeys.map(({ id, name }, index) => ({
    id: `view-00${index + 1}`,
    viewType: "floorPlan",
    name,
    storeyId: id,
  }));
  const wall = (entityId: string, elevation: number) => ({
    entityId,
    start: { x: 0, y: 0 },
    end: { x: 4, y: 0 },
    measures: { elevation },
  });
  project.scenes = [
    mockStoreyScene("storey-ground", [wall("wall-001", 0)]),
    mockStoreyScene("storey-upper", [wall("wall-002", 3)]),
    mockStoreyScene("storey-roof", [wall("wall-003", 6)]),
    ...(cellar ? [mockStoreyScene("storey-cellar", [wall("wall-004", -3)])] : []),
  ];
  if (freeform) {
    const box: [number, number][] = [
      [1, 1],
      [3, 1],
      [3, 2],
      [1, 2],
    ];
    const [ground] = project.scenes;
    const meshes = [...ground.meshes, mockSlabMesh("freeform-001", box, 1, 1)];
    project.scenes[0] = { ...ground, meshes };
  }
  const other = mockProject(OTHER_FOLDER, "Gartenhaus");
  other.scenes = [mockStoreyScene("storey-ground", [wall("wall-001", 0)])];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: {
      [FOLDER]: {
        project,
        components: [
          { id: "wall-001", objectType: "wall", storeyId: "storey-ground" },
          { id: "wall-002", objectType: "wall", storeyId: "storey-upper" },
          { id: "wall-003", objectType: "wall", storeyId: "storey-roof" },
          ...(freeform
            ? [{ id: "freeform-001", objectType: "freeform", storeyId: "storey-ground" }]
            : []),
        ],
      },
      [OTHER_FOLDER]: { project: other },
    },
    defersDrawing,
  });
}

/**
 * Holds every `drawPending` of `backend`: the mock draws the piece when it is asked, as the core
 * does, and its answer arrives with `deliver`, one call each. `waiting` counts those on their way.
 */
export function holdDrawing(backend: MockBackendClient) {
  const real = backend.drawPending.bind(backend);
  const waiting: (() => void)[] = [];
  let open = false;
  const spy = vi.spyOn(backend, "drawPending").mockImplementation(async () => {
    const answer = await real();
    if (!open) {
      await new Promise<void>((resolve) => waiting.push(resolve));
    }
    return answer;
  });
  return {
    spy,
    waiting: () => waiting.length,
    deliver: () => waiting.shift()?.(),
    /** Delivers what waits, and all that comes after it at once. */
    deliverAll: () => {
      open = true;
      waiting.splice(0).forEach((deliver) => deliver());
    },
  };
}
