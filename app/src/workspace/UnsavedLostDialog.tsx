import { useState } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { LockableButton } from "./LockableButton";

/** What {@link useUnsavedLostQuestion} asks about. */
interface Question {
  /** The branch the project goes over to. */
  readonly branch: string;
  /** The Saved Views it does not have, each with something unsaved. */
  readonly lost: readonly { readonly id: string; readonly name: string }[];
  readonly goOn: () => Promise<string | null>;
}

/**
 * The question before the project goes over to a branch that does not have a Saved View with
 * something unsaved (#579), which would be lost. The function returned runs `goOn`, which goes over
 * to `branch` at the commit `commitId`, and gives its answer, the core's message if it did not and
 * `null` otherwise; if something would be lost, the dialog `id` asks first, and the answer is `null`
 * („nothing yet“). `onChanged` gets the state after „Erst speichern“.
 */
export function useUnsavedLostQuestion(
  id: string,
  project: ProjectState,
  onChanged: (state: ProjectState) => void,
) {
  const backend = useBackend();
  const ask = useDialogFor<Question | undefined>({
    id,
    title: "Ungespeichertes in Saved Views",
    component: (question) =>
      question === undefined ? (
        <></>
      ) : (
        <UnsavedLostDialog
          dialog={id}
          question={question}
          project={project}
          onChanged={onChanged}
        />
      ),
  });
  return async (
    branch: string,
    commitId: string | null,
    goOn: () => Promise<string | null>,
  ): Promise<string | null> => {
    if (commitId !== null && project.savedViews?.some(({ unsaved }) => unsaved) === true) {
      const lost = await backend.unsavedLostAtCommit(commitId);
      if (lost.status === "error") {
        return lost.error.message;
      }
      if (lost.data.length > 0) {
        const nameOf = (id: string) =>
          project.savedViews?.find((savedView) => savedView.id === id)?.name || id;
        ask({ branch, lost: lost.data.map((id) => ({ id, name: nameOf(id) })), goOn });
        return null;
      }
    }
    return goOn();
  };
}

/**
 * The dialog of {@link useUnsavedLostQuestion}: „Erst speichern“ saves each of the Saved Views on
 * the current branch and goes on, where the change then counts as any Working Change; „Verwerfen
 * und wechseln“ goes on without; „Abbrechen“ leaves everything as it is. The core's message that one
 * could not be saved or that going on did not work stays in the dialog.
 */
function UnsavedLostDialog({
  dialog,
  question: { branch, lost, goOn },
  project,
  onChanged,
}: {
  dialog: string;
  question: Question;
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const names = lost.map(({ name }) => `„${name}“`);

  /** Saves the Saved Views; the core's message if one could not be saved. */
  async function save(): Promise<string | null> {
    // What an earlier try saved has nothing unsaved any more.
    const unsaved = lost.filter(({ id }) =>
      project.savedViews?.some((savedView) => savedView.id === id && savedView.unsaved),
    );
    for (const { id } of unsaved) {
      const result = await backend.saveSavedView(id);
      if (result.status === "error") {
        return result.error.message;
      }
      onChanged(result.data.state);
      if (result.data.status === "blocked") {
        return result.data.message ?? "Die Saved View wurde nicht gespeichert.";
      }
    }
    return null;
  }

  async function leave(first: () => Promise<string | null>) {
    setBusy(true);
    setRefusal(null);
    try {
      const message = (await first()) ?? (await goOn());
      if (message === null) {
        contract.closeDialog(dialog);
      } else {
        setRefusal(message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="dialog-ask">
      <p>
        {names.length === 1
          ? `Die Saved View ${names[0]} gibt es auf „${branch}“ nicht. Was in ihr ungespeichert ist, geht beim Wechsel verloren.`
          : `Die Saved Views ${names.join(", ")} gibt es auf „${branch}“ nicht. Was in ihnen ungespeichert ist, geht beim Wechsel verloren.`}
      </p>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton
          type="button"
          className="btn primary"
          disabled={busy}
          onClick={() => void leave(save)}
        >
          Erst speichern
        </LockableButton>
        <LockableButton
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => void leave(() => Promise.resolve(null))}
        >
          Verwerfen und wechseln
        </LockableButton>
        <button type="button" className="btn" onClick={() => contract.closeDialog(dialog)}>
          Abbrechen
        </button>
      </div>
    </div>
  );
}
