/*
 * The Saved Views of the mock (#580), like `saved_view.rs` in the kernel and `saved_views.rs` in
 * the orchestrator: each a Project Record of its own, `saved-views/<id>.json`, with the prefix
 * and counter `saved-view`. The mock keeps them in the project state like the Views, so
 * Rückgängig and the branches take them along, always as saved; what is set and not saved (#581)
 * and which are open (#583)
 * is in {@link MockViewSessions}, which the answers of the mock show. Own values (#594) instead of a
 * combination or the Override-Regeln are in `OwnSettings.ts`.
 */

import type {
  CadAttributeKind,
  ChangeResult,
  DisplayStyle,
  ErrorMessage,
  NewSavedView,
  OwnSettings,
  ProjectDiagnostic,
  ProjectIdAlias,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  Result,
  SavedViewSetting,
  SavedViewSettings,
  ViewCombination,
  ViewRegion,
} from "../BackendClient";
import type { JsonValue } from "../bindings";
import {
  MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import { changeCadAttributes } from "./changes/ChangeCadAttributes";
import { layerStates, type MockLayerStates } from "./LayerStates";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "./MockProject";
import { mockModelViewOptions } from "./ModelViewOptions";
import { mockNewKindValues } from "./OpeningTypes";
import { mockRuleDisplay, NO_OVERRIDES, type MockRuleDisplay } from "./OverrideRules";
import {
  answeredOwn,
  editedOwn,
  labelOf,
  noOwnValues,
  ownDiagnostics,
  ownEntries,
  ownOfRecord,
  ownRecord,
  ownSettings,
} from "./OwnSettings";
import { mockRenovationFilter } from "./RenovationFilter";
import { views } from "./Views";

/** The ID prefix of a Saved View and its counter. */
export const SAVED_VIEW_PREFIX = "saved-view";

/** The scale of a Saved View whose record has none, like the kernel. */
const STANDARD_SCALE = 100;

/** Where a record has its choice of a kind: the ID of an entry, or own values (#594). */
type Choice = readonly [reference: string, own: string, kind: CadAttributeKind];

/**
 * The fields of a record that name a combination or have its own values, with its kind, like the
 * kernel's table; a further combination is a row here.
 */
const COMBINATIONS: readonly Choice[] = [
  ["penSetRef", "penSet", "penSet"],
  ["layerCombinationRef", "layerCombination", "layerCombination"],
  ["renovationFilterRef", "renovationFilter", "renovationFilter"],
  ["modelViewOptionsRef", "modelViewOptions", "modelViewOptions"],
];

/** The fields of a record with the IDs of its Override-Regeln (#593) or with its own rules. */
const OVERRIDE_RULES: Choice = ["overrideRuleRefs", "overrideRules", "overrideRule"];

/** Everything a Saved View names or has own values of, in the order it has them. */
const CHOICES: readonly Choice[] = [...COMBINATIONS, OVERRIDE_RULES];

/** The fields of a record of which it has only one, for the merge. */
export const EXCLUSIVE_FIELDS: readonly (readonly [string, string])[] = CHOICES.map(
  ([reference, own]) => [reference, own],
);

/** What a floor plan is drawn with, like `PlanDisplay` of the core. */
export interface MockPlanDisplay {
  /** The Pen Set named, `null` for the standard. */
  readonly penSetId: string | null;
  /** The own Pen Set of a Saved View (#594), which goes before. */
  readonly ownPenSet?: MockAttributeEntry;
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
    ownPenSet: ownEntriesOf(settings, "penSet")?.[0],
    layers: layerStates(appliedEntry(attributes, settings, "layerCombination")),
    renovation: appliedEntry(attributes, settings, "renovationFilter"),
    options: appliedEntry(attributes, settings, "modelViewOptions"),
    rules: mockRuleDisplay(attributes, appliedRules(attributes, settings), aliases),
    style: styleOf(settings),
  };
}

/** The own values of `kind` in `settings` (#594); `undefined` without. */
function ownOf({ own = [] }: SavedViewSettings, kind: CadAttributeKind): OwnSettings | undefined {
  return own.find((settings) => settings.kind === kind);
}

/** The entries the own values of `kind` in `settings` stand for; `undefined` without. */
function ownEntriesOf(
  settings: SavedViewSettings,
  kind: CadAttributeKind,
): MockAttributeEntry[] | undefined {
  const own = ownOf(settings, kind);
  return own && ownEntries(own);
}

/**
 * The combination of `kind` a view with `settings` is shown with: its own values, the entry it
 * names or the standard; `undefined` for no Layer Combination.
 */
function appliedEntry(
  attributes: MockAttributes,
  settings: SavedViewSettings,
  kind: CadAttributeKind,
): MockAttributeEntry | undefined {
  const own = ownEntriesOf(settings, kind);
  if (own !== undefined) {
    return own[0];
  }
  const id = combinationOf(settings, kind);
  switch (kind) {
    case "renovationFilter":
      return mockRenovationFilter(attributes, id);
    case "modelViewOptions":
      return mockModelViewOptions(attributes, id);
    default: {
      const named = attributes[kind].find((entry) => entry.id === id);
      return named ?? (kind === "layerCombination" ? undefined : attributes[kind][0]);
    }
  }
}

/** The Override-Regeln a view with `settings` is drawn with: its own or those it names. */
function appliedRules(
  attributes: MockAttributes,
  settings: SavedViewSettings,
): readonly MockAttributeEntry[] {
  return (
    ownEntriesOf(settings, "overrideRule") ??
    rulesOf(settings).flatMap((id) => attributes.overrideRule.find((rule) => rule.id === id) ?? [])
  );
}

/**
 * What the Storey below is drawn with where it shines through the floor plan drawn with `display`,
 * like the core: as that shows its own, but without the View Overrides of the Storey below, if it
 * `hasOverrides` (#591); `null` if its own floor plan, drawn with `own`, is drawn so already.
 */
export function displayBelow(
  display: MockPlanDisplay,
  own: MockPlanDisplay,
  hasOverrides: boolean,
): MockPlanDisplay | null {
  const below = hasOverrides
    ? { ...display, rules: { ...display.rules, viewOverrides: false } }
    : display;
  const text = ({ layers, ...others }: MockPlanDisplay) =>
    JSON.stringify([
      layers && [...layers],
      others.penSetId,
      others.ownPenSet,
      others.renovation,
      others.options,
      others.rules,
      others.style,
    ]);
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
  const references = COMBINATIONS.flatMap(([field, , kind]) => {
    const id = combinationOf(saved, kind);
    return id === null ? [] : [[field, id] as const];
  });
  const own = CHOICES.flatMap(([, field, kind]) => {
    const values = ownOf(saved, kind);
    return values === undefined ? [] : [[field, ownRecord(values)] as const];
  });
  return {
    name,
    viewRef: viewId,
    scale: saved.scale,
    ...regionField(saved.region ?? null),
    ...Object.fromEntries(references),
    ...(rulesOf(saved).length === 0 ? {} : { [OVERRIDE_RULES[0]]: [...rulesOf(saved)] }),
    ...Object.fromEntries(own),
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
  const own = CHOICES.flatMap(([, field, kind]) =>
    field in references ? [ownOfRecord(kind, references[field] as JsonValue)] : [],
  );
  const combinations = COMBINATIONS.flatMap(([field, , kind]) => {
    const named = references[field];
    return typeof named === "string" ? [{ kind, id: named }] : [];
  });
  const rules = references[OVERRIDE_RULES[0]];
  const others = [
    { setting: "region" as const, value: region ?? null },
    { setting: "overrideRules" as const, ids: Array.isArray(rules) ? (rules as string[]) : [] },
    { setting: "style" as const, value: display?.style ?? "hiddenLine" },
  ].reduce(withSetting, standardSettings());
  return asSaved(
    { id, name: name ?? "", viewId: viewRef ?? null },
    {
      ...others,
      scale: scale ?? STANDARD_SCALE,
      combinations,
      ...(own.length === 0 ? {} : { own }),
    },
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
 * and the other settings of the plan shown, also own values `own` (#594), the next ID of the
 * counter `saved-view`. A name of only
 * spaces, an ID that is no View and a setting it cannot have are an invalid change, in the kernel's
 * words.
 */
export function createSavedView(
  {
    viewId,
    name,
    scale,
    region = null,
    combinations = [],
    overrideRules = [],
    displayStyle = "hiddenLine",
  }: NewSavedView,
  own: readonly OwnSettings[] = [],
): MockChange {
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
      own.reduce(withOwn, settings.reduce(withSetting, standardSettings())),
    );
    const errors = ownErrors(created, state.attributes);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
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
  switch (setting.setting) {
    case "combination":
    case "own":
      // Naming an entry and own values are two ways of the same.
      return setting.kind;
    case "overrideRules":
      return "overrideRule";
    default:
      return setting.setting;
  }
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
      return JSON.stringify([
        combinationOf(settings, setting.kind),
        ownOf(settings, setting.kind) ?? null,
      ]);
    case "overrideRules":
      return JSON.stringify([rulesOf(settings), ownOf(settings, "overrideRule") ?? null]);
    case "own":
      return JSON.stringify(ownOf(settings, setting.kind) ?? null);
    case "style":
      return styleOf(settings);
  }
}

/** `settings` with the own values `own` instead of the entry or the rules it named (#594). */
function withOwn(settings: SavedViewSettings, own: OwnSettings): SavedViewSettings {
  const { overrideRules, ...others } = withoutOwn(settings, own.kind);
  const all = [...(others.own ?? []), own];
  return {
    ...others,
    ...(overrideRules === undefined || own.kind === "overrideRule" ? {} : { overrideRules }),
    combinations: others.combinations.filter(({ kind }) => kind !== own.kind),
    own: CHOICES.flatMap(([, , kind]) => all.filter((settings) => settings.kind === kind)),
  };
}

/** `settings` without own values of `kind`. */
function withoutOwn(
  { own = [], ...settings }: SavedViewSettings,
  kind: CadAttributeKind,
): SavedViewSettings {
  const left = own.filter((settings) => settings.kind !== kind);
  return left.length === 0 ? settings : { ...settings, own: left };
}

/**
 * `settings` with `setting` in its place: the combinations in the order of the table, each
 * Override-Regel once; no rule and the standard style are left out, like in the core. Own values
 * are all of them here, see {@link editedOwn}.
 */
function withSetting(before: SavedViewSettings, setting: SavedViewSetting): SavedViewSettings {
  if (setting.setting === "own") {
    return withOwn(before, setting);
  }
  const settings =
    setting.setting === "combination"
      ? withoutOwn(before, setting.kind)
      : setting.setting === "overrideRules"
        ? withoutOwn(before, "overrideRule")
        : before;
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
        combinations: COMBINATIONS.flatMap(([, , kind]) => {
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
  // Own values were checked as they were edited, see `editedOwn`.
  if (setting.setting === "style" || setting.setting === "own") {
    return null;
  }
  if (setting.setting === "overrideRules") {
    const missing = setting.ids.find((id) => !hasEntry(state.attributes, "overrideRule", id));
    return missing === undefined
      ? null
      : `invalid change: ${missing} is no ${labelOf("overrideRule")}`;
  }
  const { kind, id } = setting;
  if (!COMBINATIONS.some(([, , named]) => named === kind)) {
    return namesNo(kind);
  }
  return id === null || hasEntry(state.attributes, kind, id)
    ? null
    : `invalid change: ${id} is no ${labelOf(kind)}`;
}

/** The kernel's error for a `kind` a Saved View cannot name. */
function namesNo(kind: CadAttributeKind): string {
  return `invalid change: a Saved View names no ${labelOf(kind)}`;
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
 * lacks, and those of its own values (#594), like the kernel.
 */
export function savedViewWarnings({ project, attributes }: MockProjectState): ProjectDiagnostic[] {
  return savedViews(project).flatMap((savedView) => [
    ...ownDiagnosticsOf(savedView, attributes).filter(({ severity }) => severity === "warning"),
    ...missingWarnings(savedView, attributes),
  ]);
}

/** The Validation Errors of the own values of the Saved Views of `project` (#594). */
export function savedViewErrors(
  project: ProjectState,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  return savedViews(project).flatMap((savedView) => ownErrors(savedView, attributes));
}

/** The Validation Errors of the own values `savedView` has saved. */
function ownErrors(savedView: ProjectSavedView, attributes: MockAttributes): ProjectDiagnostic[] {
  return ownDiagnosticsOf(savedView, attributes).filter(({ severity }) => severity === "error");
}

/** What the validation says of the own values `savedView` has saved. */
function ownDiagnosticsOf(
  { id, saved }: ProjectSavedView,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  return CHOICES.flatMap(([, field, kind]) => {
    const own = ownOf(saved, kind);
    const record = { id, recordPath: savedViewRecordPath(id) };
    return own === undefined ? [] : ownDiagnostics(own, field, record, attributes);
  });
}

/** The warnings of the entries `savedView` names that `attributes` lacks. */
function missingWarnings(
  { id, saved }: ProjectSavedView,
  attributes: MockAttributes,
): ProjectDiagnostic[] {
  return [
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
      entityId: id,
      recordPath: savedViewRecordPath(id),
      message: `Saved View ${id} references missing ${labelOf(kind)} ${named}; ${effect}`,
      code: "combinationMissing",
    }));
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
    const errors = ownErrors(changed, state.attributes);
    return errors.length > 0
      ? blockedBy(errors)
      : changedTo({ ...state, project: withSavedView(project, changed) });
  };
}

/** `project` with `changed` in the place of the Saved View with its ID. */
function withSavedView<Project extends ProjectState>(
  project: Project,
  changed: ProjectSavedView,
): Project {
  const all = savedViews(project).map((other) => (other.id === changed.id ? changed : other));
  return { ...project, savedViews: all };
}

/**
 * „Eigene Einstellungen“ (#594) like the core: the Saved View `id`, shown with `shown`, gets own
 * values of `kind`, those it is shown with: of its combination, for no Layer Combination the
 * Layers as they are, or of its Override-Regeln. An ID that is no Saved View (`shown` is `null`),
 * a kind it cannot have and one it has own values of are an invalid change.
 */
function useOwnSettings(
  id: string,
  kind: CadAttributeKind,
  shown: SavedViewSettings | null,
): MockChange {
  return (state, numbers) => {
    if (shown === null) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    if (!CHOICES.some(([, , named]) => named === kind)) {
      return invalid(namesNo(kind));
    }
    if (ownOf(shown, kind) !== undefined) {
      const label = labelOf(kind);
      return invalid(`invalid change: the Saved View has own values of the ${label} already`);
    }
    const { attributes } = state;
    const entries =
      kind === "overrideRule"
        ? appliedRules(attributes, shown).map(({ values }) => values)
        : [
            appliedEntry(attributes, shown, kind)?.values ?? mockNewKindValues(kind, attributes),
          ];
    const own = ownSettings(kind, entries);
    return saveSavedView(id, [{ setting: "own", ...own }])(state, numbers);
  };
}

/**
 * „Als Kombination speichern…“ (#594) like the core: the own values of `kind` that the Saved View
 * `id` is shown with (`shown`) become an entry of the project with the name in `names`, the
 * Override-Regeln one each, and the Saved View names them instead.
 */
function saveAsCombination(
  id: string,
  kind: CadAttributeKind,
  names: readonly string[],
  shown: SavedViewSettings | null,
): MockChange {
  return (state, numbers) => {
    const savedView = savedViews(state.project).find((savedView) => savedView.id === id);
    if (savedView === undefined || shown === null) {
      return invalid(`invalid change: ${id} is no Saved View`);
    }
    const own = ownOf(shown, kind);
    if (ownOf(savedView.saved, kind) === undefined || own === undefined) {
      return invalid(noOwnValues(kind));
    }
    const label = labelOf(kind);
    const entries = ownEntries(own);
    if (entries.length === 0 || entries.length !== names.length) {
      return invalid(
        `invalid change: ${names.length} names for ${entries.length} new ${label}`,
      );
    }
    if (names.some((name) => name.trim() === "")) {
      return invalid(`invalid change: a new ${label} needs a name`);
    }
    const marker = Object.keys(MOCK_PEN_SET_COLORED_BY_RENOVATION_STATUS)[0];
    const outcome = changeCadAttributes(
      entries.map(({ values }, index) => ({
        action: "create",
        kind,
        settings: Object.entries({ ...values, name: names[index] })
          .filter(([key, value]) => key !== marker && value !== null)
          .map(([key, value]) => ({ key, value })),
      })),
    )(state, numbers);
    if (outcome.status !== "changed") {
      return outcome;
    }
    const { attributes, project } = outcome.state;
    const before = attributes[kind].slice(0, -entries.length);
    const created = attributes[kind].slice(-entries.length).map((entry, index) => ({
      ...entry,
      values: { ...entries[index].values, ...entry.values },
    }));
    const setting: SavedViewSetting =
      kind === "overrideRule"
        ? { setting: "overrideRules", ids: created.map((entry) => entry.id) }
        : { setting: "combination", kind, id: created[0].id };
    return {
      ...outcome,
      state: {
        ...outcome.state,
        attributes: { ...attributes, [kind]: [...before, ...created] },
        project: withSavedView(project, asSaved(savedView, withSetting(savedView.saved, setting))),
      },
    };
  };
}

/** What a change of the mock answers. */
type Answer = Result<ChangeResult, ErrorMessage>;

/** Makes a change of the open project. */
type Apply = (change: MockChange) => Answer;

/**
 * The ID the view `id`, a View or a Saved View, has in `project`, whose entities are also known by
 * `aliases`, like the core's `view_id_in`: the Main ID it got in a merge, or the Branch ID it still
 * has in a branch not updated since; for a Storey that has its View meanwhile (#579), that View.
 */
export function viewIdIn(
  project: ProjectState,
  aliases: readonly ProjectIdAlias[],
  id: string,
): string {
  const isView = (id: string) =>
    [...views(project), ...savedViews(project)].some((view) => view.id === id);
  if (isView(id)) {
    return id;
  }
  const other = aliases
    .filter(({ earlier, current }) => earlier === id || current === id)
    .flatMap(({ earlier, current }) => [current, earlier])
    .find(isView);
  return other ?? views(project).find(({ storeyId }) => storeyId === id)?.id ?? id;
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
   * Shows the view `id` of `state` with the settings `given`, one after the other, all or, with one
   * it cannot have, none; the core's message then.
   */
  set(state: MockProjectState, id: string, given: readonly SavedViewSetting[]): string | null {
    const saved = savedSettings(state.project, id);
    const isSavedView = savedViews(state.project).some((savedView) => savedView.id === id);
    // Only a Saved View has a scale and a region.
    const ofSavedViewOnly = given.some(
      ({ setting }) => setting === "scale" || setting === "region",
    );
    if (saved === null || (ofSavedViewOnly && !isSavedView)) {
      return `invalid change: ${id} is no Saved View`;
    }
    let shown = this.#shown(id, saved);
    let settings = this.#unsavedOf(id);
    for (const one of given) {
      let setting = one;
      if (one.setting === "own") {
        const own = editedOwn(ownOf(shown, one.kind), one.kind, one.entries, state.attributes);
        if (typeof own === "string") {
          return own;
        }
        setting = { setting: "own", ...own };
      }
      const refusal = settingRefusal(state, setting);
      if (refusal !== null) {
        return refusal;
      }
      shown = withSetting(shown, setting);
      settings = [...settings.filter((other) => keyOf(other) !== keyOf(setting)), setting];
    }
    this.#unsaved.set(id, settings);
    return null;
  }

  /** The own values the Saved View `id` of `project` is shown with; the core's message without it. */
  ownOf(project: ProjectState, id: string): readonly OwnSettings[] | string {
    const shown = this.#shownSavedView(project, id);
    return shown === null ? `invalid change: ${id} is no Saved View` : (shown.own ?? []);
  }

  /** „Eigene Einstellungen“ (#594), see {@link useOwnSettings}; made by `apply`. */
  useOwn(project: ProjectState, id: string, kind: CadAttributeKind, apply: Apply): Answer {
    const change = useOwnSettings(id, kind, this.#shownSavedView(project, id));
    return this.#applyToKind(id, kind, () => apply(change));
  }

  /** „Als Kombination speichern…“ (#594), see {@link saveAsCombination}; made by `apply`. */
  saveAsCombination(
    project: ProjectState,
    id: string,
    kind: CadAttributeKind,
    names: readonly string[],
    apply: Apply,
  ): Answer {
    const change = saveAsCombination(id, kind, names, this.#shownSavedView(project, id));
    return this.#applyToKind(id, kind, () => apply(change));
  }

  /**
   * What `apply` answers, which writes what the Saved View `id` is shown with of `kind`: accepted,
   * nothing of `kind` is unsaved any more; otherwise what was set stays.
   */
  #applyToKind(id: string, kind: CadAttributeKind, apply: () => Answer): Answer {
    const unsaved = this.#unsaved.get(id);
    if (unsaved !== undefined) {
      this.#unsaved.set(
        id,
        unsaved.filter((setting) => keyOf(setting) !== kind),
      );
    }
    const answer = apply();
    const accepted = answer.status === "ok" && answer.data.status === "accepted";
    if (!accepted && unsaved !== undefined) {
      this.#unsaved.set(id, unsaved);
    }
    return answer;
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
   * Gives every view the ID `idNow` names for its ID, with what is unsaved of it; an open Saved
   * View stays open. What is set under the new ID already counts.
   */
  rename(idNow: (id: string) => string): void {
    const renamed = [...this.#unsaved].filter(([id]) => idNow(id) !== id);
    renamed.forEach(([id]) => this.#unsaved.delete(id));
    for (const [id, settings] of renamed) {
      this.#unsaved.set(idNow(id), this.#unsaved.get(idNow(id)) ?? settings);
    }
    this.#open = [...new Set(this.#open.map(idNow))];
  }

  /**
   * The Saved Views of `project` with something unsaved that `other`, whose entities are also
   * known by `aliases`, does not have, by ID, like `unsaved_lost_at_commit` of the core.
   */
  lostIn(
    project: ProjectState,
    other: ProjectState,
    aliases: readonly ProjectIdAlias[],
  ): string[] {
    const has = ({ id }: ProjectSavedView) =>
      savedViews(other).some((savedView) => savedView.id === viewIdIn(other, aliases, id));
    return savedViews(project)
      .filter((savedView) => this.#unsavedOf(savedView.id).length > 0 && !has(savedView))
      .map(({ id }) => id)
      .sort();
  }

  /**
   * Goes over to `state`: forgets what was set of a view it no longer has, every value that is
   * the saved one now or that it cannot have any more, and closes a Saved View whose floor plan
   * is gone. A view that has another ID in `state`, by `aliases` or because its Storey got its
   * View, keeps all of it ({@link viewIdIn}, #579).
   */
  settle(state: MockProjectState, aliases: readonly ProjectIdAlias[]): void {
    const { project } = state;
    this.rename((id) => viewIdIn(project, aliases, id));
    for (const [id, settings] of [...this.#unsaved]) {
      const saved = savedSettings(project, id);
      const left =
        saved === null
          ? []
          : settings
              .flatMap((setting) => leftIn(state, setting) ?? [])
              // Own values are edited only while it has some of the kind (#594).
              .filter(
                (setting) =>
                  setting.setting !== "own" || ownOf(saved, setting.kind) !== undefined,
              )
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
            savedViews: savedViews
              .map((savedView) =>
                chosen(savedView.id)
                  ? {
                      ...savedView,
                      shown: this.#shown(savedView.id, savedView.saved),
                      unsaved: true,
                    }
                  : savedView,
              )
              .map((savedView) => ({
                ...savedView,
                saved: answered(savedView.saved),
                shown: answered(savedView.shown),
              })),
          }),
    };
  }

  /** What the Saved View `id` of `project` is shown with; `null` without it. */
  #shownSavedView(project: ProjectState, id: string): SavedViewSettings | null {
    const savedView = savedViews(project).find((savedView) => savedView.id === id);
    return savedView === undefined ? null : this.#shown(id, savedView.saved);
  }

  #unsavedOf(id: string): readonly SavedViewSetting[] {
    return this.#unsaved.get(id) ?? [];
  }

  /** What the view `id` with the settings `saved` is shown with. */
  #shown(id: string, saved: SavedViewSettings): SavedViewSettings {
    return this.#unsavedOf(id).reduce(withSetting, saved);
  }
}

/** `settings` as the core answers them, see {@link answeredOwn}. */
function answered(settings: SavedViewSettings): SavedViewSettings {
  return settings.own === undefined
    ? settings
    : { ...settings, own: settings.own.map(answeredOwn) };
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
