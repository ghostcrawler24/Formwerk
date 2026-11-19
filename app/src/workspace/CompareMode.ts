import { useEffect, useState } from "react";

import type {
  CompareBase,
  CompareModelScene,
  CompareScene,
  ProjectState,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ViewportCompareColours } from "../viewport";
import { onModelCommitted } from "./ModelCommitDialog";
import { DEFAULT_WORK_ENVIRONMENT } from "./WorkEnvironment";

/**
 * The colours of the Compare Mode by default, those of `compareColors` in the working
 * environment (#391, `work-environment.json`): unchanged dark grey, deleted orange, added
 * blue, changed violet. None of them is a colour of the Umbau-Filter (new `#ff0000`,
 * demolition `#ffcc00`, existing `#000000`, #327) or of the marks of a merge (green, yellow,
 * red), so the comparison is not read as a Renovation Status or a merge.
 */
export const DEFAULT_COMPARE_COLORS: ViewportCompareColours =
  DEFAULT_WORK_ENVIRONMENT.compareColors;

/** The base of the Compare Mode by default (#394): the last commit of the current branch. */
export const LAST_COMMIT: CompareBase = { kind: "lastCommit" };

/**
 * What a view in the Compare Mode compares with and how it shows a changed component (#394),
 * chosen in its head for the session: `base`, and `changedAsOverlay`, old and new state
 * overlaid, or only the new state in violet.
 */
export interface CompareSettings {
  readonly base: CompareBase;
  readonly changedAsOverlay: boolean;
}

/**
 * What a comparison compared (#394): the state now or, with `branch`, the last commit of the
 * branch of a view on another branch, with `base`.
 */
export interface Compared {
  readonly base: CompareBase;
  readonly branch: string | null;
}

/**
 * What the head of a view in the Compare Mode says: what is compared with what, „Working Changes
 * gegen Commit a1b2c3d“ (the first seven characters of its ID), before the first commit
 * „Working Changes gegen leeres Projekt“; „Vergleich wird geladen …“ until the core answers.
 * With a branch as base (#394) „… gegen Branch main“; a view on another branch compares
 * „Branch variante gegen …“.
 */
export function compareCaption(
  comparison: (Pick<CompareScene, "baseCommitId"> & Partial<Compared>) | null,
): string {
  if (comparison === null) {
    return "Vergleich wird geladen …";
  }
  const branch = comparison.branch ?? null;
  const subject = branch === null ? "Working Changes" : `Branch ${branch}`;
  const base = comparison.base ?? LAST_COMMIT;
  if (base.kind === "branch") {
    return `${subject} gegen Branch ${base.name}`;
  }
  return comparison.baseCommitId === null
    ? `${subject} gegen leeres Projekt`
    : `${subject} gegen Commit ${comparison.baseCommitId.slice(0, 7)}`;
}

/**
 * A comparison of a floor plan (#394): of the Storey `storeyId` with `base`, of the state now
 * or, with `branch`, of a view on that branch; `key` names it among the answers.
 */
export interface CompareRequest extends Compared {
  readonly key: string;
  readonly storeyId: string;
}

/** Counts the Model Commits made, which compare anew: they change the base, not the project. */
function useModelCommits(): number {
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  return commits;
}

/**
 * The Compare Mode of the floor plans in `requests` (#386), each compared by the core with its
 * base (#394), by the key of its request; anew with every new `project` (every change,
 * Rückgängig and Wiederholen) and after every Model Commit, which changes the base but no
 * project state. Without a floor plan comparing it asks the core nothing. A floor plan the core
 * cannot compare, e.g. of a Storey just deleted, is missing.
 */
export function useComparisons(
  project: ProjectState,
  requests: readonly CompareRequest[],
): ReadonlyMap<string, CompareScene & Compared> {
  const backend = useBackend();
  const [comparisons, setComparisons] = useState<ReadonlyMap<string, CompareScene & Compared>>(
    () => new Map(),
  );
  const commits = useModelCommits();
  useEffect(() => {
    if (requests.length === 0) {
      setComparisons((was) => (was.size === 0 ? was : new Map()));
      return;
    }
    // Only the answers for the newest state count.
    let current = true;
    void Promise.all(
      requests.map(({ storeyId, base, branch }) => backend.compareScene(storeyId, base, branch)),
    ).then((results) => {
      if (current) {
        setComparisons(
          new Map(
            requests.flatMap(({ key, base, branch }, index) => {
              const result = results[index];
              return result.status === "ok"
                ? [[key, { ...result.data, base, branch }] as const]
                : [];
            }),
          ),
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, requests, commits]);
  return comparisons;
}

/**
 * A comparison of a 3D view (#394): with `base`, of the state now or, with `branch`, of a 3D
 * view on that branch (#393); `key` names it among the answers.
 */
export interface ModelCompareRequest extends Compared {
  readonly key: string;
}

/**
 * The Compare Mode of the 3D views in `requests` (#390), each compared by the core with its
 * base (#394) for all Storeys, by the key of its request; anew with every new `project` and
 * after every Model Commit, as {@link useComparisons}. Missing until the core answers.
 */
export function useModelComparisons(
  project: ProjectState,
  requests: readonly ModelCompareRequest[],
): ReadonlyMap<string, CompareModelScene & Compared> {
  const backend = useBackend();
  const [comparisons, setComparisons] = useState<
    ReadonlyMap<string, CompareModelScene & Compared>
  >(() => new Map());
  const commits = useModelCommits();
  useEffect(() => {
    if (requests.length === 0) {
      setComparisons((was) => (was.size === 0 ? was : new Map()));
      return;
    }
    // Only the answers for the newest state count.
    let current = true;
    void Promise.all(
      requests.map(({ base, branch }) => backend.compareModelScene(base, branch)),
    ).then((results) => {
      if (current) {
        setComparisons(
          new Map(
            requests.flatMap(({ key, base, branch }, index) => {
              const result = results[index];
              return result.status === "ok"
                ? [[key, { ...result.data, base, branch }] as const]
                : [];
            }),
          ),
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, requests, commits]);
  return comparisons;
}
