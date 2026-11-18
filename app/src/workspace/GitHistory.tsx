import { useCallback, useEffect, useRef, useState } from "react";

import type {
  HistoryCommit,
  ModelBranch,
  ProjectState,
  SwitchChoice,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor } from "../layout/contract";
import { ContextMenu } from "./ContextMenu";
import { NewBranchDialog, SwitchChangesDialog } from "./GitBranches";
import { historyLanes, type HistoryRow } from "./HistoryLanes";
import { onModelCommitted, useOpenModelCommit } from "./ModelCommitDialog";

/** The id of the dialog „Branch hier anlegen“ with the layout contract. */
export const NEW_BRANCH_AT_DIALOG = "new-branch-at";

/** The id of the dialog that asks about Working Changes before „Branch hier anlegen“. */
export const NEW_BRANCH_AT_CHANGES_DIALOG = "new-branch-at-with-changes";

/** How many commits the history loads at once; more load while the list is scrolled. */
export const HISTORY_PAGE_SIZE = 50;

/** The width of a lane, the height of a row and the radius of a node in the graph, in px. */
const LANE_WIDTH = 14;
const ROW_HEIGHT = 30;
const NODE_RADIUS = 4;

/** The classes that colour the lanes one after the other (`GitPanel.css`). */
const LANE_COLOURS = 6;

/** What the part shows: nothing yet, the core's message, or the commits loaded so far. */
type Loaded =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | {
      readonly kind: "loaded";
      readonly commits: readonly HistoryCommit[];
      /** Whether the last page is loaded. */
      readonly complete: boolean;
      /** The current branch, and whether the project has Working Changes. */
      readonly current: string | null;
      readonly workingChanges: boolean;
    };

/**
 * The part „Verlauf“ of the panel „Git“ (#362): the history as a graph with a lane per
 * branch, a fork where a branch starts and a line from each parent into a merge commit (the
 * lanes come from {@link historyLanes}), one row per commit with its title, author and time;
 * a click unfolds the description and the Validation Warnings of the commit. The names of the
 * branches stand at their commits. The Working Changes stand as a mark above the newest
 * commit of the current branch. The context menu of a commit offers „Branch hier anlegen“,
 * which opens the dialog {@link NEW_BRANCH_AT_DIALOG}; the new branch becomes the current one,
 * like „Neuer Branch“ (#354), and the core loads the project from that commit, which
 * `onChanged` hands to the workspace. Working Changes do not block it for good: as before
 * „Wechseln“ (#361), the dialog {@link NEW_BRANCH_AT_CHANGES_DIALOG} asks what to do with them.
 *
 * The first {@link HISTORY_PAGE_SIZE} commits load with every new `project` (so after every
 * change, switch and new branch) and after every Model Commit; further pages load when the
 * end of the list comes into view, or with „Weitere Commits laden“.
 */
export function GitHistory({
  project,
  onChanged,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  // Counts the Model Commits made, which load the history anew: a commit changes no project state.
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  const [unfolded, setUnfolded] = useState<ReadonlySet<string>>(new Set());
  const [menu, setMenu] = useState<{ x: number; y: number; commit: HistoryCommit } | null>(null);
  // Whether a page is on its way, so the end of the list does not ask twice.
  const loading = useRef(false);

  useEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    loading.current = true;
    void Promise.all([
      backend.history(0, HISTORY_PAGE_SIZE),
      backend.branches(),
      backend.workingChanges(),
    ]).then(([history, branches, changes]) => {
      loading.current = false;
      if (!current) {
        return;
      }
      if (history.status !== "ok") {
        setLoaded({ kind: "failed", message: history.error.message });
        return;
      }
      setLoaded({
        kind: "loaded",
        commits: history.data,
        complete: history.data.length < HISTORY_PAGE_SIZE,
        current: currentBranch(branches.status === "ok" ? branches.data : []),
        workingChanges: changes.status === "ok" && changes.data.entries.length > 0,
      });
    });
    return () => {
      current = false;
    };
  }, [backend, project, commits]);

  const loadMore = useCallback(async () => {
    if (loading.current || loaded.kind !== "loaded" || loaded.complete) {
      return;
    }
    loading.current = true;
    const result = await backend.history(loaded.commits.length, HISTORY_PAGE_SIZE);
    loading.current = false;
    if (result.status === "ok") {
      const page = result.data;
      setLoaded((now) =>
        now.kind === "loaded" && now.commits.length === loaded.commits.length
          ? {
              ...now,
              commits: [...now.commits, ...page],
              complete: page.length < HISTORY_PAGE_SIZE,
            }
          : now,
      );
    }
  }, [backend, loaded]);

  const openModelCommit = useOpenModelCommit();

  /**
   * „Branch hier anlegen“ of `name` at the commit `commitId`, with `choice` for Working
   * Changes; `null` is the answer „nothing yet“: if Working Changes block it, the dialog asks.
   * Returns the core's message if it did not take place for another reason, `null` otherwise.
   */
  async function tryCreateAt(
    name: string,
    commitId: string,
    choice: SwitchChoice | null,
  ): Promise<string | null> {
    const result = await backend.createBranchAt(name, commitId, choice);
    if (result.status === "ok") {
      onChanged(result.data);
      return null;
    }
    if (choice === null) {
      // The core's message is the same for every reason; Working Changes are asked for.
      const changes = await backend.workingChanges();
      if (changes.status === "ok" && changes.data.entries.length > 0) {
        askAboutChanges({ name, commitId });
        return null;
      }
    }
    return result.error.message;
  }

  const openBranchAt = useDialogFor<HistoryCommit>({
    id: NEW_BRANCH_AT_DIALOG,
    title: "Branch hier anlegen",
    // Before the dialog is opened for a commit, there is none yet.
    component: (commit: HistoryCommit | undefined) => (
      <NewBranchDialog
        dialog={NEW_BRANCH_AT_DIALOG}
        createAt={(name) =>
          commit === undefined ? Promise.resolve(null) : tryCreateAt(name, commit.id, null)
        }
      />
    ),
  });
  const askAboutChanges = useDialogFor<{ name: string; commitId: string } | undefined>({
    id: NEW_BRANCH_AT_CHANGES_DIALOG,
    title: "Du hast Änderungen, die nicht committet sind",
    component: (target) =>
      target === undefined ? (
        <></>
      ) : (
        <SwitchChangesDialog
          dialog={NEW_BRANCH_AT_CHANGES_DIALOG}
          branch={target.name}
          onCommit={() =>
            openModelCommit(() => void tryCreateAt(target.name, target.commitId, null))
          }
          onDiscard={() => tryCreateAt(target.name, target.commitId, { kind: "discard" })}
        />
      ),
  });

  if (loaded.kind === "loading") {
    return null;
  }
  if (loaded.kind === "failed") {
    return <p className="git-message">{loaded.message}</p>;
  }
  if (loaded.commits.length === 0) {
    return <p className="git-message">Noch kein Model Commit.</p>;
  }
  const { rows, laneCount } = historyLanes(loaded.commits);
  const toggle = (id: string) =>
    setUnfolded((now) => {
      const next = new Set(now);
      if (!next.delete(id)) {
        next.add(id);
      }
      return next;
    });
  // The newest commit of the current branch carries the mark of the Working Changes.
  const head =
    loaded.workingChanges && loaded.current !== null
      ? loaded.commits.findIndex((commit) => commit.branches.includes(loaded.current ?? ""))
      : -1;

  return (
    <>
      <ol className="git-history" aria-label="Verlauf">
        {loaded.commits.map((commit, index) => {
          const row = rows[index];
          if (row === undefined) {
            return null;
          }
          const open = unfolded.has(commit.id);
          return (
            <li key={commit.id} className="git-commit-item">
              {index === head ? (
                <div className="git-commit-row git-working-changes-mark">
                  <LaneGraph row={row} laneCount={laneCount} mark />
                  <span className="git-commit-text">Working Changes</span>
                </div>
              ) : null}
              <div
                className="git-commit-row"
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({ x: event.clientX, y: event.clientY, commit });
                }}
              >
                <LaneGraph row={row} laneCount={laneCount} />
                <div className="git-commit-text">
                  <button
                    type="button"
                    className="git-commit-head"
                    aria-expanded={open}
                    onClick={() => toggle(commit.id)}
                  >
                    {commit.title}
                  </button>
                  {commit.branches.map((name) => (
                    <span key={name} className="git-branch-tag">
                      {name}
                    </span>
                  ))}
                  <span className="git-commit-meta">
                    {`${commit.author}, ${formatTime(commit.time)}`}
                  </span>
                  {open ? (
                    <div className="git-commit-details">
                      {commit.description === "" ? null : <p>{commit.description}</p>}
                      {commit.warnings.length === 0 ? null : (
                        <ul aria-label="Warnungen">
                          {commit.warnings.map((warning) => (
                            <li key={warning}>{warning}</li>
                          ))}
                        </ul>
                      )}
                      {commit.description === "" && commit.warnings.length === 0 ? (
                        <p className="git-message">Keine Beschreibung.</p>
                      ) : null}
                    </div>
                  ) : null}
                </div>
              </div>
            </li>
          );
        })}
      </ol>
      {loaded.complete ? null : <MoreCommits onMore={() => void loadMore()} />}
      {menu === null ? null : (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={`Commit ${menu.commit.title}`}
          items={[
            {
              id: "branch-here",
              label: "Branch hier anlegen",
              run: () => openBranchAt(menu.commit),
            },
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}

/**
 * The button „Weitere Commits laden“ at the end of the list; it also asks for the next page
 * as soon as it comes into view, where the browser can tell (`IntersectionObserver`).
 */
function MoreCommits({ onMore }: { onMore: () => void }) {
  const button = useRef<HTMLButtonElement>(null);
  const latest = useRef(onMore);
  latest.current = onMore;
  useEffect(() => {
    const element = button.current;
    if (element === null || typeof IntersectionObserver === "undefined") {
      return;
    }
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        latest.current();
      }
    });
    observer.observe(element);
    return () => observer.disconnect();
  });
  return (
    <div className="git-actions">
      <button ref={button} type="button" className="btn" onClick={onMore}>
        Weitere Commits laden
      </button>
    </div>
  );
}

/**
 * The lanes of one row as an SVG: the lines that pass, those that join the node from above,
 * the node, and the lines to the parents below. With `mark` the row stands above a commit and
 * shows the Working Changes: an open node in the lane of the commit, with a dashed line down
 * to it, and the other lanes pass through.
 */
function LaneGraph({
  row,
  laneCount,
  mark = false,
}: {
  row: HistoryRow;
  laneCount: number;
  mark?: boolean;
}) {
  const x = (lane: number) => LANE_WIDTH * lane + LANE_WIDTH / 2;
  const middle = ROW_HEIGHT / 2;
  const line = (from: number, fromY: number, to: number, toY: number, lane: number) => (
    <line
      key={`${fromY}-${from}-${toY}-${to}`}
      className={`git-lane git-lane-${lane % LANE_COLOURS}`}
      x1={x(from)}
      y1={fromY}
      x2={x(to)}
      y2={toY}
    />
  );
  const straight = (lane: number) => line(lane, 0, lane, ROW_HEIGHT, lane);
  return (
    <svg
      className="git-graph"
      width={LANE_WIDTH * laneCount}
      height={ROW_HEIGHT}
      aria-hidden="true"
    >
      {row.passing.map(straight)}
      {mark ? (
        <>
          {row.incoming ? straight(row.lane) : null}
          {row.joining.map(straight)}
          <line
            className={`git-lane git-lane-dashed git-lane-${row.lane % LANE_COLOURS}`}
            x1={x(row.lane)}
            y1={middle}
            x2={x(row.lane)}
            y2={ROW_HEIGHT}
          />
          <circle
            className={`git-node git-node-open git-lane-${row.lane % LANE_COLOURS}`}
            cx={x(row.lane)}
            cy={middle}
            r={NODE_RADIUS}
          />
        </>
      ) : (
        <>
          {row.incoming ? line(row.lane, 0, row.lane, middle, row.lane) : null}
          {row.joining.map((lane) => line(lane, 0, row.lane, middle, lane))}
          {row.outgoing.map((lane) => line(row.lane, middle, lane, ROW_HEIGHT, lane))}
          <circle
            className={`git-node git-lane-${row.lane % LANE_COLOURS}`}
            cx={x(row.lane)}
            cy={middle}
            r={NODE_RADIUS}
          />
        </>
      )}
    </svg>
  );
}

/** The current branch of `branches`, if there is one. */
function currentBranch(branches: readonly ModelBranch[]): string | null {
  return branches.find((branch) => branch.current)?.name ?? null;
}

/** The time of a commit, `seconds` since 1970, as the user's locale writes date and time. */
function formatTime(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString("de-DE", {
    dateStyle: "short",
    timeStyle: "short",
  });
}
