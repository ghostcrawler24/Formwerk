import type { ProjectState, StoreyScene } from "./BackendClient";
import type { ScenePlace } from "./bindings";

/*
 * Which floor plans a view shows, by their places in the state (#667): the core draws them before
 * all others.
 */

/** What a view of the project shows: its floor plans, what shows through among them, and 3D. */
export interface ShownPlans {
  readonly places: readonly ScenePlace[];
  /** Whether it shows the model in 3D. */
  readonly model: boolean;
}

/** The place of the floor plan of the Storey `storeyId`, or of the open Saved View `savedViewId`. */
export function planPlace(
  project: ProjectState,
  storeyId: string,
  savedViewId: string | null,
): ScenePlace {
  return savedViewId !== null &&
    project.viewScenes?.some(({ viewId }) => viewId === savedViewId) === true
    ? { kind: "view", id: savedViewId }
    : { kind: "storey", id: storeyId };
}

/**
 * The place of what shows through that floor plan: the one the state brings for it, e.g. because
 * View Overrides draw there (#591), else the floor plan of the Storey directly below by elevation,
 * whatever the order in the file; `null` for the lowest.
 */
export function placeBelow(
  project: ProjectState,
  storeyId: string,
  savedViewId: string | null,
): ScenePlace | null {
  if (savedViewId === null) {
    if (project.scenesBelow?.some((below) => below.storeyId === storeyId) === true) {
      return { kind: "belowStorey", id: storeyId };
    }
  } else if (
    project.viewScenes?.find(({ viewId }) => viewId === savedViewId)?.sceneBelow != null
  ) {
    return { kind: "belowView", id: savedViewId };
  }
  const elevation = project.storeys.find(({ id }) => id === storeyId)?.elevation ?? -Infinity;
  const [below] = project.storeys
    .filter((other) => other.elevation < elevation)
    .sort((a, b) => b.elevation - a.elevation);
  return below === undefined ? null : { kind: "storey", id: below.id };
}

/**
 * What a view with the floor plan at `plan` shows: that and what shows through it. The core knows
 * itself which floor plan that is where the state has none of its own for it.
 */
export function plansShownAt(plan: ScenePlace): ScenePlace[] {
  const below = plan.kind === "view" ? "belowView" : "belowStorey";
  return [plan, { kind: below, id: plan.id }];
}

/** The scene at `place`; `undefined` if the state has none there. */
export function sceneAt(project: ProjectState, { kind, id }: ScenePlace): StoreyScene | undefined {
  const view = () => project.viewScenes?.find(({ viewId }) => viewId === id);
  switch (kind) {
    case "storey":
      return project.scenes.find(({ storeyId }) => storeyId === id);
    case "belowStorey":
      return project.scenesBelow?.find(({ storeyId }) => storeyId === id)?.scene;
    case "view":
      return view()?.scene;
    case "belowView":
      return view()?.sceneBelow ?? undefined;
  }
}

/**
 * Whether the floor plan at `place` is not drawn yet: the scene there has its components, but
 * nothing to draw, which does not mean that the Storey is empty.
 */
export function isPending({ pending }: ProjectState, place: ScenePlace): boolean {
  return pending?.plans.some(({ kind, id }) => kind === place.kind && id === place.id) ?? false;
}
