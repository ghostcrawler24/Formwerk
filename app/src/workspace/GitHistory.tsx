import { useCallback, useEffect, useId, useRef, useState, type CSSProperties } from "react";

import type {
  HistoryCommit,
  ModelBranch,
  ProjectState,
  SwitchChoice,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { useAnswerEffect, useLoad, useProject } from "../project/ProjectContext";
import { BRANCHES } from "../project/questions";
import { useKeptState } from "../project/useKeptState";
import { CHANGES_PANEL } from "./ChangesPanel";
import { CommitHover, useCommitHover } from "./CommitHover";
import { CommitText } from "./CommitText";
import { ContextMenu } from "./ContextMenu";
import { NewBranchDialog, SwitchChangesDialog } from "./GitBranches";
import { historyLanes, type HistoryRow } from "./HistoryLanes";
import { useOpenModelCommit } from "./ModelCommitDialog";
import { useUnsavedLostQuestion } from "./UnsavedLostDialog";

/** The id of the dialog „Branch hier anlegen“ with the layout contract. */
export const NEW_BRANCH_AT_DIALOG = "new-branch-at";

/** The id of the dialog that asks about Working Changes before „Branch hier anlegen“. */
export const NEW_BRANCH_AT_CHANGES_DIALOG = "new-branch-at-with-changes";

/** The id of the dialog before „Branch hier anlegen“ loses something unsaved of a Saved View (#579). */
export const NEW_BRANCH_AT_UNSAVED_DIALOG = "new-branch-at-with-unsaved";

/** How many commits the history loads at once; more load while the list is scrolled. */
export const HISTORY_PAGE_SIZE = 50;

/**
 * The width of a lane, the height of the node below the top of a row (the middle of the first
 * line of text), the depth at which a line that changes lane runs straight again, and the
 * radius of a node in the graph, in px. A commit is two lines of text, 40 px high, the row of
 * the Working Changes one line, 26 px (`GitPanel.css`); the curves stay in the upper part.
 */
const LANE_WIDTH = 12;
const NODE_Y = 13;
const CURVE_END = 30;
const NODE_RADIUS = 3;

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
      /** The current branch. */
      readonly current: string | null;
    };

/**
 * The part „Verlauf“ of the panel „Git“ (#362): the history as a graph with a lane per
 * branch, a fork where a branch starts and a line from each parent into a merge commit (the
 * lanes come from {@link historyLanes}), one row per commit with its title, author and time;
 * a click unfolds the description and the Validation Warnings of the commit. The names of the
 * branches stand at their commits, the remote-tracking ones (`origin/main`, #405) drawn apart
 * from them. The Working Changes stand as a mark above the newest
 * commit of the current branch. The context menu of a commit offers „Branch hier anlegen“,
 * which opens the dialog {@link NEW_BRANCH_AT_DIALOG}; the new branch becomes the current one,
 * like „Neuer Branch“ (#354), and the core loads the project from that commit, which
 * `onChanged` hands to the workspace. Working Changes do not block it for good: as before
 * „Wechseln“ (#361), the dialog {@link NEW_BRANCH_AT_CHANGES_DIALOG} asks what to do with them, and
 * {@link NEW_BRANCH_AT_UNSAVED_DIALOG} before it if the commit lacks a Saved View with something
 * unsaved (#579).
 * „Mit aktuellem Stand vergleichen“ (#394) hands the commit to `onCompare`, which puts a floor
 * plan into the Compare Mode against it and answers with the ID of its tab (`null` without
 * one); the tab and the panel „Änderungen“ are shown once they are there.
 *
 * A commit is two lines (#425): its title, cut off with „…“, with the names of its branches
 * beside it, and below it author and time. Resting the pointer on a commit opens its hover
 * ({@link CommitHover}), the keyboard focus on its title at once; `github` is the page of the
 * repository on GitHub, for „Auf GitHub öffnen“ there, `null` without one.
 *
 * The first {@link HISTORY_PAGE_SIZE} commits load after every switch, new branch, merge, Pull and
 * Model Commit, not after a change of the model; further pages load when the end of the list
 * comes into view, or with „Weitere Commits laden“. Whether the project `hasWorkingChanges`, which
 * the mark needs, comes with the state itself (#629).
 */
export function GitHistory({
  hasWorkingChanges,
  onChanged,
  onCompare,
  github,
}: {
  hasWorkingChanges: boolean;
  onChanged: (state: ProjectState) => void;
  onCompare: (commitId: string) => string | null;
  github: string | null;
}) {
  const backend = useBackend();
  const load = useLoad();
  const contract = useLayoutContract();
  const idAliases = useProject(idAliasesOf);
  // The tab compared from the context menu, shown once its Compare Mode is registered.
  const [compared, setCompared] = useState<string | null>(null);
  useEffect(() => {
    if (compared !== null) {
      contract.openTab(compared);
      contract.showPanel(CHANGES_PANEL);
      setCompared(null);
    }
  }, [contract, compared]);
  const [loaded, setLoaded] = useKeptState<Loaded>({ kind: "loading" });
  const [unfolded, setUnfolded] = useState<ReadonlySet<string>>(new Set());
  const [menu, setMenu] = useState<{ x: number; y: number; commit: HistoryCommit } | null>(null);
  // Whether a page is on its way, so the end of the list does not ask twice.
  const loading = useRef(false);
  const hover = useCommitHover();
  const hoverId = useId();
  // Whether the focus comes from the pointer, which opens no hover at once.
  const pressed = useRef(false);

  useAnswerEffect(["repository"], (failed) => {
    // Only the answer for the newest state counts.
    let current = true;
    loading.current = true;
    void Promise.all([
      backend.history(0, HISTORY_PAGE_SIZE),
      load(BRANCHES),
    ]).then(([history, branches]) => {
      loading.current = false;
      if (!current) {
        return;
      }
      if (history.status === "error" || branches.status === "error") {
        failed();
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
      });
    });
    return () => {
      current = false;
    };
  }, [backend, load, setLoaded]);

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
  }, [backend, loaded, setLoaded]);

  const openModelCommit = useOpenModelCommit();

  /**
   * „Branch hier anlegen“ of `name` at the commit `commitId`, with `choice` for Working
   * Changes; `null` is the answer „nothing yet“: if Working Changes block it, the dialog asks.
   * Returns the core's message if it did not take place for another reason, `null` otherwise.
   */
  async function tryCreateAt(
    name: string,
    code: string,
    commitId: string,
    choice: SwitchChoice | null,
  ): Promise<string | null> {
    const result = await backend.createBranchAt(name, code, commitId, choice);
    if (result.status === "ok") {
      onChanged(result.data);
      return null;
    }
    if (choice === null) {
      // The core's message is the same for every reason; Working Changes are asked for.
      const changes = await backend.workingChanges();
      if (changes.status === "ok" && changes.data.entries.length > 0) {
        askAboutChanges({ name, code, commitId });
        return null;
      }
    }
    return result.error.message;
  }

  // The commit may lack a Saved View with something unsaved (#579), as before a switch.
  const askAboutUnsaved = useUnsavedLostQuestion(NEW_BRANCH_AT_UNSAVED_DIALOG, onChanged);

  const openBranchAt = useDialogFor<HistoryCommit>({
    id: NEW_BRANCH_AT_DIALOG,
    title: "Branch hier anlegen",
    // Before the dialog is opened for a commit, there is none yet.
    component: (commit: HistoryCommit | undefined) => (
      <NewBranchDialog
        dialog={NEW_BRANCH_AT_DIALOG}
        createAt={(name, code) =>
          commit === undefined
            ? Promise.resolve(null)
            : askAboutUnsaved(name, commit.id, () => tryCreateAt(name, code, commit.id, null))
        }
      />
    ),
  });
  const askAboutChanges = useDialogFor<{ name: string; code: string; commitId: string } | undefined>({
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
            openModelCommit(() => void tryCreateAt(target.name, target.code, target.commitId, null))
          }
          onDiscard={() => tryCreateAt(target.name, target.code, target.commitId, { kind: "discard" })}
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
  // The graph stands at the left of the row, over its whole height; the text makes room for it.
  const graphWidth = { "--graph-width": `${LANE_WIDTH * laneCount}px` } as CSSProperties;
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
    hasWorkingChanges && loaded.current !== null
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
                <div className="git-commit-row git-working-changes-mark" style={graphWidth}>
                  <LaneGraph row={row} laneCount={laneCount} mark />
                  <span className="git-commit-text">Working Changes</span>
                </div>
              ) : null}
              <div
                className="git-commit-row"
                style={graphWidth}
                onMouseEnter={(event) => hover.point(commit, event.currentTarget)}
                onMouseLeave={hover.leave}
                onContextMenu={(event) => {
                  event.preventDefault();
                  hover.close();
                  setMenu({ x: event.clientX, y: event.clientY, commit });
                }}
              >
                <LaneGraph row={row} laneCount={laneCount} />
                <div className="git-commit-text">
                  <div className="git-commit-line">
                    <button
                      type="button"
                      className="git-commit-head"
                      aria-expanded={open}
                      aria-describedby={hover.shown?.commit.id === commit.id ? hoverId : undefined}
                      onMouseDown={() => {
                        pressed.current = true;
                      }}
                      onFocus={(event) => {
                        const row = event.currentTarget.closest<HTMLElement>(".git-commit-row");
                        if (!pressed.current && row !== null) {
                          hover.focus(commit, row);
                        }
                        pressed.current = false;
                      }}
                      onBlur={(event) => {
                        if (!document.getElementById(hoverId)?.contains(event.relatedTarget)) {
                          hover.close();
                        }
                      }}
                      onClick={() => toggle(commit.id)}
                    >
                      <CommitText text={commit.title} aliases={idAliases} />
                    </button>
                    <BranchTags commit={commit} />
                  </div>
                  <span className="git-commit-meta">
                    {`${commit.author} · ${formatTime(commit.time)}`}
                  </span>
                  {open ? (
                    <div className="git-commit-details">
                      {commit.description === "" ? null : (
                        <p>
                          <CommitText text={commit.description} aliases={idAliases} />
                        </p>
                      )}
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
      {hover.shown === null ? null : (
        <CommitHover
          id={hoverId}
          hovered={hover.shown}
          tags={
            hasBranches(hover.shown.commit) ? <BranchTags commit={hover.shown.commit} /> : null
          }
          github={github}
          aliases={idAliases}
          onEnter={hover.stay}
          onLeave={hover.leave}
          onClose={hover.close}
        />
      )}
      {menu === null ? null : (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={`Commit ${menu.commit.title}`}
          items={[
            {
              id: "branch-here",
              changesProject: true,
              label: "Branch hier anlegen",
              run: () => openBranchAt(menu.commit),
            },
            {
              id: "compare",
              label: "Mit aktuellem Stand vergleichen",
              run: () => setCompared(onCompare(menu.commit.id)),
            },
          ]}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}

const idAliasesOf = (project: ProjectState) => project.idAliases;

/**
 * The names of the branches at `commit`, the local ones first, then the remote-tracking ones
 * (`origin/main`, #405) drawn apart from them; nothing without any.
 */
function BranchTags({ commit }: { commit: HistoryCommit }) {
  if (!hasBranches(commit)) {
    return null;
  }
  const remote = commit.remoteBranches ?? [];
  return (
    <span className="git-branch-tags">
      {commit.branches.map((name) => (
        <span key={name} className="git-branch-tag">
          {name}
        </span>
      ))}
      {remote.map((name) => (
        <span key={name} className="git-branch-tag git-remote-branch-tag" title="Stand auf dem Remote">
          {name}
        </span>
      ))}
    </span>
  );
}

/** Whether a branch, local or remote-tracking, stands at `commit`. */
function hasBranches(commit: HistoryCommit): boolean {
  return commit.branches.length > 0 || (commit.remoteBranches?.length ?? 0) > 0;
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
 * the node, and the lines to the parents below. The SVG fills the whole row, which is taller
 * when a commit is unfolded: lines that go on below end at the bottom edge (`100%`), so the
 * lines of the rows join into one line from node to node. The node stands beside the first
 * line of text ({@link NODE_Y}). A line that changes lane is a curve within the first
 * {@link CURVE_END} px (at the node it leaves, or ends in), then runs straight. With `mark`
 * the row stands above a commit and shows the Working Changes: an open node in the lane of
 * the commit, with a dashed line down to it, and the other lanes pass through.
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
  const middle = NODE_Y;
  const colour = (lane: number) => `git-lane git-lane-${lane % LANE_COLOURS}`;
  /** A straight line in `lane` from `fromY` to `toY`, `null` for the bottom edge of the row. */
  const line = (lane: number, fromY: number, toY: number | null, key = "") => (
    <line
      key={`${key}${fromY}-${lane}`}
      className={colour(lane)}
      x1={x(lane)}
      y1={fromY}
      x2={x(lane)}
      y2={toY ?? "100%"}
    />
  );
  /** A curve between two lanes that starts and ends upright, `lane` gives it its colour. */
  const curve = (key: string, lane: number, fromX: number, fromY: number, toX: number, toY: number) => {
    const bend = (toY - fromY) * 0.6;
    return (
      <path
        key={key}
        className={colour(lane)}
        d={`M ${fromX} ${fromY} C ${fromX} ${fromY + bend} ${toX} ${toY - bend} ${toX} ${toY}`}
      />
    );
  };
  const straight = (lane: number) => line(lane, 0, null);
  return (
    <svg className="git-graph" width={LANE_WIDTH * laneCount} aria-hidden="true">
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
            y2="100%"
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
          {row.incoming ? line(row.lane, 0, middle) : null}
          {row.joining.map((lane) =>
            curve(`join-${lane}`, lane, x(lane), 0, x(row.lane), middle),
          )}
          {row.outgoing.map((lane) =>
            lane === row.lane
              ? line(lane, middle, null, "out-")
              : [
                  curve(`fork-${lane}`, lane, x(row.lane), middle, x(lane), CURVE_END),
                  line(lane, CURVE_END, null, "on-"),
                ],
          )}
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
