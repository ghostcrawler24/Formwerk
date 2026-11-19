/*
 * The Compare Mode of a floor plan in the mock (#386), like `Orchestrator::compare_scene`: the
 * state now compared with the state of the last Model Commit, through the Working Changes of
 * the mock (see `WorkingChanges.ts`) and the scenes of both states, drawn with the Pen Sets and
 * the Umbau-Filter of the session.
 */

import type {
  CompareMark,
  CompareMarkChange,
  CompareScene,
  ChangeOperation,
  RenovationFilter,
  StoreyScene,
} from "../BackendClient";
import type { MockProjectState } from "./MockProject";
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
 * The floor plan of the Storey `storeyId` in `current` compared with `committed`, the state of
 * the commit `commitId` (`null` before the first: an empty project): the Change Summary, the
 * marks of the components of the Storey in either state, a deleted host followed by its
 * subblocks, and what was deleted or changed as `committed` draws it. The core's message for
 * an unknown Storey.
 */
export function compareScene(
  storeyId: string,
  current: MockProjectState,
  committed: { readonly id: string; readonly state: MockProjectState } | null,
  planPenSets: ReadonlyMap<string, string>,
  renovationFilter: RenovationFilter,
): CompareScene | string {
  const sceneOf = (state: MockProjectState): StoreyScene | undefined =>
    derivedState(state, planPenSets, renovationFilter, NO_HISTORY).scenes.find(
      (scene) => scene.storeyId === storeyId,
    );
  const scene = sceneOf(current);
  if (scene === undefined) {
    return `Einen Storey „${storeyId}“ gibt es nicht.`;
  }
  const base = committed === null ? undefined : sceneOf(committed.state);
  const changes = workingChanges(committed?.state ?? null, current).entries;
  const ids = (of: StoreyScene | undefined) => [
    ...(of?.meshes ?? []).map(({ entityId }) => entityId),
    ...(of?.walls ?? []).map(({ entityId }) => entityId),
  ];
  const onStorey = new Set([...ids(scene), ...ids(base)]);
  const marks = changes
    .filter(({ entityKind }) => entityKind === "object3d")
    .flatMap(({ entityId, operation, deletedSubblocks }): CompareMark[] =>
      [entityId, ...deletedSubblocks].map((id) => ({ entityId: id, change: MARK_CHANGES[operation] })),
    )
    .filter(({ entityId }) => onStorey.has(entityId));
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
