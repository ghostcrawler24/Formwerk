/*
 * The Saved Views of the mock (#580), like `saved_view.rs` in the kernel and `saved_views.rs` in
 * the orchestrator: each a Project Record of its own, `saved-views/<id>.json`, with the prefix
 * and counter `saved-view`. The mock keeps them in the project state like the Views, so
 * Rückgängig and the branches take them along, always as saved; what is set and not saved (#581)
 * and which are open (#583)
 * is in {@link MockViewSessions}, which the answers of the mock show.
 */

import type {
  CadAttributeKind,
  NewSavedView,
  ProjectDiagnostic,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  SavedViewSettings,
  ViewCombination,
  ViewRegion,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import { MOCK_ATTRIBUTE_KINDS, type MockAttributes } from "./Attributes";
import { layerStates, type MockLayerStates } from "./LayerStates";
import {
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "./MockProject";
import { views } from "./Views";

/** The ID prefix of a Saved View and its counter. */
export const SAVED_VIEW_PREFIX = "saved-view";

/** The scale of a Saved View whose record has none, like the kernel. */
const STANDARD_SCALE = 100;

/**
 * The fields of a record that name a combination, with its kind, like the kernel's table; a
 * further combination is a row here.
 */
const COMBINATIONS: readonly (readonly [field: string, kind: CadAttributeKind])[] = [
  ["penSetRef", "penSet"],
  ["layerCombinationRef", "layerCombination"],
];

/** What a floor plan is drawn with, like `PlanDisplay` of the core. */
export interface MockPlanDisplay {
  /** The Pen Set named, `null` for the standard. */
  readonly penSetId: string | null;
  /** What the Layer Combination named says of the Layers (#599), `null` for them as they are. */
  readonly layers: MockLayerStates | null;
}

/** What the floor plans of an answer are drawn with (#583), like `PlanViews` of the core. */
export interface MockPlans {
  /** Of each Storey, by its ID; one that is missing has the standards. */
  readonly storeys: ReadonlyMap<string, MockPlanDisplay>;
  /** The open Saved Views, in the order they were opened. */
  readonly open: readonly {
    readonly viewId: string;
    readonly storeyId: string;
    readonly display: MockPlanDisplay;
  }[];
}

/** Every floor plan with the standards and no Saved View open, e.g. for a merge. */
export const STANDARD_PLANS: MockPlans = { storeys: new Map(), open: [] };

/** A floor plan with the standards. */
export const STANDARD_DISPLAY: MockPlanDisplay = { penSetId: null, layers: null };

/** What a view with `settings` is drawn with, in the project with `attributes`. */
function displayOf(attributes: MockAttributes, settings: SavedViewSettings): MockPlanDisplay {
  return {
    penSetId: combinationOf(settings, "penSet"),
    layers: layerStates(attributes, combinationOf(settings, "layerCombination")),
  };
}

/** The label of `kind` in the kernel's messages, e.g. „Pen Set“. */
function labelOf(kind: CadAttributeKind): string {
  return MOCK_ATTRIBUTE_KINDS.find((entry) => entry.kind === kind)?.label ?? kind;
}

/** The ID of the combination of `kind` in `settings`; `null` for the standard. */
function combinationOf(settings: SavedViewSettings, kind: CadAttributeKind): string | null {
  return settings.combinations.find((combination) => combination.kind === kind)?.id ?? null;
}

/** The Saved Views of `project`, by ID. */
export function savedViews(project: ProjectState): readonly ProjectSavedView[] {
  return project.savedViews ?? [];
}

/**
 * A Saved View at 1:`scale` with `combinations` and `region`, `null` for the whole View, as the
 * project has it, with nothing unsaved.
 */
export function mockSavedView(
  id: string,
  name: string,
  viewId: string | null,
  scale: number,
  combinations: ViewCombination[] = [],
  region: ViewRegion | null = null,
): ProjectSavedView {
  return asSaved({ id, name, viewId }, { scale, ...regionField(region), combinations });
}

/** The field `region` of settings; left out for the whole View, like the backend. */
function regionField(region: ViewRegion | null): Pick<SavedViewSettings, "region"> {
  return region === null ? {} : { region: { center: region.center, width: region.width } };
}

/** The Saved View `view` with the settings `saved` and nothing unsaved. */
function asSaved(
  { id, name, viewId }: Pick<ProjectSavedView, "id" | "name" | "viewId">,
  saved: SavedViewSettings,
): ProjectSavedView {
  return { id, name, viewId, saved, shown: structuredClone(saved), unsaved: false };
}

/** The core's message for the Saved View `id` without a floor plan to show. */
export function savedViewWithoutPlan(id: string): string {
  return `Den Grundriss der Saved View „${id}“ gibt es nicht.`;
}

/** Path of the record of the Saved View `id`, as the kernel writes it. */
export function savedViewRecordPath(id: string): string {
  return `saved-views/${id}.json`;
}

/** The Saved View `savedView` as the kernel compares its record. */
export function savedViewRecord({ name, viewId, saved }: ProjectSavedView): JsonValue {
  const references = COMBINATIONS.flatMap(([field, kind]) => {
    const id = combinationOf(saved, kind);
    return id === null ? [] : [[field, id] as const];
  });
  return {
    name,
    viewRef: viewId,
    scale: saved.scale,
    ...regionField(saved.region ?? null),
    ...Object.fromEntries(references),
  };
}

/**
 * The Saved View `id` of its record `record` as {@link savedViewRecord} gives it, e.g. as the
 * merge makes it.
 */
export function savedViewOf(id: string, record: JsonValue): ProjectSavedView {
  const { name, viewRef, scale, region, ...references } = record as {
    name?: string;
    viewRef?: string | null;
    scale?: number;
    region?: ViewRegion;
  } & Record<string, unknown>;
  const combinations = COMBINATIONS.flatMap(([field, kind]) => {
    const named = references[field];
    return typeof named === "string" ? [{ kind, id: named }] : [];
  });
  return mockSavedView(
    id,
    name ?? "",
    viewRef ?? null,
    scale ?? STANDARD_SCALE,
    combinations,
    region ?? null,
  );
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
 * „Saved View anlegen“ like the core: a new Saved View of a View with a name, a scale, a region
 * and combinations, the next ID of the counter `saved-view`. A name of only spaces, an ID that is no
 * View and a setting it cannot have are an invalid change, in the kernel's words.
 */
export function createSavedView({
  viewId,
  name,
  scale,
  region = null,
  combinations = [],
}: NewSavedView): MockChange {
  return (state, numbers) => {
    const { project } = state;
    if (name.trim() === "") {
      return invalid("invalid change: a Saved View needs a name");
    }
    if (!views(project).some(({ id }) => id === viewId)) {
      return invalid(`invalid change: ${viewId} is no View`);
    }
    const settings: SavedViewSetting[] = [
      { setting: "scale", value: scale },
      { setting: "region", value: region },
      ...combinations.map(({ kind, id }) => ({ setting: "combination" as const, kind, id })),
    ];
    const refusal = settingsRefusal(state, settings);
    if (refusal !== null) {
      return invalid(refusal);
    }
    const all = savedViews(project);
    const number = highestSavedView(project, numbers) + 1;
    const created = asSaved(
      { id: numberedId(SAVED_VIEW_PREFIX, number), name, viewId },
      settings.reduce(withSetting, standardSettings()),
    );
    return changedTo(
      { ...state, project: { ...project, savedViews: [...all, created] } },
      { numbers: { [SAVED_VIEW_PREFIX]: number } },
    );
  };
}

/** The highest number of an ID of a Saved View given out or in `project`. */
function highestSavedView(project: ProjectState, numbers: Parameters<MockChange>[1]): number {
  return highestNumber(
    savedViews(project).map(({ id }) => id),
    SAVED_VIEW_PREFIX,
    numbers[SAVED_VIEW_PREFIX] ?? 0,
  );
}

/**
 * „Saved View umbenennen“ (#582) like the core: the Saved View `id` with `name`. An ID that is no
 * Saved View, a name of only spaces and the name it has already are an invalid change.
 */
export function renameSavedView(id: string, name: string): MockChange {
  return (state) => {
    const all = savedViews(state.project);
    const savedView = all.find((savedView) => savedView.id === id);
    if (savedView === undefined) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    if (name.trim() === "") {
      return invalid("invalid change: a Saved View needs a name");
    }
    if (savedView.name === name) {
      return invalid(`invalid change: ${id} has this name already`);
    }
    const renamed = all.map((other) => (other === savedView ? { ...savedView, name } : other));
    return changedTo({ ...state, project: { ...state.project, savedViews: renamed } });
  };
}

/**
 * „Saved View duplizieren“ (#582) like the core: a new Saved View like `id` as it is saved, with
 * the next ID of the counter and a name of its own, see {@link copyName}. An ID that is no Saved
 * View and one whose View is missing are an invalid change.
 */
export function duplicateSavedView(id: string): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const all = savedViews(project);
    const savedView = all.find((savedView) => savedView.id === id);
    if (savedView === undefined) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    if (!views(project).some((view) => view.id === savedView.viewId)) {
      return invalid(`invalid change: the View of ${id} is missing`);
    }
    const number = highestSavedView(project, numbers) + 1;
    const copy = {
      ...structuredClone(savedView),
      id: numberedId(SAVED_VIEW_PREFIX, number),
      name: copyName(all, savedView),
    };
    return changedTo(
      { ...state, project: { ...project, savedViews: [...all, copy] } },
      { numbers: { [SAVED_VIEW_PREFIX]: number } },
    );
  };
}

/**
 * The name of a copy of `savedView` among `all` like the kernel's: „Umbau Kopie“, or with the first
 * free number from 2; a copy of a copy counts on.
 */
function copyName(all: readonly ProjectSavedView[], { id, name }: ProjectSavedView): string {
  const first = `${(name.trim() || id).replace(/(?<=.) Kopie(?: \d+)?$/, "")} Kopie`;
  const taken = new Set(all.map((other) => other.name));
  let copy = first;
  for (let number = 2; taken.has(copy); number += 1) {
    copy = `${first} ${number}`;
  }
  return copy;
}

/**
 * „Saved View löschen“ (#582) like the core: removes the Saved View `id`; its ID is not given out
 * again. An ID that is no Saved View is an invalid change.
 */
export function deleteSavedView(id: string): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const all = savedViews(project);
    if (!all.some((savedView) => savedView.id === id)) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    return changedTo(
      { ...state, project: { ...project, savedViews: all.filter((other) => other.id !== id) } },
      { numbers: { [SAVED_VIEW_PREFIX]: highestSavedView(project, numbers) } },
    );
  };
}

/** What a View without a Saved View is shown with, in the kernel's standards. */
function standardSettings(): SavedViewSettings {
  return { scale: STANDARD_SCALE, combinations: [] };
}

/** What `setting` sets: two settings with the same key set the same. */
function keyOf(setting: SavedViewSetting): string {
  return setting.setting === "combination" ? setting.kind : setting.setting;
}

/** The value of a setting. */
type SettingValue = number | string | ViewRegion | null;

/** The value of `setting`, and of what it sets in `settings`. */
function valueOf(setting: SavedViewSetting): SettingValue {
  return setting.setting === "combination" ? setting.id : setting.value;
}
function valueIn(settings: SavedViewSettings, setting: SavedViewSetting): SettingValue {
  return setting.setting === "combination"
    ? combinationOf(settings, setting.kind)
    : (settings[setting.setting] ?? null);
}

/** Whether two values of a setting are the same, a region by its numbers. */
function sameValue(left: SettingValue, right: SettingValue): boolean {
  return typeof left === "object" && typeof right === "object" && left !== null && right !== null
    ? left.width === right.width && left.center.every((value, axis) => value === right.center[axis])
    : left === right;
}

/** `settings` with `setting` in its place; the combinations in the order of the table. */
function withSetting(settings: SavedViewSettings, setting: SavedViewSetting): SavedViewSettings {
  if (setting.setting === "scale") {
    return { ...settings, scale: setting.value };
  }
  if (setting.setting === "region") {
    const { scale, combinations } = settings;
    return { scale, ...regionField(setting.value), combinations };
  }
  return {
    ...settings,
    combinations: COMBINATIONS.flatMap(([, kind]) => {
      const id = kind === setting.kind ? setting.id : combinationOf(settings, kind);
      return id === null ? [] : [{ kind, id }];
    }),
  };
}

/** Whether `setting` is another value than `saved` has. */
function isNew(saved: SavedViewSettings, setting: SavedViewSetting): boolean {
  return !sameValue(valueIn(saved, setting), valueOf(setting));
}

/** Why no Saved View of `state` can have `setting`, in the kernel's words; `null` if one can. */
function settingRefusal(state: MockProjectState, setting: SavedViewSetting): string | null {
  if (setting.setting === "scale") {
    return Number.isFinite(setting.value) && setting.value > 0
      ? null
      : "invalid change: the scale of a Saved View must be a number above 0";
  }
  if (setting.setting === "region") {
    const region = setting.value;
    return region === null ||
      ([...region.center, region.width].every(Number.isFinite) && region.width > 0)
      ? null
      : "invalid change: the region of a Saved View must have a center and a width above 0";
  }
  const { kind, id } = setting;
  if (!COMBINATIONS.some(([, named]) => named === kind)) {
    return `invalid change: a Saved View names no ${labelOf(kind)}`;
  }
  return id === null || state.attributes[kind].some((entry) => entry.id === id)
    ? null
    : `invalid change: ${id} is no ${labelOf(kind)}`;
}

/** The first refusal of `settings`; `null` if a Saved View can have them all. */
function settingsRefusal(
  state: MockProjectState,
  settings: readonly SavedViewSetting[],
): string | null {
  for (const setting of settings) {
    const refusal = settingRefusal(state, setting);
    if (refusal !== null) {
      return refusal;
    }
  }
  return null;
}

/** The warnings of the Saved Views of `state` that name a combination it lacks, like the kernel. */
export function savedViewWarnings({ project, attributes }: MockProjectState): ProjectDiagnostic[] {
  return savedViews(project).flatMap(({ id, saved }) =>
    saved.combinations
      .filter(({ kind, id: named }) => !attributes[kind].some((entry) => entry.id === named))
      .map(({ kind, id: named }) => ({
        severity: "warning" as const,
        entityId: null,
        recordPath: savedViewRecordPath(id),
        message: `Saved View ${id} references missing ${labelOf(kind)} ${named}; the standard counts`,
        code: "combinationMissing",
      })),
  );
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
    if (!settings.some((setting) => isNew(savedView.saved, setting))) {
      return invalid(`invalid change: nothing of ${id} is unsaved`);
    }
    const changed = asSaved(savedView, settings.reduce(withSetting, savedView.saved));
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
 * The views of the open project in the session, like `ViewSessions` of the orchestrator: which
 * Saved Views are open (#583), and what was set of a view and is not saved (#581), by its ID: at
 * most one value per setting, each another than the saved one. A floor plan View has the
 * standards and takes combinations.
 */
export class MockViewSessions {
  readonly #unsaved = new Map<string, readonly SavedViewSetting[]>();
  #open: readonly string[] = [];

  /**
   * Shows the view `id` of `state` with `settings`, all or, with one it cannot have, none; the
   * core's message then.
   */
  set(state: MockProjectState, id: string, settings: readonly SavedViewSetting[]): string | null {
    const isSavedView = savedViews(state.project).some((savedView) => savedView.id === id);
    // Only a Saved View has a scale and a region.
    const ofSavedViewOnly = settings.some(({ setting }) => setting !== "combination");
    if (savedSettings(state.project, id) === null || (ofSavedViewOnly && !isSavedView)) {
      return `invalid change: ${id} is no Saved View`;
    }
    const refusal = settingsRefusal(state, settings);
    if (refusal !== null) {
      return refusal;
    }
    const others = this.#unsavedOf(id).filter(
      (other) => !settings.some((given) => keyOf(given) === keyOf(other)),
    );
    this.#unsaved.set(id, [...others, ...settings]);
    return null;
  }

  /** „Zurücksetzen“ of the view `id`. */
  reset(id: string): void {
    this.#unsaved.delete(id);
  }

  /** Opens the Saved View `id` of `project`; the core's message for one it cannot open. */
  open(project: ProjectState, id: string): string | null {
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    if (savedView === undefined) {
      return `invalid change: ${id} is no Saved View`;
    }
    if (storeyOf(project, savedView) === null) {
      return savedViewWithoutPlan(id);
    }
    if (!this.#open.includes(id)) {
      this.#open = [...this.#open, id];
    }
    return null;
  }

  /** Closes the Saved View `id` and forgets what is unsaved of it. */
  close(id: string): void {
    this.reset(id);
    this.#open = this.#open.filter((open) => open !== id);
  }

  /** „Saved View speichern“ of the Saved View `id` with what is unsaved of it. */
  save(id: string): MockChange {
    return saveSavedView(id, this.#unsavedOf(id));
  }

  /**
   * Goes over to `state`: forgets what was set of a view it no longer has, every value that is
   * the saved one now or that it cannot have any more, and closes a Saved View whose floor plan
   * is gone. What was set under the ID of a Storey goes to the View it has since (#579).
   */
  settle(state: MockProjectState): void {
    const { project } = state;
    for (const { id, storeyId } of views(project)) {
      const settings = storeyId === null ? undefined : this.#unsaved.get(storeyId);
      if (storeyId !== null && settings !== undefined) {
        this.#unsaved.delete(storeyId);
        this.#unsaved.set(id, this.#unsaved.get(id) ?? settings);
      }
    }
    for (const [id, settings] of [...this.#unsaved]) {
      const saved = savedSettings(project, id);
      const left =
        saved === null
          ? []
          : settings.filter(
              (setting) => settingRefusal(state, setting) === null && isNew(saved, setting),
            );
      if (left.length === 0) {
        this.#unsaved.delete(id);
      } else {
        this.#unsaved.set(id, left);
      }
    }
    this.#open = this.#open.filter((id) =>
      savedViews(project).some(
        (savedView) => savedView.id === id && storeyOf(project, savedView) !== null,
      ),
    );
  }

  /** What the floor plans of the project `state` are drawn with. */
  plans({ project, attributes }: MockProjectState): MockPlans {
    const storeys = new Map<string, MockPlanDisplay>();
    for (const { id, storeyId } of views(project)) {
      if (storeyId !== null && !storeys.has(storeyId)) {
        storeys.set(storeyId, displayOf(attributes, this.#shown(id, standardSettings())));
      }
    }
    for (const { id } of project.storeys) {
      if (!storeys.has(id)) {
        storeys.set(id, displayOf(attributes, this.#shown(id, standardSettings())));
      }
    }
    const open = this.#open.flatMap((viewId) => {
      const savedView = savedViews(project).find(({ id }) => id === viewId);
      const storeyId = savedView === undefined ? null : storeyOf(project, savedView);
      return savedView === undefined || storeyId === null
        ? []
        : [
            {
              viewId,
              storeyId,
              display: displayOf(attributes, this.#shown(viewId, savedView.saved)),
            },
          ];
    });
    return { storeys, open };
  }

  /** What the Saved View `id` of `state` is drawn with, open or not; the core's message without it. */
  display({ project, attributes }: MockProjectState, id: string): MockPlanDisplay | string {
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    return savedView === undefined
      ? `invalid change: ${id} is no Saved View`
      : displayOf(attributes, this.#shown(id, savedView.saved));
  }

  /** `project` with its Saved Views as they are shown. */
  shownIn(project: ProjectState): ProjectState {
    if (project.savedViews === undefined) {
      return project;
    }
    return {
      ...project,
      savedViews: project.savedViews.map((savedView) =>
        this.#unsavedOf(savedView.id).length === 0
          ? savedView
          : { ...savedView, shown: this.#shown(savedView.id, savedView.saved), unsaved: true },
      ),
    };
  }

  #unsavedOf(id: string): readonly SavedViewSetting[] {
    return this.#unsaved.get(id) ?? [];
  }

  /** What the view `id` with the settings `saved` is shown with. */
  #shown(id: string, saved: SavedViewSettings): SavedViewSettings {
    return this.#unsavedOf(id).reduce(withSetting, saved);
  }
}

/**
 * What the view `id` of `project` has saved, a floor plan View the standards, as does a Storey
 * that has no View yet (#579); `null` without it.
 */
function savedSettings(project: ProjectState, id: string): SavedViewSettings | null {
  const isStoreyWithoutView =
    project.storeys.some((storey) => storey.id === id) &&
    !views(project).some(({ storeyId }) => storeyId === id);
  if (
    isStoreyWithoutView ||
    views(project).some((view) => view.id === id && view.storeyId !== null)
  ) {
    return standardSettings();
  }
  return savedViews(project).find((savedView) => savedView.id === id)?.saved ?? null;
}

/** The Storey of `project` whose floor plan `savedView` shows; `null` if one of them is missing. */
function storeyOf(project: ProjectState, { viewId }: ProjectSavedView): string | null {
  const storeyId = views(project).find(({ id }) => id === viewId)?.storeyId;
  return project.storeys.find(({ id }) => id === storeyId)?.id ?? null;
}
