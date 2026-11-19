import { useEffect, useState } from "react";

import type { CompareScene, ProjectState } from "../backend/BackendClient";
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

/**
 * What the head of a view in the Compare Mode says: what is compared with what, „Working Changes
 * gegen Commit a1b2c3d“ (the first seven characters of its ID), before the first commit
 * „Working Changes gegen leeres Projekt“; „Vergleich wird geladen …“ until the core answers.
 */
export function compareCaption(comparison: CompareScene | null): string {
  if (comparison === null) {
    return "Vergleich wird geladen …";
  }
  return comparison.baseCommitId === null
    ? "Working Changes gegen leeres Projekt"
    : `Working Changes gegen Commit ${comparison.baseCommitId.slice(0, 7)}`;
}

/**
 * The Compare Mode of the floor plans whose Storey is in `comparing` (#386), each compared
 * with the last commit by the core, by Storey ID; anew with every new `project` (every change,
 * Rückgängig and Wiederholen) and after every Model Commit, which changes the base but no
 * project state. Without a floor plan comparing it asks the core nothing. A Storey the core
 * cannot compare, e.g. one just deleted, is missing.
 */
export function useComparisons(
  project: ProjectState,
  comparing: ReadonlySet<string>,
): ReadonlyMap<string, CompareScene> {
  const backend = useBackend();
  const [comparisons, setComparisons] = useState<ReadonlyMap<string, CompareScene>>(
    () => new Map(),
  );
  // Counts the Model Commits made, which compare anew.
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  useEffect(() => {
    const storeyIds = [...comparing];
    if (storeyIds.length === 0) {
      setComparisons((was) => (was.size === 0 ? was : new Map()));
      return;
    }
    // Only the answers for the newest state count.
    let current = true;
    void Promise.all(storeyIds.map((storeyId) => backend.compareScene(storeyId))).then(
      (results) => {
        if (current) {
          setComparisons(
            new Map(
              storeyIds.flatMap((storeyId, index) => {
                const result = results[index];
                return result.status === "ok" ? [[storeyId, result.data] as const] : [];
              }),
            ),
          );
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend, project, comparing, commits]);
  return comparisons;
}
