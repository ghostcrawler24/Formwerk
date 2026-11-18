import { useState, type ReactNode } from "react";

import type { MergeState, ProjectState } from "../backend/BackendClient";
import { GitBranches } from "./GitBranches";
import { GitHistory } from "./GitHistory";
import { GitWorkingChanges } from "./GitWorkingChanges";
import type { SelectionTargets } from "./SelectionTarget";
import "./GitPanel.css";

/** The id of the panel „Git“ in the layout contract. */
export const GIT_PANEL = "git";

/** Title of the panel „Git“. */
export const GIT_TITLE = "Git";

/**
 * The tab of the left side with the panel „Git“ (#357); the other panels of the left side,
 * like „Ebenen“, stand in the tab „Panels“.
 */
export const GIT_TAB = "Git";

/**
 * The panel „Git“ (#357) at the left, in its own tab: the parts of the project's version
 * control one below the other, each folding in and out ({@link GitPart}). First the Working
 * Changes ({@link GitWorkingChanges}), then the Model Branches ({@link GitBranches}, #360),
 * then the history as a graph ({@link GitHistory}, #362).
 *
 * `project` is the state of the open project; a new one after every change, Rückgängig and
 * Wiederholen makes the parts load anew. `targets` is where a click on a component selects it,
 * `onChanged` takes the state of the project after a switch of branch, `onMergeStarted` the
 * state of a merge started from the branches (#363).
 */
export function GitPanel({
  project,
  targets,
  onChanged,
  onMergeStarted,
}: {
  project: ProjectState;
  targets: SelectionTargets;
  onChanged: (state: ProjectState) => void;
  onMergeStarted: (merge: MergeState) => void;
}) {
  return (
    <div className="git-panel">
      <GitPart title="Working Changes">
        <GitWorkingChanges project={project} targets={targets} />
      </GitPart>
      <GitPart title="Branches">
        <GitBranches project={project} onChanged={onChanged} onMergeStarted={onMergeStarted} />
      </GitPart>
      <GitPart title="Verlauf">
        <GitHistory project={project} onChanged={onChanged} />
      </GitPart>
    </div>
  );
}

/**
 * A part of the panel „Git“ under its title, which folds it in and out; open at first. Folded
 * in, the part stays mounted, so it keeps what it loaded.
 */
export function GitPart({ title, children }: { title: string; children: ReactNode }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="git-part" aria-label={title}>
      <button
        type="button"
        className="git-part-head"
        aria-expanded={open}
        onClick={() => setOpen((shown) => !shown)}
      >
        {title}
      </button>
      <div className="git-part-body" hidden={!open}>
        {children}
      </div>
    </section>
  );
}
