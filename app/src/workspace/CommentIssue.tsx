import { useState, type ReactNode } from "react";

import type {
  ChangeResult,
  CommentThread,
  ErrorMessage,
  GithubIssue,
  IssueTextPart,
} from "../backend/BackendClient";
import type { Result } from "../backend/bindings";
import { useBackend } from "../backend/BackendContext";
import { ContextMenu } from "./ContextMenu";
import "./CommentIssue.css";

/** The issues to choose from, why there are none, or that they are loading; `null` for no choice. */
type Choice = { issues: readonly GithubIssue[] } | { refusal: string } | "loading" | null;

/**
 * The link of a Comment Thread to an issue on GitHub (#414), in the head of the thread: the
 * issue as a link `#<n> <Titel>` (without the title until the list of issues is read) that
 * opens its page, and the menu *Issue* with *Als Issue anlegen*, *Mit Issue verknüpfen…* and
 * *Verknüpfung lösen*. All three are changes of the project (Undo Steps), which go to
 * `change`; *Mit Issue verknüpfen…* lists the issues of the repository to choose from. The
 * menu is there only for a project whose Remote lies on GitHub (`onGithub`) or a thread that
 * is linked already (to be able to release it).
 */
export function ThreadIssue({
  thread,
  onGithub,
  busy,
  change,
}: {
  thread: CommentThread;
  /** Whether the Remote of the project lies on GitHub. */
  onGithub: boolean;
  busy: boolean;
  /** Makes a change of the thread, see `ThreadItem`. */
  change: (make: () => Promise<Result<ChangeResult, ErrorMessage>>) => Promise<void>;
}) {
  const backend = useBackend();
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const [choice, setChoice] = useState<Choice>(null);
  const issue = thread.issue ?? null;

  async function chooseIssue() {
    setChoice("loading");
    const result = await backend.githubIssues();
    setChoice(result.status === "ok" ? { issues: result.data } : { refusal: result.error.message });
  }

  const items = [
    ...(issue === null
      ? [
          {
            id: "create",
            label: "Als Issue anlegen",
            run: () => void change(() => backend.createIssueFromComment(thread.id)),
          },
        ]
      : []),
    { id: "link", label: "Mit Issue verknüpfen…", run: () => void chooseIssue() },
    ...(issue === null
      ? []
      : [
          {
            id: "unlink",
            label: "Verknüpfung lösen",
            run: () => void change(() => backend.unlinkCommentFromIssue(thread.id)),
          },
        ]),
  ].filter((item) => onGithub || item.id === "unlink");

  return (
    <div className="comment-issue">
      {issue === null ? null : (
        <a
          className="comment-issue-link"
          href={issue.url}
          onClick={(event) => {
            event.preventDefault();
            void backend.openGithubPage(issue.url);
          }}
        >
          {issueText(issue)}
        </a>
      )}
      {items.length === 0 ? null : (
        <button
          type="button"
          className="btn comment-issue-menu"
          aria-label="Issue-Menü"
          aria-haspopup="menu"
          aria-expanded={menuAt !== null}
          disabled={busy}
          onClick={(event) => {
            const box = event.currentTarget.getBoundingClientRect();
            setMenuAt({ x: box.left, y: box.bottom });
          }}
        >
          Issue
        </button>
      )}
      {menuAt === null ? null : (
        <ContextMenu
          x={menuAt.x}
          y={menuAt.y}
          items={items}
          label="Issue"
          onClose={() => setMenuAt(null)}
        />
      )}
      {choice === null ? null : (
        <IssueChoice
          choice={choice}
          onChoose={(number) => {
            setChoice(null);
            void change(() => backend.linkCommentToIssue(thread.id, number));
          }}
          onCancel={() => setChoice(null)}
        />
      )}
    </div>
  );
}

/** The issue of a thread as its head shows it: `#12 Titel`, without the title until it is known. */
export function issueText(issue: { number: number; title: string | null }): string {
  return issue.title === null ? `#${issue.number}` : `#${issue.number} ${issue.title}`;
}

/** The list of issues to choose from, or why there is none. */
function IssueChoice({
  choice,
  onChoose,
  onCancel,
}: {
  choice: Exclude<Choice, null>;
  onChoose: (number: number) => void;
  onCancel: () => void;
}): ReactNode {
  return (
    <div role="group" aria-label="Issue wählen" className="comment-issue-choice">
      {choice === "loading" ? (
        <p className="comment-issue-note">Issues werden geladen …</p>
      ) : "refusal" in choice ? (
        <p className="comment-issue-note" role="alert">
          {choice.refusal}
        </p>
      ) : choice.issues.length === 0 ? (
        <p className="comment-issue-note">Keine Issues.</p>
      ) : (
        <ul className="comment-issue-list">
          {choice.issues.map((issue) => (
            <li key={issue.number}>
              <button
                type="button"
                className="comment-issue-pick"
                onClick={() => onChoose(issue.number)}
              >
                #{issue.number} {plain(issue.title)}
              </button>
            </li>
          ))}
        </ul>
      )}
      <button type="button" className="btn" onClick={onCancel}>
        Abbrechen
      </button>
    </div>
  );
}

/** A text of an issue cut into parts, as the plain text it was. */
function plain(parts: readonly IssueTextPart[]): string {
  return parts
    .map((part) =>
      part.kind === "text" ? part.text : part.kind === "issue" ? `#${part.number}` : `#${part.id}`,
    )
    .join("");
}
