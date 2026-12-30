/*
 * The Saved Views of the mock (#580), like `saved_view.rs` in the kernel and `saved_views.rs` in
 * the orchestrator: each a Project Record of its own, `saved-views/<id>.json`, with the prefix
 * and counter `saved-view`. The mock keeps them in the project state like the Views, so
 * Rückgängig and the branches take them along, always as saved; what is set and not saved (#581)
 * is in {@link MockUnsavedSettings}, which the answers of the mock show.
 */

import type {
  NewSavedView,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  SavedViewSettings,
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

/** A Saved View at 1:`scale` as the project has it, with nothing unsaved. */
export function mockSavedView(
  id: string,
  name: string,
  viewId: string | null,
  scale: number,
): ProjectSavedView {
  return { id, name, viewId, saved: { scale }, shown: { scale }, unsaved: false };
}

/** Path of the record of the Saved View `id`, as the kernel writes it. */
export function savedViewRecordPath(id: string): string {
  return `saved-views/${id}.json`;
}

/** The Saved View `savedView` as the kernel compares its record. */
export function savedViewRecord({ name, viewId, saved }: ProjectSavedView): JsonValue {
  return { name, viewRef: viewId, scale: saved.scale };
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
  return mockSavedView(id, name ?? "", viewRef ?? null, scale ?? STANDARD_SCALE);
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
    const refusal = settingRefusal({ setting: "scale", value: scale });
    if (refusal !== null) {
      return invalid(refusal);
    }
    const all = savedViews(project);
    const number =
      highestNumber(
        all.map(({ id }) => id),
        SAVED_VIEW_PREFIX,
        numbers[SAVED_VIEW_PREFIX] ?? 0,
      ) + 1;
    const created = mockSavedView(numberedId(SAVED_VIEW_PREFIX, number), name, viewId, scale);
    return changedTo(
      { ...state, project: { ...project, savedViews: [...all, created] } },
      { numbers: { [SAVED_VIEW_PREFIX]: number } },
    );
  };
}

/** `settings` with `setting` in its place. */
function withSetting(settings: SavedViewSettings, setting: SavedViewSetting): SavedViewSettings {
  return { ...settings, [setting.setting]: setting.value };
}

/** Whether `setting` is another value than `savedView` has saved. */
function isNew({ saved }: ProjectSavedView, { setting, value }: SavedViewSetting): boolean {
  return saved[setting] !== value;
}

/** Why no Saved View can have `setting`, in the kernel's words; `null` if one can. */
function settingRefusal({ value }: SavedViewSetting): string | null {
  return Number.isFinite(value) && value > 0
    ? null
    : "invalid change: the scale of a Saved View must be a number above 0";
}

/**
 * „Saved View speichern“ like the core: the Saved View `id` with `settings`, everything else as
 * it is. An ID that is no Saved View and settings it has already are an invalid change.
 */
function saveSavedView(id: string, settings: readonly SavedViewSetting[]): MockChange {
  return (state) => {
    const { project } = state;
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    if (savedView === undefined) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    if (!settings.some((setting) => isNew(savedView, setting))) {
      return invalid(`invalid change: nothing of ${id} is unsaved`);
    }
    const { scale } = settings.reduce(withSetting, savedView.saved);
    const changed = mockSavedView(id, savedView.name, savedView.viewId, scale);
    return changedTo({
      ...state,
      project: {
        ...project,
        savedViews: savedViews(project).map((other) => (other === savedView ? changed : other)),
      },
    });
  };
}

/**
 * What was set of the Saved Views and is not saved (#581), by ID, like `UnsavedSettings` of the
 * orchestrator: at most one value per setting, each another than the saved one.
 */
export class MockUnsavedSettings {
  readonly #byId = new Map<string, readonly SavedViewSetting[]>();

  /**
   * Shows the Saved View `id` of `project` with `settings`, all or, with one it cannot have,
   * none; the core's message then.
   */
  set(project: ProjectState, id: string, settings: readonly SavedViewSetting[]): string | null {
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    if (savedView === undefined) {
      return `invalid change: ${id} is no Saved View`;
    }
    const refusal = settings.map(settingRefusal).find((refusal) => refusal !== null);
    if (refusal !== undefined) {
      return refusal;
    }
    const others = (this.#byId.get(id) ?? []).filter(
      ({ setting }) => !settings.some((given) => given.setting === setting),
    );
    this.#byId.set(id, [...others, ...settings]);
    return null;
  }

  /** „Zurücksetzen“ of the Saved View `id`. */
  reset(id: string): void {
    this.#byId.delete(id);
  }

  /** „Saved View speichern“ of the Saved View `id` with what is unsaved of it. */
  save(id: string): MockChange {
    return saveSavedView(id, this.#byId.get(id) ?? []);
  }

  /**
   * `project` with its Saved Views as they are shown, after it forgot what was set of one the
   * project no longer has and every value that is the saved one now.
   */
  shownIn(project: ProjectState): ProjectState {
    const all = savedViews(project);
    for (const id of [...this.#byId.keys()]) {
      const savedView = all.find((savedView) => savedView.id === id);
      const settings =
        savedView === undefined
          ? []
          : (this.#byId.get(id) ?? []).filter((setting) => isNew(savedView, setting));
      if (settings.length === 0) {
        this.#byId.delete(id);
      } else {
        this.#byId.set(id, settings);
      }
    }
    if (this.#byId.size === 0) {
      return project;
    }
    return {
      ...project,
      savedViews: all.map((savedView) => {
        const settings = this.#byId.get(savedView.id);
        return settings === undefined
          ? savedView
          : { ...savedView, shown: settings.reduce(withSetting, savedView.saved), unsaved: true };
      }),
    };
  }
}
