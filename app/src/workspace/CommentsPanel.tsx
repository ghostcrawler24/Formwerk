import { useEffect, useState } from "react";

import type { CommentThread, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import "./CommentsPanel.css";

/** The id of the panel „Kommentare“ (#383) with the layout contract. */
export const COMMENTS_PANEL = "comments";

/** The title of the panel „Kommentare“. */
export const COMMENTS_TITLE = "Kommentare";

/**
 * The panel „Kommentare“ (#383): the Comment Threads of the project, each with its ID and
 * the components it is attached to, then its entries by time with author, time and text. It
 * loads them anew with every new `project`, e.g. after „Kommentar anlegen“ or Rückgängig. A
 * click on a thread selects its components in the view shown and moves the view to the
 * first.
 */
export function CommentsPanel({
  project,
  targets,
}: {
  project: ProjectState;
  targets: SelectionTargets;
}) {
  const backend = useBackend();
  const target = useCurrentSelectionTarget(targets);
  // `null` until loaded; a failed load shows nothing.
  const [threads, setThreads] = useState<readonly CommentThread[] | null>(null);

  useEffect(() => {
    let current = true;
    void backend.commentThreads().then((result) => {
      if (current && result.status === "ok") {
        setThreads(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project]);

  const show = (thread: CommentThread) => {
    target?.select(thread.objectRefs, "replace");
    const first = thread.objectRefs[0];
    if (first !== undefined) {
      target?.reveal?.(first);
    }
  };

  if (threads === null) {
    return null;
  }
  if (threads.length === 0) {
    return <p className="comments-empty">Keine Kommentare.</p>;
  }
  return (
    <ul className="comments-threads">
      {threads.map((thread) => (
        <li key={thread.id} className="comment-thread" aria-label={thread.id}>
          <button type="button" className="comment-thread-head" onClick={() => show(thread)}>
            <span className="comment-thread-id">{thread.id}</span>
            {" · "}
            <span className="comment-thread-components">{thread.objectRefs.join(", ")}</span>
          </button>
          {thread.entries.map((entry) => (
            <article key={entry.key} className="comment-entry">
              <p className="comment-entry-meta">
                <span className="comment-entry-author">{entry.author}</span>{" "}
                <time dateTime={entry.time}>{shownTime(entry.time)}</time>
              </p>
              <p className="comment-entry-text">{entry.text}</p>
            </article>
          ))}
        </li>
      ))}
    </ul>
  );
}

/** `time` (RFC 3339 in UTC) as the panel shows it, in local time, e.g. „19.11.26, 11:12“. */
function shownTime(time: string): string {
  const date = new Date(time);
  return Number.isNaN(date.getTime())
    ? time
    : date.toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" });
}
