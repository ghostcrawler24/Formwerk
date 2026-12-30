/*
 * The Saved Views of the mock (#580), like `saved_view.rs` in the kernel and `saved_views.rs` in
 * the orchestrator: each a Project Record of its own, `saved-views/<id>.json`, with the prefix
 * and counter `saved-view`. The mock keeps them in the project state like the Views, so
 * Rückgängig and the branches take them along.
 */

import type {
  NewSavedView,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import {
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
} from "./MockProject";
import { views } from "./Views";

/** The ID prefix of a Saved View and its counter. */
export const SAVED_VIEW_PREFIX = "saved-view";

/** The scale of a Saved View whose record has none, like the kernel. */
const STANDARD_SCALE = 100;

/** The Saved Views of `project`, by ID. */
export function savedViews(project: ProjectState): readonly ProjectSavedView[] {
  return project.savedViews ?? [];
}

/** Path of the record of the Saved View `id`, as the kernel writes it. */
export function savedViewRecordPath(id: string): string {
  return `saved-views/${id}.json`;
}

/** The Saved View `savedView` as the kernel compares its record. */
export function savedViewRecord({ name, viewId, scale }: ProjectSavedView): JsonValue {
  return { name, viewRef: viewId, scale };
}

/**
 * The Saved View `id` of its record `record` as {@link savedViewRecord} gives it, e.g. as the
 * merge makes it.
 */
export function savedViewOf(id: string, record: JsonValue): ProjectSavedView {
  const { name, viewRef, scale } = record as {
    name?: string;
    viewRef?: string | null;
    scale?: number;
  };
  return { id, name: name ?? "", viewId: viewRef ?? null, scale: scale ?? STANDARD_SCALE };
}

/** The Saved Views of `project` once its Storeys are `storeys`: one goes with its View. */
export function savedViewsAfter(
  project: ProjectState,
  storeys: readonly ProjectStorey[],
): ProjectSavedView[] {
  const deleted = new Set(
    views(project)
      .filter(
        ({ storeyId }) =>
          project.storeys.some(({ id }) => id === storeyId) &&
          !storeys.some(({ id }) => id === storeyId),
      )
      .map(({ id }) => id),
  );
  return savedViews(project).filter(({ viewId }) => viewId === null || !deleted.has(viewId));
}

/**
 * „Saved View anlegen“ like the core: a new Saved View of a View with a name and a scale, the
 * next ID of the counter `saved-view`. A name of only spaces, an ID that is no View and a scale
 * that is not above 0 are an invalid change, in the kernel's words.
 */
export function createSavedView({ viewId, name, scale }: NewSavedView): MockChange {
  return (state, numbers) => {
    const { project } = state;
    if (name.trim() === "") {
      return invalid("invalid change: a Saved View needs a name");
    }
    if (!views(project).some(({ id }) => id === viewId)) {
      return invalid(`invalid change: ${viewId} is no View`);
    }
    if (!(Number.isFinite(scale) && scale > 0)) {
      return invalid("invalid change: the scale of a Saved View must be a number above 0");
    }
    const all = savedViews(project);
    const number =
      highestNumber(
        all.map(({ id }) => id),
        SAVED_VIEW_PREFIX,
        numbers[SAVED_VIEW_PREFIX] ?? 0,
      ) + 1;
    const created = { id: numberedId(SAVED_VIEW_PREFIX, number), name, viewId, scale };
    return changedTo(
      { ...state, project: { ...project, savedViews: [...all, created] } },
      { numbers: { [SAVED_VIEW_PREFIX]: number } },
    );
  };
}
