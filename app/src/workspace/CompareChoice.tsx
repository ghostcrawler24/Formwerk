import { useEffect, useState } from "react";

import type { CompareBase, HistoryCommit, ModelBranch } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { CompareSettings } from "./CompareMode";
import { HISTORY_PAGE_SIZE } from "./GitHistory";

/**
 * What the head of a view in the Compare Mode chooses beside the switch *Vergleich* (#394): the
 * base, „Basis“, of „Letzter Commit“ (the standard), the branches with a commit under „Branch…“
 * and the first {@link HISTORY_PAGE_SIZE} commits of the history under „Commit…“; and the
 * switch „Geändert violett“, pressed while a changed component shows only its new state in
 * violet instead of old and new overlaid. Both go to `onChange`. The branches and commits load
 * anew with every `reload` (a new state of the project) while it is there.
 */
export function CompareChoice({
  settings,
  onChange,
  reload,
}: {
  settings: CompareSettings;
  onChange: (settings: CompareSettings) => void;
  reload: unknown;
}) {
  const { branches, commits } = useBaseCandidates(reload);
  const chosen = baseValue(settings.base);
  const base = settings.base;
  // A commit chosen in the history beyond the first page is offered as well.
  const chosenCommit =
    base.kind === "commit" && !commits.some((commit) => commit.id === base.id) ? base.id : null;
  return (
    <>
      <select
        className="field-input compare-base"
        aria-label="Basis"
        title="Basis: womit der Vergleich vergleicht"
        value={chosen}
        onChange={(event) => onChange({ ...settings, base: baseOf(event.target.value) })}
      >
        <option value={baseValue({ kind: "lastCommit" })}>Letzter Commit</option>
        <optgroup label="Branch…">
          {branches.map((branch) => (
            <option key={branch.name} value={baseValue({ kind: "branch", name: branch.name })}>
              {branch.name}
            </option>
          ))}
          {base.kind === "branch" && !branches.some((branch) => branch.name === base.name) && (
            <option value={chosen}>{base.name}</option>
          )}
        </optgroup>
        <optgroup label="Commit…">
          {commits.map((commit) => (
            <option key={commit.id} value={baseValue({ kind: "commit", id: commit.id })}>
              {`${commit.id.slice(0, 7)} ${commit.title}`}
            </option>
          ))}
          {chosenCommit !== null && <option value={chosen}>{chosenCommit.slice(0, 7)}</option>}
        </optgroup>
      </select>
      <button
        type="button"
        className="btn"
        aria-pressed={!settings.changedAsOverlay}
        title="Geändert violett: geänderte Bauteile nur im neuen Stand, violett (sonst alt und neu überlagert)"
        onClick={() => onChange({ ...settings, changedAsOverlay: !settings.changedAsOverlay })}
      >
        Geändert violett
      </button>
    </>
  );
}

/** The value of `base` in the choice „Basis“. */
function baseValue(base: CompareBase): string {
  switch (base.kind) {
    case "lastCommit":
      return "lastCommit";
    case "branch":
      return `branch:${base.name}`;
    case "commit":
      return `commit:${base.id}`;
  }
}

/** The base of the value `value` of the choice „Basis“, see {@link baseValue}. */
function baseOf(value: string): CompareBase {
  if (value.startsWith("branch:")) {
    return { kind: "branch", name: value.slice("branch:".length) };
  }
  if (value.startsWith("commit:")) {
    return { kind: "commit", id: value.slice("commit:".length) };
  }
  return { kind: "lastCommit" };
}

/**
 * The branches with a commit and the first page of the history, the bases a view can compare
 * with; loaded anew with every `reload`, empty until the core answers.
 */
function useBaseCandidates(reload: unknown): {
  branches: readonly ModelBranch[];
  commits: readonly HistoryCommit[];
} {
  const backend = useBackend();
  const [branches, setBranches] = useState<readonly ModelBranch[]>([]);
  const [commits, setCommits] = useState<readonly HistoryCommit[]>([]);
  useEffect(() => {
    let current = true;
    void Promise.all([backend.branches(), backend.history(0, HISTORY_PAGE_SIZE)]).then(
      ([branchesResult, historyResult]) => {
        if (!current) {
          return;
        }
        if (branchesResult.status === "ok") {
          setBranches(branchesResult.data.filter((branch) => branch.commitId !== null));
        }
        if (historyResult.status === "ok") {
          setCommits(historyResult.data);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend, reload]);
  return { branches, commits };
}
