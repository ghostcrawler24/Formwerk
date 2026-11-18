/** A commit as the lanes need it: its ID and the IDs of its parents, first parent first. */
export interface LaneCommit {
  readonly id: string;
  readonly parents: readonly string[];
}

/**
 * One row of the history graph (#362): the node of a commit in its `lane`, and the lines
 * between this row and its neighbours, as lane numbers from the left (0 is the leftmost).
 */
export interface HistoryRow {
  readonly id: string;
  /** The lane of the node. */
  readonly lane: number;
  /** Whether a line comes into the node from the row above, in its own lane. */
  readonly incoming: boolean;
  /** The lanes whose line runs straight through the row, at another commit's node. */
  readonly passing: readonly number[];
  /** The lanes whose line from above ends at this node (branches that join here). */
  readonly joining: readonly number[];
  /**
   * The lanes the lines from the node to its parents run down in, first parent first: the
   * same lane for a first parent that has none yet, a lane of its own for a further parent
   * (merge), the existing lane of a parent that another line leads to already. A commit
   * without parents has none.
   */
  readonly outgoing: readonly number[];
}

/** The rows of a history and how many lanes run side by side at most. */
export interface HistoryLanes {
  readonly rows: readonly HistoryRow[];
  readonly laneCount: number;
}

/**
 * Works out the lanes of the history graph from the parents of the commits, which come
 * newest first with every commit before its parents (topological order, as the core lists
 * them). A lane is a line that leads down to the commit it waits for: a commit takes the
 * lane that waits for it, or, at the tip of a branch, the first free one; its first parent
 * stays in that lane, so a branch keeps its lane, and every further parent (a merge) gets
 * a lane, a new one unless a line leads to it already. Several lanes waiting for the same
 * commit join at its node. A parent that is not in the list (the next page is not loaded
 * yet) keeps its lane open to the last row.
 */
export function historyLanes(commits: readonly LaneCommit[]): HistoryLanes {
  // The commit each lane waits for; `null` for a free lane.
  const waiting: (string | null)[] = [];
  const rows: HistoryRow[] = [];

  const freeLane = () => {
    const free = waiting.indexOf(null);
    if (free >= 0) {
      return free;
    }
    waiting.push(null);
    return waiting.length - 1;
  };

  for (const { id, parents } of commits) {
    const arriving = waiting.flatMap((target, lane) => (target === id ? [lane] : []));
    const incoming = arriving.length > 0;
    const lane = arriving[0] ?? freeLane();
    const joining = arriving.slice(1);
    const passing = waiting.flatMap((target, other) =>
      target !== null && target !== id ? [other] : [],
    );
    for (const joined of arriving) {
      waiting[joined] = null;
    }
    const outgoing: number[] = [];
    parents.forEach((parent, index) => {
      if (index === 0) {
        // The first parent stays in the lane of the node, also where another lane waits for
        // the same commit: the lanes join at its node.
        waiting[lane] = parent;
        outgoing.push(lane);
        return;
      }
      const existing = waiting.indexOf(parent);
      const target = existing >= 0 ? existing : freeLane();
      waiting[target] = parent;
      outgoing.push(target);
    });
    rows.push({ id, lane, incoming, passing, joining, outgoing });
  }
  return { rows, laneCount: highestLane(rows) + 1 };
}

/** The highest lane any row uses, -1 for none. */
function highestLane(rows: readonly HistoryRow[]): number {
  return rows.reduce(
    (highest, row) =>
      Math.max(highest, row.lane, ...row.passing, ...row.joining, ...row.outgoing),
    -1,
  );
}
