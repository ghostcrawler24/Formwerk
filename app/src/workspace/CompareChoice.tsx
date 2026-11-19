import { useEffect, useState } from "react";

import type { CompareBase, HistoryCommit, ModelBranch } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import type { CompareSettings } from "./CompareMode";
import { HISTORY_PAGE_SIZE } from "./GitHistory";

/**
 * What the head of a view in the Compare Mode chooses beside the switch *Vergleich* (#394): the
 * base, „Basis“, of „Letzter Commit“ (the standard), those of `branches` with a commit under
 * „Branch…“ and the first {@link HISTORY_PAGE_SIZE} commits of the history under „Commit…“; and
 * the switch „Geändert violett“ (a symbol with its tooltip), pressed while a changed component shows only its new state in
 * violet instead of old and new overlaid. Both go to `onChange`. The commits load anew with
 * every `reload` (a new state of the project) while it is there.
 */
export function CompareChoice({
  settings,
  onChange,
  branches: offered,
  reload,
}: {
  settings: CompareSettings;
  onChange: (settings: CompareSettings) => void;
  branches: readonly ModelBranch[];
  reload: unknown;
}) {
  const commits = useHistoryCommits(reload);
  const branches = offered.filter((branch) => branch.commitId !== null);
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
      <SymbolButton
        icon="changed-violet"
        name="Geändert violett"
        title="Geändert violett: geänderte Bauteile nur im neuen Stand, violett (sonst alt und neu überlagert)"
        pressed={!settings.changedAsOverlay}
        size={16}
        className="btn view-head-symbol"
        onClick={() => onChange({ ...settings, changedAsOverlay: !settings.changedAsOverlay })}
      />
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
 * The first page of the history, the commits a view can compare with; loaded anew with every
 * `reload`, empty until the core answers.
 */
function useHistoryCommits(reload: unknown): readonly HistoryCommit[] {
  const backend = useBackend();
  const [commits, setCommits] = useState<readonly HistoryCommit[]>([]);
  useEffect(() => {
    let current = true;
    void backend.history(0, HISTORY_PAGE_SIZE).then((result) => {
      if (current && result.status === "ok") {
        setCommits(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, reload]);
  return commits;
}
