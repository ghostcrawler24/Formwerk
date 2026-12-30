import { useState, type FormEvent } from "react";

import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import { LockableButton } from "./LockableButton";
import type { OwnSettingsTarget } from "./OwnSettingsDialog";
import { OWN_KINDS, ownRuleNames } from "./SavedViews";

/** The id of the dialog „Als Kombination speichern“ (#594) with the layout contract. */
export const SAVE_AS_COMBINATION_DIALOG = "save-as-combination";

/**
 * Registers the dialog „Als Kombination speichern“ as {@link SAVE_AS_COMBINATION_DIALOG} while the
 * calling component is mounted; the function returned opens it. The answer of the core goes to
 * `handleChange`.
 */
export function useSaveAsCombinationDialog(
  handleChange: ChangeHandler,
): (target: OwnSettingsTarget) => void {
  return useDialogFor<OwnSettingsTarget | undefined>({
    id: SAVE_AS_COMBINATION_DIALOG,
    title: "Als Kombination speichern",
    component: (target) =>
      target === undefined ? (
        <></>
      ) : (
        <SaveAsCombinationDialog target={target} handleChange={handleChange} />
      ),
  });
}

/**
 * The dialog „Als Kombination speichern“ (#594): the name of the new entry of the project, at first
 * that of the Saved View, for the Override-Regeln the name of each; „Speichern“ (greyed out without
 * a name) and „Abbrechen“. Once the core made the entries, which the Saved View names then, the
 * dialog closes; when it refuses, the dialog stays open and shows its message.
 */
function SaveAsCombinationDialog({
  target: { savedView, kind },
  handleChange,
}: {
  target: OwnSettingsTarget;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [names, setNames] = useState<readonly string[]>(() =>
    kind === "overrideRule"
      ? (ownRuleNames(savedView.shown) ?? [])
      : [savedView.name || savedView.id],
  );
  // Why the core did not save it, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  // While the core writes it.
  const [busy, setBusy] = useState(false);
  const canSave = names.length > 0 && names.every((name) => name.trim() !== "") && !busy;

  async function save(event: FormEvent) {
    event.preventDefault();
    if (!canSave) {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const trimmed = names.map((name) => name.trim());
      const result = await backend.saveAsCombination(savedView.id, kind, trimmed);
      if (result.status === "error") {
        setRefusal(result.error.message);
        return;
      }
      if (result.data.status === "blocked") {
        setRefusal(result.data.message);
        return;
      }
      contract.closeDialog(SAVE_AS_COMBINATION_DIALOG);
      handleChange(result);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form" onSubmit={(event) => void save(event)}>
      <p className="dialog-note">
        {`${OWN_KINDS[kind]}: Danach steht das im Projekt für alle Views zur Wahl, und die Saved View verweist darauf.`}
      </p>
      {names.map((name, index) => (
        <label key={index} className="field">
          <span className="field-label">
            {names.length === 1 ? "Name" : `Name der ${index + 1}. Regel`}
          </span>
          <input
            className="field-input"
            type="text"
            value={name}
            aria-invalid={refusal === null ? undefined : "true"}
            onChange={(event) =>
              setNames(names.map((other, at) => (at === index ? event.target.value : other)))
            }
            onFocus={(event) => event.target.select()}
          />
        </label>
      ))}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton type="submit" className="btn primary" disabled={!canSave}>
          Speichern
        </LockableButton>
        <button
          type="button"
          className="btn"
          onClick={() => contract.closeDialog(SAVE_AS_COMBINATION_DIALOG)}
        >
          Abbrechen
        </button>
      </div>
    </form>
  );
}
