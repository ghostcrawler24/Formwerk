import { memo, useEffect, useRef, useState, type FormEvent, type RefObject } from "react";

import type { CommentThread } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { COMMENT_THREADS } from "../project/questions";
import { useKeptState } from "../project/useKeptState";
import { useReferenceIndex, type ReferenceIndex } from "./AiReferences";
import type { ChangeHandler } from "./Changes";
import { ThreadIssue, issueText } from "./CommentIssue";
import { useRemoteOnGithub } from "./IssuesPanel";
import { ReferenceText } from "./References";
import {
  useCurrentSelectionTarget,
  type SelectionTarget,
  type SelectionTargets,
} from "./SelectionTarget";
import "./CommentsPanel.css";

/** The id of the panel „Kommentare“ (#383) with the layout contract. */
export const COMMENTS_PANEL = "comments";

/** The title of the panel „Kommentare“. */
export const COMMENTS_TITLE = "Kommentare";

/** Which threads the panel lists (#387): the open ones, the done ones, all. */
type Filter = "open" | "resolved" | "all";

const FILTERS: readonly { value: Filter; label: string }[] = [
  { value: "all", label: "Alle" },
  { value: "open", label: "Offen" },
  { value: "resolved", label: "Erledigt" },
];

/** What the panel says of a component of a thread that the project no longer has. */
export const COMPONENT_DELETED = "Bauteil gelöscht";

/**
 * The panel „Kommentare“ (#383, #387): the Comment Threads of the project, each with its ID
 * and the components it is attached to, then its entries by time with author, time and text
 * (`#wall-001` in a text is a reference like in the chat with the AI), a field „Antwort“ and
 * the button *Erledigt* / *Wieder öffnen*; both are changes of the project, which go to
 * `handleChange`. A component the project no longer has is marked „Bauteil gelöscht“, the
 * thread stays. The list can be filtered to open, done or all threads and to those at the
 * selection of the view shown. It loads the threads anew whenever they may have changed, e.g. after
 * „Kommentar anlegen“ or Rückgängig. A click on a thread selects its components in the view
 * shown and moves the view to the first. With a `branch` (#393) it lists the Comment Threads of
 * that Model Branch instead, those of its last commit (`branchCommentThreads`), anew with every
 * Model Commit: the panel beside a view only to look at, for the branch it shows. Those are
 * only to look at, without the field „Antwort“ and the buttons *Erledigt* / *Wieder öffnen*.
 */
export const CommentsPanel = memo(function CommentsPanel({
  targets,
  handleChange,
  shown = null,
  branch = null,
}: {
  targets: SelectionTargets;
  handleChange: ChangeHandler;
  /**
   * The thread to show, e.g. that of a bubble in the floor plan (#388): the panel marks it
   * (`aria-current`) and scrolls to it; each new `signal` shows it again.
   */
  shown?: { readonly threadId: string; readonly signal: number } | null;
  /** The branch whose comments the panel lists; `null` for the current one, with its changes. */
  branch?: string | null;
}) {
  const backend = useBackend();
  const target = useCurrentSelectionTarget(targets);
  const index = useReferenceIndex();
  // `null` until loaded; a failed load shows nothing and is tried again with the next state.
  const [threads, setThreads] = useKeptState<readonly CommentThread[] | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [onlySelection, setOnlySelection] = useState(false);
  const onGithub = useRemoteOnGithub();

  const load = useLoad();
  // Those of a branch are the ones of its last commit, but the titles of their issues are too.
  useAnswerEffect(branch === null ? ["comments"] : ["comments", "repository"], (failed) => {
    let current = true;
    const loading =
      branch === null ? load(COMMENT_THREADS) : backend.branchCommentThreads(branch);
    void loading.then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setThreads(result.data);
      } else {
        failed();
      }
    });
    return () => {
      current = false;
    };
  }, [backend, load, branch]);

  const show = (thread: CommentThread) => {
    target?.select(thread.objectRefs, "replace");
    const first = thread.objectRefs[0];
    if (first !== undefined) {
      target?.reveal?.([first]);
    }
  };

  // The thread to show, once the threads are loaded.
  const shownThread = useRef<HTMLLIElement | null>(null);
  useEffect(() => {
    shownThread.current?.scrollIntoView?.({ block: "nearest" });
  }, [shown, threads]);

  if (threads === null) {
    return null;
  }
  if (threads.length === 0) {
    return <p className="comments-empty">Keine Kommentare.</p>;
  }
  const listed = threads.filter(
    (thread) =>
      (filter === "all" || thread.resolved === (filter === "resolved")) &&
      (!onlySelection || thread.objectRefs.some((id) => target?.ids.has(id) === true)),
  );
  return (
    <>
      <div className="comments-filter">
        <select
          aria-label="Anzeigen"
          value={filter}
          onChange={(event) => setFilter(event.target.value as Filter)}
        >
          {FILTERS.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
        <label>
          <input
            type="checkbox"
            checked={onlySelection}
            onChange={(event) => setOnlySelection(event.target.checked)}
          />{" "}
          Nur Auswahl
        </label>
      </div>
      {listed.length === 0 ? (
        <p className="comments-empty">Keine Kommentare.</p>
      ) : (
        <ul className="comments-threads">
          {listed.map((thread) => (
            <ThreadItem
              key={thread.id}
              thread={thread}
              index={index}
              target={target}
              handleChange={handleChange}
              onGithub={onGithub}
              readOnly={branch !== null}
              onShow={() => show(thread)}
              shown={thread.id === shown?.threadId ? shownThread : null}
            />
          ))}
        </ul>
      )}
    </>
  );
});

/** One thread of the panel: head, entries, the reply field and *Erledigt* / *Wieder öffnen*. */
function ThreadItem({
  thread,
  index,
  target,
  handleChange,
  onGithub,
  readOnly,
  onShow,
  shown,
}: {
  thread: CommentThread;
  index: ReferenceIndex;
  target: SelectionTarget | null;
  handleChange: ChangeHandler;
  /** Whether the Remote of the project lies on GitHub (#414): the menu *Issue*. */
  onGithub: boolean;
  /** A thread of another branch (#393): to look at, nothing to change. */
  readOnly: boolean;
  onShow: () => void;
  /** Set for the thread the panel is to show (#388): marked, and the ref the panel scrolls to. */
  shown: RefObject<HTMLLIElement | null> | null;
}) {
  const backend = useBackend();
  const [reply, setReply] = useState("");
  // While the core writes a change of this thread.
  const [busy, setBusy] = useState(false);
  // Only once the index is loaded can a component be called gone.
  // The index is that of the project, not of another branch.
  const gone = (id: string) =>
    !readOnly &&
    index.parameters !== null && !index.components.some((entry) => entry.id === id);

  async function change(make: () => ReturnType<typeof backend.replyToComment>, clear: boolean) {
    if (busy) {
      return;
    }
    setBusy(true);
    try {
      const result = await make();
      if (handleChange(result) === "accepted" && clear) {
        setReply("");
      }
    } finally {
      setBusy(false);
    }
  }

  const answer = (event: FormEvent) => {
    event.preventDefault();
    if (reply.trim() !== "") {
      void change(() => backend.replyToComment(thread.id, reply), true);
    }
  };

  return (
    <li
      className={thread.resolved ? "comment-thread comment-thread-resolved" : "comment-thread"}
      aria-label={thread.id}
      aria-current={shown === null ? undefined : "true"}
      ref={shown ?? undefined}
    >
      <button type="button" className="comment-thread-head" onClick={onShow}>
        <span className="comment-thread-id">{thread.id}</span>
        {" · "}
        <span className="comment-thread-components">{thread.objectRefs.join(", ")}</span>
        {thread.objectRefs.filter(gone).map((id) => (
          <span key={id} className="comment-thread-gone">
            {" "}
            ({id}: {COMPONENT_DELETED})
          </span>
        ))}
      </button>
      {readOnly ? (
        thread.issue == null ? null : (
          <p className="comment-issue">
            <span className="comment-issue-link">{issueText(thread.issue)}</span>
          </p>
        )
      ) : (
        <ThreadIssue
          thread={thread}
          onGithub={onGithub}
          busy={busy}
          change={(make) => change(make, false)}
        />
      )}
      {thread.resolved ? <p className="comment-thread-state">Erledigt</p> : null}
      {thread.entries.map((entry) => (
        <article key={entry.key} className="comment-entry">
          <p className="comment-entry-meta">
            <span className="comment-entry-author">{entry.author}</span>{" "}
            <time dateTime={entry.time}>{shownTime(entry.time)}</time>
          </p>
          <p className="comment-entry-text">
            <ReferenceText text={entry.text} index={index} target={target} />
          </p>
        </article>
      ))}
      {readOnly ? null : (
      <form className="comment-reply" onSubmit={answer}>
        <input
          type="text"
          aria-label="Antwort"
          placeholder="Antworten …"
          value={reply}
          onChange={(event) => setReply(event.target.value)}
        />
        <button type="submit" className="btn" disabled={busy || reply.trim() === ""}>
          Antworten
        </button>
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() =>
            void change(() => backend.resolveComment(thread.id, !thread.resolved), false)
          }
        >
          {thread.resolved ? "Wieder öffnen" : "Erledigt"}
        </button>
      </form>
      )}
    </li>
  );
}

/** `time` (RFC 3339 in UTC) as the panel shows it, in local time, e.g. „19.11.26, 11:12“. */
function shownTime(time: string): string {
  const date = new Date(time);
  return Number.isNaN(date.getTime())
    ? time
    : date.toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" });
}
