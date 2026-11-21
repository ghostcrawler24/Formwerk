import { useState } from "react";

import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import type { ChangeHandler } from "./Changes";

/** The id of the dialog „Kommentar“ (#383) with the layout contract. */
export const COMMENT_DIALOG = "comment";

/** What the dialog „Kommentar“ is opened for: the components the comment is attached to. */
interface CommentTarget {
  readonly entityIds: readonly string[];
}

/**
 * Registers the dialog „Kommentar“ as {@link COMMENT_DIALOG} while the calling component is
 * mounted, e.g. the tools of a floor plan; the function returned opens it for the components
 * `entityIds`, e.g. the selection of the context menu (*Kommentar…*). The answer of the core
 * goes to `handleChange`.
 */
export function useCommentDialog(
  handleChange: ChangeHandler,
): (entityIds: readonly string[]) => void {
  const open = useDialogFor<CommentTarget>({
    id: COMMENT_DIALOG,
    title: "Kommentar",
    component: (target) => <CommentDialog target={target} handleChange={handleChange} />,
  });
  return (entityIds) => open({ entityIds });
}

/**
 * The dialog „Kommentar“: a field for the text, „Anlegen“ and „Abbrechen“. „Anlegen“ sends
 * „Kommentar anlegen“ for the components of `target` with the text as typed; once the core
 * answers with a change, the dialog closes and hands it to `handleChange`. When the core
 * refuses it (no author in the Git configuration, an empty text), the dialog stays open and
 * shows its message. „Abbrechen“ closes it without a comment.
 */
function CommentDialog({
  target,
  handleChange,
}: {
  target?: CommentTarget;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [text, setText] = useState("");
  // Why the core made no comment, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core writes it.
  const [busy, setBusy] = useState(false);

  async function create() {
    if (busy || target === undefined) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.createComment([...target.entityIds], text);
      if (result.status === "ok") {
        contract.closeDialog(COMMENT_DIALOG);
        handleChange(result);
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
        <span className="field-label">Kommentar</span>
        <textarea
          className="field-input"
          rows={4}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="submit" className="btn primary" disabled={busy || text.trim() === ""}>
          Anlegen
        </button>
        <button type="button" className="btn" onClick={() => contract.closeDialog(COMMENT_DIALOG)}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
