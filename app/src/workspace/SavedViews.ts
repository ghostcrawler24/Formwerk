import type { ProjectSavedView, ProjectState, ProjectStorey } from "../backend/BackendClient";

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
