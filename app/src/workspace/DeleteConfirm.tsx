import "./DeleteConfirm.css";

/**
 * The question before something of the history is deleted (#282, #297), in place of its row:
 * the question with *Löschen* and *Abbrechen*, the group „Löschen bestätigen“. Both close
 * the question (`onClose`); *Löschen* then deletes (`onDelete`). With `takeFocus` *Abbrechen*
 * has the focus, in place of the button that asked and is gone.
 */
export function DeleteConfirm({
  question,
  onClose,
  onDelete,
  takeFocus = false,
}: {
  question: string;
  onClose: () => void;
  onDelete: () => void;
  takeFocus?: boolean;
}) {
  return (
    <div role="group" aria-label="Löschen bestätigen" className="ai-chat-confirm">
      <span>{question}</span>
      <button
        type="button"
        className="btn"
        onClick={() => {
          onClose();
          onDelete();
        }}
      >
        Löschen
      </button>
      <button type="button" className="btn" autoFocus={takeFocus} onClick={onClose}>
        Abbrechen
      </button>
    </div>
  );
}
