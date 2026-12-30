import { useMemo, useState } from "react";

import type {
  BackendClient,
  CompareBase,
  CompareModelScene,
  CompareScene,
  ErrorMessage,
  Result,
} from "../backend/BackendClient";
import { useBackend, useWithMeshes } from "../backend/BackendContext";
import { keysOfMeshes, keysOfPlans } from "../backend/MeshStore";
import { useProjectEffect } from "../project/ProjectContext";
import type { ViewportCompareColours } from "../viewport";
import { useModelCommits } from "./BranchFollow";
import { DEFAULT_WORK_ENVIRONMENT } from "./WorkEnvironment";

/**
 * The colours of the diff palette by default, those of `compareColors` in the working
 * environment (#391, `work-environment.json`), in which the Compare Mode and a merge colour
 * (#474): unchanged dark grey, deleted orange, added blue, changed violet. None of them is a
 * colour of the Umbau-Filter (new `#ff0000`, demolition `#ffcc00`, existing `#000000`, #327),
 * so a diff is not read as a Renovation Status.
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
 * The Compare Mode of a view, which the caller keeps for its tab (#386, #394): whether it is
 * `on`, its `comparison` while on (`null` until the core answers) and what its head chose,
 * `settings`; the head hands a switch to `onChange` and another choice to `onSettingsChange`.
 */
export interface ViewCompare<Comparison> {
  readonly on: boolean;
  readonly comparison: Comparison | null;
  readonly settings: CompareSettings;
  readonly onChange: (on: boolean) => void;
  readonly onSettingsChange: (settings: CompareSettings) => void;
}

/**
 * What the viewport of a view in the Compare Mode draws: the comparison of `compare` in
 * `colours`, with „Geändert violett“ as chosen; `null` while it is off or the core has not
 * answered. The same object as long as none of these changes.
 */
export function useViewportComparison<Comparison extends CompareModelScene>(
  compare: ViewCompare<Comparison>,
  colours: ViewportCompareColours,
): (Comparison & { colours: ViewportCompareColours; changedAsOverlay: boolean }) | null {
  const { on, comparison } = compare;
  const { changedAsOverlay } = compare.settings;
  return useMemo(
    () => (on && comparison !== null ? { ...comparison, colours, changedAsOverlay } : null),
    [on, comparison, colours, changedAsOverlay],
  );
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

/**
 * The Compare Mode of the floor plans in `requests` (#386), each compared by the core with its
 * base (#394), by the key of its request; see {@link useCompared}. A floor plan the core cannot
 * compare, e.g. of a Storey just deleted, is missing.
 */
export function useComparisons(
  requests: readonly CompareRequest[],
): ReadonlyMap<string, CompareScene & Compared> {
  return useCompared(requests, compareFloorPlan);
}

function compareFloorPlan(
  backend: BackendClient,
  { storeyId, base, branch }: CompareRequest,
): Promise<Result<CompareScene, ErrorMessage>> {
  return backend.compareScene(storeyId, base, branch);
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
 * base (#394) for all Storeys, by the key of its request; see {@link useCompared}.
 */
export function useModelComparisons(
  requests: readonly ModelCompareRequest[],
): ReadonlyMap<string, CompareModelScene & Compared> {
  return useCompared(requests, compareModel);
}

function compareModel(
  backend: BackendClient,
  { base, branch }: ModelCompareRequest,
): Promise<Result<CompareModelScene, ErrorMessage>> {
  return backend.compareModelScene(base, branch);
}

/**
 * The answers of the core to `requests`, each asked with `compare` (the same function on every
 * render), by the key of its request: anew with every new state (every change, Rückgängig
 * and Wiederholen) and after every Model Commit, which changes the base but no project state.
 * Without a request it asks the core nothing; a request the core refuses is missing, and until
 * it answers and the meshes of the bases are there (#622), so is every one.
 */
function useCompared<
  Request extends Compared & { readonly key: string },
  Scene extends Pick<CompareModelScene, "baseMeshes">,
>(
  requests: readonly Request[],
  compare: (backend: BackendClient, request: Request) => Promise<Result<Scene, ErrorMessage>>,
): ReadonlyMap<string, Scene & Compared> {
  const backend = useBackend();
  const [comparisons, setComparisons] = useState<ReadonlyMap<string, Scene & Compared>>(
    () => new Map(),
  );
  const commits = useModelCommits();
  useProjectEffect(() => {
    if (requests.length === 0) {
      setComparisons((was) => (was.size === 0 ? was : new Map()));
      return;
    }
    // Only the answers for the newest state count.
    let current = true;
    void Promise.all(requests.map((request) => compare(backend, request))).then((results) => {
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
  }, [backend, requests, commits, compare]);
  return useWithMeshes(comparisons, baseKeys, NO_COMPARISONS);
}

/** Before the first answer: the same map for every view. */
const NO_COMPARISONS: ReadonlyMap<string, never> = new Map<string, never>();

/** The keys of the meshes and floor plans `comparisons` draw from their bases. */
function baseKeys(
  comparisons: ReadonlyMap<
    string,
    Pick<CompareModelScene, "baseMeshes"> & Partial<Pick<CompareScene, "basePlanKeys">>
  >,
): Iterable<string> {
  const scenes = [...comparisons.values()];
  return [
    ...keysOfMeshes(...scenes.map(({ baseMeshes }) => baseMeshes)),
    ...keysOfPlans(...scenes.map(({ basePlanKeys }) => basePlanKeys)),
  ];
}
