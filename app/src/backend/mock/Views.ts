/*
 * The floor plan Views of the mock (#577), like `floor_plan_view.rs` in the kernel: each Storey
 * has one, `views/<id>/view.json`, with the prefix and counter `view`. The mock keeps them in the
 * project state, so Rückgängig and the branches take them along. A project of a test without
 * `views` is one from before them.
 */

import type { ProjectDiagnostic, ProjectState, ProjectStorey, ProjectView } from "../BackendClient";
import type { JsonValue } from "../bindings";

/** The ID prefix of a View and its counter. */
export const VIEW_PREFIX = "view";

/** The Views of `project`, by ID. */
export function views(project: ProjectState): readonly ProjectView[] {
  return project.views ?? [];
}

/** The floor plan View `id` of `storey`, named after it. */
export function floorPlanView(id: string, storey: ProjectStorey): ProjectView {
  return { id, viewType: "floorPlan", name: storey.name, storeyId: storey.id };
}

/** Path of the record of the View `id`, as the kernel writes it. */
export function viewRecordPath(id: string): string {
  return `views/${id}/view.json`;
}

/** The View `view` as the kernel compares its record. */
export function viewRecord({ id, viewType, name, storeyId }: ProjectView): JsonValue {
  return { id, viewType, name, storeyRef: storeyId };
}

/**
 * The Views of `before` once its Storeys are `storeys`, like the kernel: `created` are those of
 * the new Storeys, a deleted Storey takes its View along, and a renamed one renames the View
 * that has its name.
 */
export function viewsAfter(
  before: ProjectState,
  storeys: readonly ProjectStorey[],
  created: readonly ProjectView[],
): ProjectView[] {
  const kept = views(before).flatMap((view): ProjectView[] => {
    const was = before.storeys.find(({ id }) => id === view.storeyId);
    const now = storeys.find(({ id }) => id === view.storeyId);
    if (was === undefined) {
      return [view];
    }
    if (now === undefined) {
      return [];
    }
    return [view.name === was.name ? { ...view, name: now.name } : view];
  });
  return [...kept, ...created].sort((left, right) =>
    left.id < right.id ? -1 : left.id > right.id ? 1 : 0,
  );
}

/**
 * The warnings of the Storeys of `project` without a floor plan View, in the kernel's words;
 * none in a project without any, as one from before them.
 */
export function viewWarnings(project: ProjectState): ProjectDiagnostic[] {
  const all = views(project);
  if (all.length === 0) {
    return [];
  }
  return project.storeys
    .filter((storey) => !all.some((view) => view.storeyId === storey.id))
    .map((storey) => ({
      severity: "warning",
      entityId: storey.id,
      recordPath: "storeys.json",
      message: `Storey ${storey.id} has no floor plan View`,
      code: "storeyWithoutFloorPlanView",
    }));
}
