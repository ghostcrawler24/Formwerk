import type { ComponentEntry, ProjectState } from "./BackendClient";

/**
 * The Bauteil-Liste of the mock (#224): `listed`, what the folder says the core lists (it has
 * windows and doors, names and further object types, which the mock otherwise lacks), else
 * the walls of the scenes of `project`, without names, each on the Storey whose scene has it.
 */
export function mockComponentList(
  project: ProjectState,
  listed: readonly ComponentEntry[] | undefined,
): ComponentEntry[] {
  if (listed !== undefined) {
    return structuredClone([...listed]);
  }
  return project.scenes.flatMap((scene) =>
    scene.walls.map(
      (wall): ComponentEntry => ({
        id: wall.entityId,
        objectType: "wall",
        storeyId: scene.storeyId,
      }),
    ),
  );
}
