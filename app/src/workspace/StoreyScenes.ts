import type { ProjectState, ProjectStorey, StoreyScene } from "../backend/BackendClient";

/** The scene of the Storey `storeyId`; empty if the project state has none for it. */
export function sceneOf(project: ProjectState, storeyId: string): StoreyScene {
  return (
    project.scenes.find((scene) => scene.storeyId === storeyId) ?? {
      storeyId,
      meshes: [],
      walls: [],
      surfaces: [],
      cutPolygons: [],
      outlines: [],
      hatchPatterns: [],
      pens: [],
      lines: [],
      lineTypes: [],
    }
  );
}

/**
 * The scene of the Storey directly below `storey` by elevation, whatever the order in the
 * file; `null` for the lowest.
 */
export function sceneBelow(project: ProjectState, storey: ProjectStorey): StoreyScene | null {
  const below = project.storeys
    .filter((other) => other.elevation < storey.elevation)
    .reduce<ProjectStorey | null>(
      (highest, other) =>
        highest === null || other.elevation > highest.elevation ? other : highest,
      null,
    );
  return below === null ? null : sceneOf(project, below.id);
}
