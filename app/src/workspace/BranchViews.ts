import type { ProjectState, ProjectStorey } from "../backend/BackendClient";
import { floorPlanTitle } from "./FloorPlan";
import { floorPlanId, floorPlanViewId } from "./StoreySwitcher";
import { THREE_D_TITLE, THREE_D_VIEW } from "./ThreeDView";

/**
 * A view on a Model Branch (#385): the floor plan View `viewId` (#577) on the branch `branch`,
 * only to look at, in a tab of its own. It lives until its tab is closed or its branch deleted
 * (#393), also after a restart (#585); it shows its branch after a switch as well. The floor
 * plan of the current branch is a view of its own, which follows the switches.
 */
export interface BranchView {
  readonly viewId: string;
  readonly branch: string;
}

/** The Storey the view `view` shows; `undefined` while the project does not have it. */
export function branchViewStorey(
  project: Pick<ProjectState, "storeys" | "views">,
  view: BranchView,
): ProjectStorey | undefined {
  return project.storeys.find((storey) => floorPlanViewId(project.views, storey.id) === view.viewId);
}

/**
 * The ID of the tab of `view`, beside the same View on the current branch
 * (`floor-plan:<view>`): `floor-plan:<view>:<branch>`. A branch name has no colon (a rule
 * of Git), so the two never meet.
 */
export function branchViewId(view: BranchView): string {
  return `${floorPlanId(view.viewId)}:${view.branch}`;
}

/** Title of the floor plan of `storey` on the branch `branch`, e.g. „Grundriss Erdgeschoss · variante“. */
export function branchViewTitle(storey: ProjectStorey, branch: string): string {
  return `${floorPlanTitle(storey)} · ${branch}`;
}

/**
 * The ID of the tab of the 3D view on the branch `branch` (#393), beside the 3D view of the
 * current branch (`3d`): `3d:<branch>`.
 */
export function branchThreeDId(branch: string): string {
  return `${THREE_D_VIEW}:${branch}`;
}

/** Title of the 3D view on the branch `branch`, e.g. „3D · variante“. */
export function branchThreeDTitle(branch: string): string {
  return `${THREE_D_TITLE} · ${branch}`;
}

/**
 * The colours of the Model Branches, given out in the order the branches first appear in a view
 * (see {@link branchColour}); defined in `styles.css`.
 */
const BRANCH_COLOURS: readonly string[] = [
  "var(--branch-1)",
  "var(--branch-2)",
  "var(--branch-3)",
  "var(--branch-4)",
  "var(--branch-5)",
  "var(--branch-6)",
];

/**
 * The colour of `branch`, the one it got when it first appeared in a view: `seen` are the
 * branches in that order, for the session (Story 18). After the last colour the first comes
 * again.
 */
export function branchColour(seen: readonly string[], branch: string): string {
  const index = seen.indexOf(branch);
  return BRANCH_COLOURS[(index < 0 ? seen.length : index) % BRANCH_COLOURS.length];
}

/**
 * The Storey a new view on a branch shows (#385): `storeyId`, the one of the floor plan shown
 * last, if the project has it, else the Erdgeschoss (elevation 0) or the lowest; `null` without
 * any Storey.
 */
export function viewStorey(storeys: readonly ProjectStorey[], storeyId: string | null): string | null {
  const shown = storeys.find((storey) => storey.id === storeyId);
  const lowestFirst = [...storeys].sort((a, b) => a.elevation - b.elevation);
  return (shown ?? lowestFirst.find((storey) => storey.elevation === 0) ?? lowestFirst[0])?.id ?? null;
}
