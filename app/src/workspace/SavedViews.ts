import type {
  ProjectSavedView,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  SavedViewSettings,
  ViewCombination,
} from "../backend/BackendClient";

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
 * The ID of the Pen Set a view with `settings` is shown with (#583): the one it names if the
 * project has it, else the first, the standard; empty in a project without any.
 */
export function shownPenSet(
  { penSets = [] }: Pick<ProjectState, "penSets">,
  settings: SavedViewSettings,
): string {
  const named = settings.combinations.find(({ kind }) => kind === "penSet")?.id;
  return (penSets.find(({ id }) => id === named) ?? penSets[0])?.id ?? "";
}

/**
 * The setting that shows a view with the Pen Set `penSetId`. One that has none saved, also a
 * floor plan View (`saved` is `null`), takes the first as its standard, so nothing is unsaved then.
 */
export function penSetSetting(
  { penSets = [] }: Pick<ProjectState, "penSets">,
  saved: SavedViewSettings | null,
  penSetId: string,
): SavedViewSetting {
  const namesOne = saved?.combinations.some(({ kind }) => kind === "penSet") ?? false;
  const isStandard = !namesOne && penSetId === penSets[0]?.id;
  return { setting: "combination", kind: "penSet", id: isStandard ? null : penSetId };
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

/**
 * The combinations a new Saved View of the plan shown keeps (#583): all of `savedView`, or of the
 * floor plan of the Storey `storeyId` the Pen Set chosen for it, unless it is the standard.
 */
export function capturedCombinations(
  { scenes, penSets = [] }: Pick<ProjectState, "scenes" | "penSets">,
  savedView: ProjectSavedView | undefined,
  storeyId: string,
): ViewCombination[] {
  if (savedView !== undefined) {
    return savedView.shown.combinations;
  }
  const penSetId = scenes.find((scene) => scene.storeyId === storeyId)?.penSetId ?? null;
  return penSetId === null || penSetId === penSets[0]?.id
    ? []
    : [{ kind: "penSet", id: penSetId }];
}
