import type { ProjectState, ProjectStorey, StoreyScene } from "../backend/BackendClient";
import { placeBelow, planPlace, sceneAt } from "../backend/ShownPlans";

/** The scene of the Storey `storeyId`; empty if the project state has none for it. */
export function sceneOf(project: ProjectState, storeyId: string): StoreyScene {
  return (
    project.scenes.find((scene) => scene.storeyId === storeyId) ?? {
      storeyId,
      parts: [],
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
 * open Saved View of its own (#583). One that is not drawn yet (`isPending`, #667) has its
 * components all the same.
 */
export function planSceneOf(
  project: ProjectState,
  storeyId: string,
  savedViewId: string | null,
): StoreyScene {
  return sceneAt(project, planPlace(project, storeyId, savedViewId)) ?? sceneOf(project, storeyId);
}

/**
 * The scene of the Storey directly below `storey`, as the view above, the Saved View `savedViewId`
 * if one is given, shows it (see {@link placeBelow}); `null` for the lowest.
 */
export function sceneBelow(
  project: ProjectState,
  storey: ProjectStorey,
  savedViewId: string | null = null,
): StoreyScene | null {
  const place = placeBelow(project, storey.id, savedViewId);
  return place === null ? null : (sceneAt(project, place) ?? sceneOf(project, place.id));
}
