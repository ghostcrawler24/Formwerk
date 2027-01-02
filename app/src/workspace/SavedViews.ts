import type {
  CadAttributeKind,
  DisplayStyle,
  OwnSettings,
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  SavedViewSettings,
} from "../backend/BackendClient";
import { DEFAULT_PAPER_SCALE } from "../viewport";
import { floorPlanViewId } from "./StoreySwitcher";

/**
 * The ID of the tab of the Saved View `savedViewId` (#580): each has one of its own, beside the
 * tab of the View it shows, so two of the same View are open at once.
 */
export function savedViewTabId(savedViewId: string): string {
  return `saved-view:${savedViewId}`;
}

/** The Saved View whose tab is `tabId`; `undefined` for any other tab or one that is gone. */
export function savedViewOfTab(
  project: Pick<ProjectState, "savedViews">,
  tabId: string,
): ProjectSavedView | undefined {
  return project.savedViews?.find(({ id }) => savedViewTabId(id) === tabId);
}

/**
 * The Storey whose floor plan `savedView` shows, through its View; `undefined` while the project
 * has no such View, e.g. with a record changed by hand.
 */
export function savedViewStorey(
  project: Pick<ProjectState, "storeys" | "views">,
  savedView: ProjectSavedView,
): ProjectStorey | undefined {
  const view = project.views?.find(({ id }) => id === savedView.viewId);
  return project.storeys.find(({ id }) => id === view?.storeyId);
}

/**
 * What the project has of its Views, i.e. all of its state that says which views there are and how
 * they are shown, without anything drawn: for `useProject`, so that no change of a component
 * renders what only lists them.
 */
export type ProjectViews = Pick<
  ProjectState,
  | "storeys"
  | "views"
  | "savedViews"
  | "idAliases"
  | "movedIds"
  | "penSets"
  | "layerCombinations"
  | "renovationFilters"
  | "modelViewOptions"
  | "overrideRules"
>;

export const projectViews = (project: ProjectState): ProjectViews => ({
  storeys: project.storeys,
  views: project.views,
  savedViews: project.savedViews,
  idAliases: project.idAliases,
  movedIds: project.movedIds,
  penSets: project.penSets,
  layerCombinations: project.layerCombinations,
  renovationFilters: project.renovationFilters,
  modelViewOptions: project.modelViewOptions,
  overrideRules: project.overrideRules,
});

/** What a floor plan View is shown with where nothing was chosen for it. */
const STANDARD_SETTINGS: SavedViewSettings = { scale: DEFAULT_PAPER_SCALE, combinations: [] };

/**
 * What a floor plan is shown with now (#593): `savedView`, or without one the floor plan View of
 * the Storey `storeyId`, as chosen for the session.
 */
export function shownSettings(
  { views = [], storeys }: Pick<ProjectState, "views" | "storeys">,
  savedView: ProjectSavedView | undefined,
  storeyId: string,
): SavedViewSettings {
  const viewId = floorPlanViewId(views, storeyId);
  // Until a Storey has its View (#579), its own ID stands for that.
  const plan = [...views, ...storeys].find(({ id }) => id === viewId);
  return savedView?.shown ?? plan?.shown ?? STANDARD_SETTINGS;
}

/**
 * The kinds of combinations a view always has one of, with the entries of `project` to choose
 * from; the first is the standard.
 */
const CHOICES = {
  penSet: ({ penSets = [] }: ProjectCombinations) => penSets,
  renovationFilter: ({ renovationFilters = [] }: ProjectCombinations) => renovationFilters,
  modelViewOptions: ({ modelViewOptions = [] }: ProjectCombinations) => modelViewOptions,
} as const satisfies Partial<
  Record<CadAttributeKind, (project: ProjectCombinations) => readonly { readonly id: string }[]>
>;

/** What the project has of the combinations a view names. */
type ProjectCombinations = Pick<
  ProjectState,
  "penSets" | "layerCombinations" | "renovationFilters" | "modelViewOptions"
>;

/**
 * The ID of the entry of `kind` a view with `settings` is shown with (#583, #593): the one it
 * names if the project has it, else the first, the standard; empty in a project without any.
 */
export function shownCombination(
  project: ProjectCombinations,
  kind: keyof typeof CHOICES,
  settings: SavedViewSettings,
): string {
  const entries = CHOICES[kind](project);
  const named = settings.combinations.find((combination) => combination.kind === kind)?.id;
  return (entries.find(({ id }) => id === named) ?? entries[0])?.id ?? "";
}

/**
 * The setting that shows a view with the entry `id` of `kind`. One that has none saved, also a
 * floor plan View (`saved` is `null`), takes the first as its standard, so nothing is unsaved then.
 */
export function combinationSetting(
  project: ProjectCombinations,
  kind: keyof typeof CHOICES,
  saved: SavedViewSettings | null,
  id: string,
): SavedViewSetting {
  const namesOne = saved?.combinations.some((combination) => combination.kind === kind) ?? false;
  const isStandard = !namesOne && id === CHOICES[kind](project)[0]?.id;
  return { setting: "combination", kind, id: isStandard ? null : id };
}

/**
 * The ID of the Layer Combination a view with `settings` is shown with (#599): the one it names if
 * the project has it, else `null`, the standard: the Layers as they are in the project.
 */
export function shownLayerCombination(
  { layerCombinations = [] }: Pick<ProjectState, "layerCombinations">,
  settings: SavedViewSettings,
): string | null {
  const named = settings.combinations.find(({ kind }) => kind === "layerCombination")?.id;
  return layerCombinations.find(({ id }) => id === named)?.id ?? null;
}

/** What a Saved View can have own values of (#594), with their names. */
export const OWN_KINDS = {
  penSet: "Stiftset",
  layerCombination: "Layer-Kombination",
  renovationFilter: "Umbau-Filter",
  modelViewOptions: "Modellansichtsoptionen",
  overrideRule: "Override-Regeln",
} as const satisfies Partial<Record<CadAttributeKind, string>>;

export type OwnKind = keyof typeof OWN_KINDS;

/** The own values of `kind` a Saved View with `settings` has; `undefined` if it has none. */
export function ownSettingsOf(
  { own = [] }: Pick<SavedViewSettings, "own">,
  kind: OwnKind,
): OwnSettings | undefined {
  return own.find((settings) => settings.kind === kind);
}

/** The names of the own Override-Regeln of a Saved View in their order; `null` without own ones. */
export function ownRuleNames(
  settings: Pick<SavedViewSettings, "own">,
): readonly string[] | null {
  const rules = ownSettingsOf(settings, "overrideRule")?.entries;
  const nameOf = (rule: OwnSettings["entries"][number]) =>
    String(rule.find(({ key }) => key === "name")?.value ?? "");
  return rules === undefined ? null : rules.map(nameOf);
}

/** The styles a view can be drawn in (#593) with their names, the standard first. */
export const DISPLAY_STYLES: readonly { readonly value: DisplayStyle; readonly label: string }[] = [
  { value: "hiddenLine", label: "Flächen und Schraffuren" },
  { value: "wireframe", label: "Nur Linien" },
];

/** The style a view with `settings` is drawn in. */
export function shownStyle({ displayStyle }: SavedViewSettings): DisplayStyle {
  return displayStyle ?? DISPLAY_STYLES[0].value;
}

/**
 * What a new Saved View keeps of a view beside its scale (#583, #593); `ownOf` names the Saved View
 * whose own values it gets too (#594).
 */
export type CapturedSettings = Omit<SavedViewSettings, "scale" | "own"> & {
  readonly ownOf?: string;
};

/**
 * What a new Saved View of a plan shown with `settings` keeps: its combinations, Override-Regeln
 * and style, without an entry the project no longer has, which the core would refuse; of the plan
 * of the Saved View `savedViewId` also its own values.
 */
export function capturedSettings(
  project: ProjectCombinations & Pick<ProjectState, "overrideRules">,
  { combinations, overrideRules = [], own = [], displayStyle }: SavedViewSettings,
  savedViewId?: string,
): CapturedSettings {
  const known = new Set(
    [
      ...(project.layerCombinations ?? []),
      ...Object.values(CHOICES).flatMap((entriesOf) => entriesOf(project)),
      ...(project.overrideRules ?? []),
    ].map(({ id }) => id),
  );
  const rules = overrideRules.filter((id) => known.has(id));
  return {
    combinations: combinations.filter(({ id }) => known.has(id)),
    ...(rules.length === 0 ? {} : { overrideRules: rules }),
    ...(own.length === 0 || savedViewId === undefined ? {} : { ownOf: savedViewId }),
    ...(displayStyle === undefined ? {} : { displayStyle }),
  };
}
