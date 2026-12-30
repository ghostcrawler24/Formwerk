/*
 * The Compare Mode of a floor plan in the mock (#386) and of the 3D view (#390), like
 * `Orchestrator::compare_scene`: the state now, or the last commit of the branch of a view,
 * compared with the state of a Model Commit (#394), through the Working Changes of the mock
 * (see `WorkingChanges.ts`) and the scenes of both states, drawn with the Pen Sets, the
 * Umbau-Filter and the Override-Regeln of the session; the base by the Layers of the view. In a
 * Saved View (#599) `plans` has the Storey as that is shown.
 */

import type {
  CompareMark,
  CompareMarkChange,
  CompareModelScene,
  CompareScene,
  ChangeOperation,
  StoreyScene,
  WorkingChange,
} from "../BackendClient";
import { storeyMissingOnBranch } from "./Branches";
import type { MockProjectState } from "./MockProject";
import type { MockRuleDisplay } from "./OverrideRules";
import type { MockPlans } from "./SavedViews";
import { derivedState } from "./Scene";
import { workingChanges } from "./WorkingChanges";

/** What a mark calls each operation of the Change Summary. */
const MARK_CHANGES: Record<ChangeOperation, CompareMarkChange> = {
  created: "added",
  updated: "changed",
  deleted: "deleted",
};

const NO_HISTORY = { undo: null, undoSteps: [], redo: null };

/**
 * `base` with the Layers of `view` (#386, Story 14), the state a view shows: what the view draws
 * of the base goes by its Layers, so a Layer hidden only in the Working Changes hides the base
 * too, as `objects_on_layers_hidden_in` of the core; a Layer the view lacks stays as in `base`.
 */
function withLayersOf(base: MockProjectState, view: MockProjectState): MockProjectState {
  const own = view.attributes.layer;
  const layer = [
    ...own,
    ...base.attributes.layer.filter(({ id }) => !own.some((other) => other.id === id)),
  ];
  // The Umbau-Filter is that of the view too, like in the core.
  const { renovationFilter } = view.attributes;
  return { ...base, attributes: { ...base.attributes, layer, renovationFilter } };
}

/** The mark of every component in `changes`, a deleted host followed by its subblocks. */
function marksOf(changes: readonly WorkingChange[]): CompareMark[] {
  return changes
    .filter(({ entityKind }) => entityKind === "object3d")
    .flatMap(({ entityId, operation, deletedSubblocks }): CompareMark[] =>
      [entityId, ...deletedSubblocks].map((id) => ({ entityId: id, change: MARK_CHANGES[operation] })),
    );
}

/**
 * The floor plan of the Storey `storeyId` in the state of `subject` compared with `committed`, a
 * commit (`null` before the first: an empty project): the Change Summary, the marks of the
 * components of the Storey in either state, a deleted host followed by its subblocks, and what
 * was deleted or changed as `committed` draws it. `subject` is the state now or, with its
 * `branch` (#394), that of a view on another branch. The core's message for an unknown Storey.
 */
export function compareScene(
  storeyId: string,
  subject: { readonly state: MockProjectState; readonly branch: string | null },
  committed: { readonly id: string; readonly state: MockProjectState } | null,
  plans: MockPlans,
  renovationFilter: string | null,
  rules: MockRuleDisplay,
): CompareScene | string {
  const sceneOf = (state: MockProjectState): StoreyScene | undefined =>
    derivedState(state, plans, renovationFilter, rules, NO_HISTORY).scenes.find(
      (scene) => scene.storeyId === storeyId,
    );
  const scene = sceneOf(subject.state);
  if (scene === undefined) {
    return subject.branch === null
      ? `Einen Storey „${storeyId}“ gibt es nicht.`
      : storeyMissingOnBranch(subject.branch, storeyId);
  }
  const base = committed === null ? undefined : sceneOf(withLayersOf(committed.state, subject.state));
  const changes = workingChanges(committed?.state ?? null, subject.state).entries;
  const ids = (of: StoreyScene | undefined) => [
    ...(of?.meshes ?? []).map(({ entityId }) => entityId),
    ...(of?.walls ?? []).map(({ entityId }) => entityId),
  ];
  const onStorey = new Set([...ids(scene), ...ids(base)]);
  const marks = marksOf(changes).filter(({ entityId }) => onStorey.has(entityId));
  const fromBase = new Set(
    marks.filter(({ change }) => change !== "added").map(({ entityId }) => entityId),
  );
  return {
    baseCommitId: committed?.id ?? null,
    changes,
    baseMeshes: (base?.meshes ?? []).filter(({ entityId }) => fromBase.has(entityId)),
    baseOutlines: (base?.outlines ?? []).filter(({ entityId }) => fromBase.has(entityId)),
    marks,
  };
}

/**
 * The 3D view of `current` compared with `committed` (#390), like
 * `Orchestrator::compare_model_scene`: the Change Summary, the marks of the components shown in
 * either state, and what was deleted or changed as `committed` draws it. The mock's 3D scene
 * has the walls and openings of its floor plans, nothing else.
 */
export function compareModelScene(
  current: MockProjectState,
  committed: { readonly id: string; readonly state: MockProjectState } | null,
  plans: MockPlans,
  renovationFilter: string | null,
  rules: MockRuleDisplay,
): CompareModelScene {
  const modelOf = (state: MockProjectState) =>
    derivedState(state, plans, renovationFilter, rules, NO_HISTORY).allStoreysScene;
  const scene = modelOf(current);
  const base = committed === null ? undefined : modelOf(withLayersOf(committed.state, current));
  const changes = workingChanges(committed?.state ?? null, current).entries;
  const shown = new Set(
    [...scene.meshes, ...(base?.meshes ?? [])].map(({ entityId }) => entityId),
  );
  const marks = marksOf(changes).filter(({ entityId }) => shown.has(entityId));
  const fromBase = new Set(
    marks.filter(({ change }) => change !== "added").map(({ entityId }) => entityId),
  );
  return {
    baseCommitId: committed?.id ?? null,
    changes,
    baseMeshes: (base?.meshes ?? []).filter(({ entityId }) => fromBase.has(entityId)),
    marks,
  };
}
