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
 * What the floor plan of the Storey `storeyId` shows: its scene, or with `savedViewId` that of the
 * open Saved View of its own (#583).
 */
export function planSceneOf(
  project: ProjectState,
  storeyId: string,
  savedViewId: string | null,
): StoreyScene {
  return (
    (savedViewId === null
      ? undefined
      : project.viewScenes?.find(({ viewId }) => viewId === savedViewId)?.scene) ??
    sceneOf(project, storeyId)
  );
}

/**
 * The scene of the Storey directly below `storey` by elevation, whatever the order in the
 * file, as the view above, the Saved View `savedViewId` if one is given, shows its own; `null` for
 * the lowest. The state brings it where that is not its floor plan, e.g. because View Overrides
 * draw there (#591).
 */
export function sceneBelow(
  project: ProjectState,
  storey: ProjectStorey,
  savedViewId: string | null = null,
): StoreyScene | null {
  const own =
    savedViewId === null
      ? project.scenesBelow?.find(({ storeyId }) => storeyId === storey.id)?.scene
      : project.viewScenes?.find(({ viewId }) => viewId === savedViewId)?.sceneBelow;
  if (own != null) {
    return own;
  }
  const below = project.storeys
    .filter((other) => other.elevation < storey.elevation)
    .reduce<ProjectStorey | null>(
      (highest, other) =>
        highest === null || other.elevation > highest.elevation ? other : highest,
      null,
    );
  return below === null ? null : sceneOf(project, below.id);
}
