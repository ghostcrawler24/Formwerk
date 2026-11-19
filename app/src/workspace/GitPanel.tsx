import { useRef, useState, type KeyboardEvent, type PointerEvent, type RefObject } from "react";

import type { MergeState, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { useStoredSize } from "../layout/storedSize";
import { SymbolButton } from "../layout/SymbolButton";
import { GitBranches, NEW_BRANCH_DIALOG } from "./GitBranches";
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

/** The height of the history at first, its least height and the step of a key, in px (#376). */
const HISTORY_HEIGHT = 240;
const HISTORY_MIN_HEIGHT = 60;
const HISTORY_KEY_STEP = 10;

/** What stays above the history at the least when the separator is dragged up, in px. */
const ABOVE_HISTORY_MIN_HEIGHT = 160;

/**
 * The panel „Git“ (#357, #376) at the left, in its own tab, built like „Source Control“ of
 * VS Code: at the top the branch button ({@link GitBranches}, #360), then the Working Changes
 * with the commit form and the section „Changes“ ({@link GitWorkingChanges}, #374), and below
 * a separator the section „Verlauf“, the history as a graph ({@link GitHistory}, #362). The
 * head of the history folds it in and out and has the icons „Aktualisieren“, which loads the
 * Working Changes, the branches and the history anew, and „Neuer Branch…“. Dragging the
 * separator (or its arrow keys) makes the history higher or lower; the height stays over a
 * restart ({@link useStoredSize}).
 *
 * `project` is the state of the open project; a new one after every change, Rückgängig and
 * Wiederholen makes the parts load anew. `targets` is where a click on a component selects it,
 * `onChanged` takes the state of the project after a switch of branch, `onMergeStarted` the
 * state of a merge started from the branches (#363), `onOpenView` a branch to open a view on
 * (#385), see {@link GitBranches}, `onCompare` a commit of the history to compare with (#394),
 * see {@link GitHistory}.
 */
export function GitPanel({
  project,
  targets,
  onChanged,
  onMergeStarted,
  onOpenView,
  onCompare,
}: {
  project: ProjectState;
  targets: SelectionTargets;
  onChanged: (state: ProjectState) => void;
  onMergeStarted: (merge: MergeState) => void;
  onOpenView: (branch: string) => string | null;
  onCompare: (commitId: string) => string | null;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const panel = useRef<HTMLDivElement>(null);
  const [historyOpen, setHistoryOpen] = useState(true);
  const [height, setHeight] = useStoredSize("git-history", HISTORY_HEIGHT);

  // A new state of the project makes every part load anew, as after a new branch.
  async function refresh() {
    const result = await backend.projectState();
    if (result.status === "ok") {
      onChanged(result.data);
    }
  }

  return (
    <div ref={panel} className="git-panel">
      <GitBranches
        project={project}
        onChanged={onChanged}
        onMergeStarted={onMergeStarted}
        onOpenView={onOpenView}
      />
      <div className="git-changes-part">
        <GitWorkingChanges project={project} targets={targets} />
      </div>
      {historyOpen ? (
        <HeightSeparator
          label="Höhe des Verlaufs"
          height={height}
          onHeight={setHeight}
          panel={panel}
        />
      ) : null}
      <section className="git-history-part" aria-label="Verlauf">
        <div className="git-section-bar">
          <button
            type="button"
            className="git-section-head"
            aria-expanded={historyOpen}
            onClick={() => setHistoryOpen((shown) => !shown)}
          >
            Verlauf
          </button>
          <SymbolButton
            icon="refresh"
            name="Aktualisieren"
            size={16}
            className="git-section-action"
            onClick={() => void refresh()}
          />
          <SymbolButton
            icon="new-branch"
            name="Neuer Branch…"
            size={16}
            className="git-section-action"
            onClick={() => contract.openDialog(NEW_BRANCH_DIALOG)}
          />
        </div>
        <div className="git-section-body" hidden={!historyOpen} style={{ height }}>
          <GitHistory project={project} onChanged={onChanged} onCompare={onCompare} />
        </div>
      </section>
    </div>
  );
}

/**
 * The separator above the history (#376): dragging it up makes the history (below it) higher
 * by as much, down lower; the arrow keys do the same in steps of {@link HISTORY_KEY_STEP}. The
 * history keeps at least {@link HISTORY_MIN_HEIGHT}, and the part above it at least
 * {@link ABOVE_HISTORY_MIN_HEIGHT} of the height of `panel`.
 */
function HeightSeparator({
  label,
  height,
  onHeight,
  panel,
}: {
  label: string;
  height: number;
  onHeight: (height: number) => void;
  panel: RefObject<HTMLDivElement | null>;
}) {
  const fitted = (wanted: number) => {
    const room = panel.current?.clientHeight ?? 0;
    // Without a layout (no height yet) there is no upper bound.
    const highest = room > 0 ? room - ABOVE_HISTORY_MIN_HEIGHT : Infinity;
    return Math.round(Math.max(HISTORY_MIN_HEIGHT, Math.min(wanted, highest)));
  };

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) {
      return;
    }
    event.preventDefault();
    const start = { y: event.clientY, height };
    const move = (moved: globalThis.PointerEvent) =>
      onHeight(fitted(start.height + start.y - moved.clientY));
    const end = () => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", end);
    };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", end);
  }

  function onKeyDown(event: KeyboardEvent) {
    const steps: Readonly<Record<string, number>> = {
      ArrowUp: HISTORY_KEY_STEP,
      ArrowDown: -HISTORY_KEY_STEP,
    };
    if (event.key in steps) {
      event.preventDefault();
      event.stopPropagation();
      onHeight(fitted(height + steps[event.key]));
    }
  }

  return (
    <div
      className="git-separator"
      role="separator"
      aria-orientation="horizontal"
      aria-label={label}
      aria-valuenow={height}
      aria-valuemin={HISTORY_MIN_HEIGHT}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
    />
  );
}
