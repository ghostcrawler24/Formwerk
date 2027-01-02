import { memo, useEffect, useRef, useState } from "react";

import type {
  GithubIssue,
  IssueTextPart,
  ProjectIdAlias,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { useAnswerEffect, useLoad, useProject } from "../project/ProjectContext";
import { REMOTE_ON_GITHUB } from "../project/questions";
import { useKeptState } from "../project/useKeptState";
import { SymbolButton } from "../layout/SymbolButton";
import { SignInAgain, useOnGithubAccountChange, useStartGithubSignIn } from "./GithubAccount";
import { useOpenIssueDialog } from "./IssueDialog";
import { earlierTooltip, shownId } from "./IdAliases";
import { useIssuesInfobox } from "./IssuesInfobox";
import { ReferenceLink } from "./References";
import {
  useCurrentSelectionTarget,
  type SelectionTarget,
  type SelectionTargets,
} from "./SelectionTarget";
import "./IssuesPanel.css";

/** The id of the panel „Issues“ in the layout contract. */
export const ISSUES_PANEL = "issues";

/** Title of the panel „Issues“, and the tab of the left side it stands in (#411). */
export const ISSUES_TITLE = "Issues";
export const ISSUES_TAB = "Issues";

/** The tooltip of a reference to a component the model does not have. */
const NOT_IN_MODEL = "Nicht im Modell";

/**
 * The panel „Issues“ (#411) in its own tab beside „Git“, while the Remote of the project lies
 * on GitHub: the issues of the repository, open or closed („Offen“, „Geschlossen“), each with
 * number, title, author and labels. An issue folds out to its text and its comments (read from
 * GitHub the first time) and „Auf GitHub öffnen“; „Neu laden“ reads the list anew.
 *
 * The core cuts every text into plain text and references: `#wall-001` is a link that selects
 * the wall in `targets` like the Notizblock and the chat with the AI ({@link ReferenceLink}),
 * one to a component the model does not have is marked and tells so through `onNotice` when
 * clicked, `#12` is another issue, a link that shows it when the list has it (Story 45). The
 * list comes from GitHub when the panel appears and on „Neu laden“, a refusal of the core
 * above it, with „Mit GitHub anmelden“ beside it when GitHub no longer takes the token
 * (Story 7); a component created or deleted (a change, another branch) cuts the list the core
 * keeps anew against the model, without asking GitHub. „Neues Issue“ opens the dialog of #412 with
 * the selected components in its text; `created` counts the issues made with it (in the panel or
 * at a component), after each the list the core keeps is shown.
 *
 * While it is mounted, the infobox has the row „Issues“ of the selected component (#413,
 * {@link useIssuesInfobox}); a click there shows the issue here: its tab chosen, the list of
 * its state, the issue folded out and in view.
 */
export const IssuesPanel = memo(function IssuesPanel({
  targets,
  onNotice,
  created = 0,
}: {
  targets: SelectionTargets;
  onNotice: (message: string) => void;
  created?: number;
}) {
  const backend = useBackend();
  const aliases = useProject((project) => project.idAliases);
  const target = useCurrentSelectionTarget(targets);
  const openIssueDialog = useOpenIssueDialog();
  const [issues, setIssues] = useKeptState<GithubIssue[] | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [shown, setShown] = useState<"open" | "closed">("open");
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(new Set());
  // The first state reads the list from GitHub, every later one the list the core keeps.
  const loaded = useRef(false);
  const contract = useLayoutContract();
  const list = useRef<HTMLUListElement>(null);
  // The issue shown from the infobox, to bring into view once it is listed.
  const [revealed, setRevealed] = useState<number | null>(null);
  useIssuesInfobox(target, issues, showIssue);
  useEffect(() => {
    if (revealed !== null) {
      list.current
        ?.querySelector(`[data-issue="${revealed}"]`)
        ?.scrollIntoView?.({ block: "nearest" });
    }
  }, [revealed, shown, issues]);

  async function load() {
    setLoading(true);
    const result = await backend.githubIssues();
    setLoading(false);
    if (result.status === "ok") {
      setIssues(result.data);
      setRefusal(null);
    } else {
      setRefusal(result.error.message);
    }
  }

  useAnswerEffect(["identities"], (failed) => {
    if (!loaded.current) {
      loaded.current = true;
      void load();
      return;
    }
    // Only the answer for the newest state counts.
    let current = true;
    void backend.knownGithubIssues().then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "error") {
        failed();
      } else if (result.data.length > 0) {
        setIssues(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, created]);

  /** Folds the issue `number` in or out; the first time out, its comments are read. */
  async function toggle(issue: GithubIssue) {
    const folded = expanded.has(issue.number);
    setExpanded((numbers) => {
      const next = new Set(numbers);
      if (folded) {
        next.delete(issue.number);
      } else {
        next.add(issue.number);
      }
      return next;
    });
    if (folded || issue.comments !== null) {
      return;
    }
    const result = await backend.githubIssueComments(issue.number);
    if (result.status === "ok") {
      setIssues((all) =>
        (all ?? []).map((other) =>
          other.number === issue.number ? { ...other, comments: result.data } : other,
        ),
      );
    } else {
      setRefusal(result.error.message);
    }
  }

  /** Shows the issue `number` (#413): the tab, the list of its state, folded out. */
  function showIssue(number: number) {
    const issue = issues?.find((other) => other.number === number);
    if (issue === undefined) {
      return;
    }
    contract.showPanel(ISSUES_PANEL);
    setShown(issue.open ? "open" : "closed");
    setRevealed(number);
    if (!expanded.has(number)) {
      void toggle(issue);
    }
  }

  const startSignIn = useStartGithubSignIn();

  /** „Mit GitHub anmelden“ after an expired access (Story 7). */
  async function signIn() {
    const failure = await startSignIn();
    // Started, the refusal stays (and the button with it) until the sign-in has gone through.
    if (failure !== null) {
      setRefusal(failure);
    }
  }

  // Signed in (#420): the list loads anew, the call GitHub refused is not repeated.
  useOnGithubAccountChange(() => void load());

  async function openOnGithub(issue: GithubIssue) {
    const result = await backend.openGithubPage(issue.url);
    if (result.status === "error") {
      onNotice(result.error.message);
    }
  }

  const listed = (issues ?? []).filter((issue) => issue.open === (shown === "open"));
  const text = (parts: readonly IssueTextPart[]) => (
    <IssueText
      parts={parts}
      target={target}
      aliases={aliases}
      listed={issues ?? []}
      onShowIssue={showIssue}
      onNotice={onNotice}
    />
  );
  return (
    <div className="issues-panel">
      <div className="issues-bar">
        <div className="issues-states" role="group" aria-label="Zustand">
          {(["open", "closed"] as const).map((state) => (
            <button
              key={state}
              type="button"
              className="issues-state"
              aria-pressed={shown === state}
              onClick={() => setShown(state)}
            >
              {state === "open" ? "Offen" : "Geschlossen"}
            </button>
          ))}
        </div>
        <SymbolButton
          icon="new-issue"
          name="Neues Issue"
          size={16}
          className="issues-action"
          onClick={() => openIssueDialog([...(target?.ids ?? [])])}
        />
        <SymbolButton
          icon="refresh"
          name="Neu laden"
          size={16}
          className="issues-action"
          impossible={loading ? "Die Issues werden geladen…" : null}
          onClick={() => void load()}
        />
      </div>
      {refusal === null ? null : (
        <p className="issues-message issues-refusal" role="alert">
          {refusal}
        </p>
      )}
      <SignInAgain refusal={refusal} className="issues-sign-in-again" onSignIn={() => void signIn()} />
      {issues === null ? (
        loading ? (
          <p className="issues-message" role="status">
            Die Issues werden geladen…
          </p>
        ) : null
      ) : (
        <ul ref={list} className="issues-list" aria-label="Issues">
          {listed.map((issue) => {
            const open = expanded.has(issue.number);
            return (
              <li key={issue.number} className="issue" data-issue={issue.number}>
                <div className="issue-head">
                  <button
                    type="button"
                    className="issue-toggle"
                    aria-expanded={open}
                    aria-label={`Issue #${issue.number}`}
                    onClick={() => void toggle(issue)}
                  >
                    #{issue.number}
                  </button>
                  <span className="issue-title">{text(issue.title)}</span>
                </div>
                <div className="issue-meta">
                  <span className="issue-author">{issue.author}</span>
                  {issue.labels.map((label) => (
                    <span key={label} className="issue-label">
                      {label}
                    </span>
                  ))}
                </div>
                {open ? (
                  <div className="issue-details">
                    {issue.body.length === 0 ? null : (
                      <p className="issue-body">{text(issue.body)}</p>
                    )}
                    {issue.comments === null ? null : (
                      <ul className="issue-comments" aria-label="Kommentare">
                        {issue.comments.map((comment, position) => (
                          <li key={position} className="issue-comment">
                            <span className="issue-author">{comment.author}</span>
                            <p className="issue-body">{text(comment.body)}</p>
                          </li>
                        ))}
                      </ul>
                    )}
                    <button
                      type="button"
                      className="issue-github"
                      onClick={() => void openOnGithub(issue)}
                    >
                      Auf GitHub öffnen
                    </button>
                  </div>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
});

/**
 * Whether the Remote of the open project lies on GitHub (#411), loaded anew whenever the
 * repository may have changed (as after „Mit Remote verbinden“); `false` while it loads or if it
 * cannot be read.
 */
export function useRemoteOnGithub(): boolean {
  const load = useLoad();
  const [onGithub, setOnGithub] = useState(false);
  useAnswerEffect(["repository"], (failed) => {
    // Only the answer for the newest state counts.
    let current = true;
    void load(REMOTE_ON_GITHUB).then((result) => {
      if (current) {
        setOnGithub(result.status === "ok" && result.data);
        if (result.status === "error") {
          failed();
        }
      }
    });
    return () => {
      current = false;
    };
  }, [load]);
  return onGithub;
}

/**
 * A text of an issue as the core cut it: a component of the model is a link like in the
 * Notizblock, one the model does not have a red mark that tells so when clicked, an issue of
 * the list `listed` a link that shows it with `onShowIssue` (Story 45), any other issue a plain
 * mark.
 */
function IssueText({
  parts,
  target,
  aliases,
  listed,
  onShowIssue,
  onNotice,
}: {
  parts: readonly IssueTextPart[];
  target: SelectionTarget | null;
  aliases: readonly ProjectIdAlias[] | undefined;
  listed: readonly GithubIssue[];
  onShowIssue: (number: number) => void;
  onNotice: (message: string) => void;
}) {
  return parts.map((part, position) => {
    switch (part.kind) {
      case "text":
        return part.text;
      case "issue":
        return listed.some((issue) => issue.number === part.number) ? (
          <button
            key={position}
            type="button"
            className="ai-ref ai-ref-link issue-ref"
            title={`Issue #${part.number} zeigen`}
            onClick={() => onShowIssue(part.number)}
          >
            #{part.number}
          </button>
        ) : (
          <span key={position} className="ai-ref issue-ref" title={`Issue #${part.number}`}>
            #{part.number}
          </span>
        );
      case "component":
        return part.current === null ? (
          <button
            key={position}
            type="button"
            className="ai-ref ai-ref-unknown"
            title={NOT_IN_MODEL}
            onClick={() =>
              onNotice(`Das Bauteil „${part.id}“ gibt es im aktuellen Stand des Modells nicht.`)
            }
          >
            #{part.id}
          </button>
        ) : (
          <IssueComponentLink
            key={position}
            written={part.id}
            current={part.current}
            aliases={aliases}
            target={target}
          />
        );
    }
  });
}

/**
 * A reference of an issue to a component of the model: shown with the current ID and, where
 * the issue was written with another one, the tooltip „früher …“ (#461); `current` is the ID the
 * records of the open model have, which a click selects.
 */
function IssueComponentLink({
  written,
  current,
  aliases,
  target,
}: {
  written: string;
  current: string;
  aliases: readonly ProjectIdAlias[] | undefined;
  target: SelectionTarget | null;
}) {
  const { shown, tooltip } = shownId(aliases, current);
  return (
    <ReferenceLink
      id={current}
      text={`#${shown}`}
      tooltip={
        tooltip ?? (shown === written ? null : earlierTooltip({ earlier: written, pending: false }))
      }
      target={target}
    />
  );
}
