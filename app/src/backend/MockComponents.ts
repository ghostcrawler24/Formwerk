import type { AiAccess, ComponentEntry, ProjectState } from "./BackendClient";

/**
 * The Bauteil-Liste of the mock (#224): `listed`, what the folder says the core lists (it has
 * windows and doors, names and further object types, which the mock otherwise lacks), else
 * the walls of the scenes of `project`, without names, each on the Storey whose scene has it.
 * The components among `lockedForAi` are locked for the AI, the others free (#225).
 */
export function mockComponentList(
  project: ProjectState,
  listed: readonly ComponentEntry[] | undefined,
  lockedForAi: ReadonlySet<string> = new Set(),
): ComponentEntry[] {
  const entries =
    listed !== undefined
      ? structuredClone([...listed])
      : project.scenes.flatMap((scene) => [
          ...scene.walls.map(
            (wall): ComponentEntry => ({
              id: wall.entityId,
              objectType: "wall",
              storeyId: scene.storeyId,
            }),
          ),
          ...(scene.slabs ?? []).map(
            (slab): ComponentEntry => ({
              id: slab.entityId,
              objectType: "slab",
              storeyId: scene.storeyId,
            }),
          ),
        ]);
  return entries.map((entry) => ({ ...entry, aiAccess: aiAccessOf(entry.id, lockedForAi) }));
}

/** The IDs of the components `listed` locked for the AI (#225), as an opened project has them. */
export function mockLockedForAi(listed: readonly ComponentEntry[] | undefined): Set<string> {
  return new Set(
    (listed ?? []).filter((entry) => entry.aiAccess === "locked").map((entry) => entry.id),
  );
}

/** `part` of a scene with the AI Access of its 3D Object, locked if among `lockedForAi`. */
export function withAiAccess<Part extends { entityId: string; aiAccess?: AiAccess }>(
  part: Part,
  lockedForAi: ReadonlySet<string>,
): Part {
  return { ...part, aiAccess: aiAccessOf(part.entityId, lockedForAi) };
}

function aiAccessOf(id: string, lockedForAi: ReadonlySet<string>): AiAccess {
  return lockedForAi.has(id) ? "locked" : "free";
}
