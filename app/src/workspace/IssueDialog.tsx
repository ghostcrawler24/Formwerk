import { useState } from "react";

import type { GithubIssue, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";
import { useReferenceIndex } from "./AiReferences";
import { ReferenceSuggestions, useReferenceField } from "./References";

/** The id of the dialog „Neues Issue“ (#412) with the layout contract. */
export const ISSUE_DIALOG = "issue";

/** What the dialog „Neues Issue“ is opened for: the components its text starts with. */
export interface IssueTarget {
  readonly entityIds: readonly string[];
}

/**
 * Registers the dialog „Neues Issue“ as {@link ISSUE_DIALOG} while it is mounted and shows
 * nothing itself: the workspace mounts it once, inside the shell, so the panel *Issues* and the
 * context menu of a component can open it ({@link useOpenIssueDialog}) wherever they stand.
 * `onCreated` is told of each issue GitHub made.
 */
export function IssueDialogHost({
  project,
  onCreated,
}: {
  project: ProjectState;
  onCreated: (issue: GithubIssue) => void;
}) {
  useDialogFor<IssueTarget>({
    id: ISSUE_DIALOG,
    title: "Neues Issue",
    component: (target) => <IssueDialog target={target} project={project} onCreated={onCreated} />,
  });
  return null;
}

/**
 * The function that opens the dialog „Neues Issue“ for the components `entityIds` (the
 * selection): their `#id` stand in the text already. The workspace registers the dialog
 * ({@link IssueDialogHost}).
 */
export function useOpenIssueDialog(): (entityIds: readonly string[]) => void {
  const open = useOpenDialog<IssueTarget>(ISSUE_DIALOG);
  return (entityIds) => open({ entityIds });
}

/**
 * The dialog „Neues Issue“: a field for the title and one for the text, in which `@` offers
 * the components of the project (only them, like the Notizblock) and puts `#id` in; the
 * text starts with the components of `target`. „Anlegen“, greyed out without a title, sends
 * both to GitHub; once the issue is made, the dialog closes and `onCreated` gets it. A
 * refusal (GitHub, signed out) stays open with its message. „Abbrechen“ closes it.
 */
function IssueDialog({
  target,
  project,
  onCreated,
}: {
  target?: IssueTarget;
  project: ProjectState;
  onCreated: (issue: GithubIssue) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const index = useReferenceIndex(project);
  const [title, setTitle] = useState("");
  const [text, setText] = useState(() =>
    (target?.entityIds ?? []).map((id) => `#${id}`).join(" "),
  );
  const list = useReferenceField(index, text, setText, { componentsOnly: true });
  // Why GitHub made no issue, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While GitHub is asked.
  const [busy, setBusy] = useState(false);

  async function create() {
    if (busy) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.createGithubIssue(title, text);
      if (result.status === "ok") {
        contract.closeDialog(ISSUE_DIALOG);
        onCreated(result.data);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="dialog-form"
      onSubmit={(event) => {
        event.preventDefault();
        void create();
      }}
    >
      <label className="field">
        <span className="field-label">Titel</span>
        <input
          className="field-input"
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>
      <label className="field">
        <span className="field-label">Text</span>
        <textarea
          ref={list.field}
          className="field-input"
          rows={6}
          value={text}
          placeholder="@ für Verweise auf Bauteile"
          {...list.aria("issue-suggestions")}
          onChange={(event) =>
            list.change(
              event.target.value,
              event.target.selectionStart ?? event.target.value.length,
            )
          }
          onSelect={(event) => list.onSelect(event.currentTarget.selectionStart)}
          onKeyDown={(event) => void list.onKeyDown(event)}
        />
      </label>
      <ReferenceSuggestions id="issue-suggestions" list={list} />
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || title.trim() === ""}>
          Anlegen
        </button>
        <button type="button" className="btn" onClick={() => contract.closeDialog(ISSUE_DIALOG)}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
