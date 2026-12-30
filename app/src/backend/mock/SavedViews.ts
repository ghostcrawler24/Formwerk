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
  DisplayStyle,
  NewSavedView,
  ProjectDiagnostic,
  ProjectIdAlias,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  SavedViewSettings,
  ViewCombination,
  ViewRegion,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import { MOCK_ATTRIBUTE_KINDS, type MockAttributeEntry, type MockAttributes } from "./Attributes";
import { layerStates, type MockLayerStates } from "./LayerStates";
import {
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "./MockProject";
import { mockModelViewOptions } from "./ModelViewOptions";
import { mockRuleDisplay, NO_OVERRIDES, type MockRuleDisplay } from "./OverrideRules";
import { mockRenovationFilter } from "./RenovationFilter";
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
  ["renovationFilterRef", "renovationFilter"],
  ["modelViewOptionsRef", "modelViewOptions"],
];

/** The field of a record with the IDs of its Override-Regeln (#593). */
const OVERRIDE_RULES = "overrideRuleRefs";

/** What a floor plan is drawn with, like `PlanDisplay` of the core. */
export interface MockPlanDisplay {
  /** The Pen Set named, `null` for the standard. */
  readonly penSetId: string | null;
  /** What the Layer Combination named says of the Layers (#599), `null` for them as they are. */
  readonly layers: MockLayerStates | null;
  /** The Umbau-Filter that applies (#593); without one everything is shown, as in a merge. */
  readonly renovation?: MockAttributeEntry;
  /** The Modellansichtsoptionen that apply (#593); without any everything is drawn in detail. */
  readonly options?: MockAttributeEntry;
  /** The Override-Regeln that draw (#593), and whether the View Overrides do (#591). */
  readonly rules: MockRuleDisplay;
  /** The style (#593). */
  readonly style: DisplayStyle;
}

/** What the floor plans of an answer are drawn with (#583), like `PlanViews` of the core. */
export interface MockPlans {
  /** Of a Storey missing in `storeys`, e.g. of one that only a commit has. */
  readonly standard: MockPlanDisplay;
  /** Of each Storey, by its ID. */
  readonly storeys: ReadonlyMap<string, MockPlanDisplay>;
  /** The open Saved Views, in the order they were opened. */
  readonly open: readonly {
    readonly viewId: string;
    readonly storeyId: string;
    readonly display: MockPlanDisplay;
  }[];
}

/** Every floor plan with everything shown and no Saved View open, for a merge. */
export const MERGE_PLANS: MockPlans = {
  standard: { penSetId: null, layers: null, rules: NO_OVERRIDES, style: "hiddenLine" },
  storeys: new Map(),
  open: [],
};

/** What a view with `settings` is drawn with in the project with `attributes`. */
function displayOf(
  attributes: MockAttributes,
  aliases: readonly ProjectIdAlias[],
  settings: SavedViewSettings,
): MockPlanDisplay {
  return {
    penSetId: combinationOf(settings, "penSet"),
    layers: layerStates(attributes, combinationOf(settings, "layerCombination")),
    renovation: mockRenovationFilter(attributes, combinationOf(settings, "renovationFilter")),
    options: mockModelViewOptions(attributes, combinationOf(settings, "modelViewOptions")),
    rules: mockRuleDisplay(attributes, rulesOf(settings), aliases),
    style: styleOf(settings),
  };
}

/**
 * What the Storey below that of a Saved View drawn with `display` is drawn with where it shines
 * through, like the core: as the view shows its own, with the Pen Set of its own floor plan
 * `own`; `null` if that floor plan is drawn so already.
 */
export function displayBelow(
  display: MockPlanDisplay,
  own: MockPlanDisplay,
): MockPlanDisplay | null {
  const below = { ...display, penSetId: own.penSetId };
  const text = ({ layers, renovation, options, rules, style }: MockPlanDisplay) =>
    JSON.stringify([layers && [...layers], renovation, options, rules, style]);
  return text(below) === text(own) ? null : below;
}

/** The IDs of the Override-Regeln of `settings`, in their order. */
function rulesOf({ overrideRules = [] }: SavedViewSettings): readonly string[] {
  return overrideRules;
}

/** The style of `settings`. */
function styleOf({ displayStyle = "hiddenLine" }: SavedViewSettings): DisplayStyle {
  return displayStyle;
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
 * A Saved View at 1:`scale` with `combinations` and `others`, e.g. its region or its style, as the
 * project has it, with nothing unsaved.
 */
export function mockSavedView(
  id: string,
  name: string,
  viewId: string | null,
  scale: number,
  combinations: ViewCombination[] = [],
  others: Omit<SavedViewSettings, "scale" | "combinations"> = {},
): ProjectSavedView {
  return asSaved({ id, name, viewId }, { scale, combinations, ...others });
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
    ...(rulesOf(saved).length === 0 ? {} : { [OVERRIDE_RULES]: [...rulesOf(saved)] }),
    ...(styleOf(saved) === "hiddenLine" ? {} : { display: { style: styleOf(saved) } }),
  };
}

/**
 * The Saved View `id` of its record `record` as {@link savedViewRecord} gives it, e.g. as the
 * merge makes it.
 */
export function savedViewOf(id: string, record: JsonValue): ProjectSavedView {
  const { name, viewRef, scale, region, display, ...references } = record as {
    name?: string;
    viewRef?: string | null;
    scale?: number;
    region?: ViewRegion;
    display?: { style?: DisplayStyle };
  } & Record<string, unknown>;
  const combinations = COMBINATIONS.flatMap(([field, kind]) => {
    const named = references[field];
    return typeof named === "string" ? [{ kind, id: named }] : [];
  });
  const rules = references[OVERRIDE_RULES];
  const others = [
    { setting: "region" as const, value: region ?? null },
    { setting: "overrideRules" as const, ids: Array.isArray(rules) ? (rules as string[]) : [] },
    { setting: "style" as const, value: display?.style ?? "hiddenLine" },
  ].reduce(withSetting, standardSettings());
  return asSaved(
    { id, name: name ?? "", viewId: viewRef ?? null },
    { ...others, scale: scale ?? STANDARD_SCALE, combinations },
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
 * and the other settings of the plan shown, the next ID of the counter `saved-view`. A name of only
 * spaces, an ID that is no View and a setting it cannot have are an invalid change, in the kernel's
 * words.
 */
export function createSavedView({
  viewId,
  name,
  scale,
  region = null,
  combinations = [],
  overrideRules = [],
  displayStyle = "hiddenLine",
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
      { setting: "overrideRules", ids: overrideRules },
      { setting: "style", value: displayStyle },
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

/** What `settings` have where `setting` sets something, to compare. */
function valueIn(settings: SavedViewSettings, setting: SavedViewSetting): number | string | null {
  switch (setting.setting) {
    case "scale":
      return settings.scale;
    case "region": {
      const region = settings.region ?? null;
      return region === null ? null : JSON.stringify([...region.center, region.width]);
    }
    case "combination":
      return combinationOf(settings, setting.kind);
    case "overrideRules":
      return JSON.stringify(rulesOf(settings));
    case "style":
      return styleOf(settings);
  }
}

/**
 * `settings` with `setting` in its place: the combinations in the order of the table, each
 * Override-Regel once; no rule and the standard style are left out, like in the core.
 */
function withSetting(settings: SavedViewSettings, setting: SavedViewSetting): SavedViewSettings {
  const { region, overrideRules, displayStyle, ...others } = settings;
  const withRegion = regionField(region ?? null);
  const withRules = overrideRules === undefined ? {} : { overrideRules };
  const withStyle = displayStyle === undefined ? {} : { displayStyle };
  switch (setting.setting) {
    case "scale":
      return { ...settings, scale: setting.value };
    case "region":
      return { ...others, ...regionField(setting.value), ...withRules, ...withStyle };
    case "combination":
      return {
        ...settings,
        combinations: COMBINATIONS.flatMap(([, kind]) => {
          const id = kind === setting.kind ? setting.id : combinationOf(settings, kind);
          return id === null ? [] : [{ kind, id }];
        }),
      };
    case "overrideRules": {
      const ids = [...new Set(setting.ids)];
      return {
        ...others,
        ...withRegion,
        ...(ids.length === 0 ? {} : { overrideRules: ids }),
        ...withStyle,
      };
    }
    case "style":
      return {
        ...others,
        ...withRegion,
        ...withRules,
        ...(setting.value === "hiddenLine" ? {} : { displayStyle: setting.value }),
      };
  }
}

/** Whether `setting` is another value than `saved` has. */
function isNew(saved: SavedViewSettings, setting: SavedViewSetting): boolean {
  return valueIn(saved, setting) !== valueIn(withSetting(saved, setting), setting);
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
  if (setting.setting === "style") {
    return null;
  }
  if (setting.setting === "overrideRules") {
    const missing = setting.ids.find((id) => !hasEntry(state.attributes, "overrideRule", id));
    return missing === undefined
      ? null
      : `invalid change: ${missing} is no ${labelOf("overrideRule")}`;
  }
  const { kind, id } = setting;
  if (!COMBINATIONS.some(([, named]) => named === kind)) {
    return `invalid change: a Saved View names no ${labelOf(kind)}`;
  }
  return id === null || hasEntry(state.attributes, kind, id)
    ? null
    : `invalid change: ${id} is no ${labelOf(kind)}`;
}

/** Whether the project with `attributes` has the entry `id` of `kind`. */
function hasEntry(attributes: MockAttributes, kind: CadAttributeKind, id: string): boolean {
  return attributes[kind].some((entry) => entry.id === id);
}

/** `setting` as far as `state` has what it names, like the core; `null` if it cannot have it. */
function leftIn(state: MockProjectState, setting: SavedViewSetting): SavedViewSetting | null {
  if (setting.setting === "overrideRules") {
    const ids = setting.ids.filter((id) => hasEntry(state.attributes, "overrideRule", id));
    return { ...setting, ids };
  }
  return settingRefusal(state, setting) === null ? setting : null;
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

/**
 * The warnings of the Saved Views of `state` that name a combination or an Override-Regel it
 * lacks, like the kernel.
 */
export function savedViewWarnings({ project, attributes }: MockProjectState): ProjectDiagnostic[] {
  return savedViews(project).flatMap(({ id, saved }) =>
    [
      ...saved.combinations.map((named) => ({ ...named, effect: "the standard counts" })),
      ...rulesOf(saved).map((rule) => ({
        kind: "overrideRule" as const,
        id: rule,
        effect: "it is drawn without it",
      })),
    ]
      .filter(({ kind, id: named }) => !hasEntry(attributes, kind, named))
      .map(({ kind, id: named, effect }) => ({
        severity: "warning" as const,
        entityId: null,
        recordPath: savedViewRecordPath(id),
        message: `Saved View ${id} references missing ${labelOf(kind)} ${named}; ${effect}`,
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
 * standards and takes every setting but the scale and the region.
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
    const ofSavedViewOnly = settings.some(
      ({ setting }) => setting === "scale" || setting === "region",
    );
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
          : settings
              .flatMap((setting) => leftIn(state, setting) ?? [])
              .filter((setting) => isNew(saved, setting));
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

  /**
   * What the floor plans of the project `state` are drawn with, whose objects are also known by
   * `aliases`.
   */
  plans({ project, attributes }: MockProjectState, aliases: readonly ProjectIdAlias[]): MockPlans {
    const standard = displayOf(attributes, aliases, standardSettings());
    const storeys = new Map<string, MockPlanDisplay>();
    // The first View of a Storey counts; until it has one (#579), the Storey itself.
    const plans = [...views(project), ...project.storeys.map(({ id }) => ({ id, storeyId: id }))];
    for (const { id, storeyId } of plans) {
      if (storeyId !== null && !storeys.has(storeyId)) {
        const chosen = this.#unsavedOf(id).length > 0;
        storeys.set(
          storeyId,
          chosen
            ? displayOf(attributes, aliases, this.#shown(id, standardSettings()))
            : standard,
        );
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
              display: displayOf(attributes, aliases, this.#shown(viewId, savedView.saved)),
            },
          ];
    });
    return { standard, storeys, open };
  }

  /** What the Saved View `id` of `state` is drawn with, open or not; the core's message without it. */
  display(
    { project, attributes }: MockProjectState,
    id: string,
    aliases: readonly ProjectIdAlias[],
  ): MockPlanDisplay | string {
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    return savedView === undefined
      ? `invalid change: ${id} is no Saved View`
      : displayOf(attributes, aliases, this.#shown(id, savedView.saved));
  }

  /** `project` with its floor plans and Saved Views as they are shown. */
  shownIn(project: ProjectState): ProjectState {
    const { storeys, views, savedViews } = project;
    const chosen = (id: string) => this.#unsavedOf(id).length > 0;
    const planShown = <Plan extends { readonly id: string }>(plan: Plan): Plan =>
      chosen(plan.id) ? { ...plan, shown: this.#shown(plan.id, standardSettings()) } : plan;
    return {
      ...project,
      storeys: storeys.map(planShown),
      ...(views === undefined
        ? {}
        : { views: views.map(planShown) }),
      ...(savedViews === undefined
        ? {}
        : {
            savedViews: savedViews.map((savedView) =>
              chosen(savedView.id)
                ? { ...savedView, shown: this.#shown(savedView.id, savedView.saved), unsaved: true }
                : savedView,
            ),
          }),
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
