import { useEffect, useRef, useState } from "react";

import type { ProjectSavedView, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract } from "../layout/contract";
import { useProject } from "../project/ProjectContext";
import { LockableButton } from "./LockableButton";
import "./UnsavedLostDialog.css";

/** The id of the dialog before the project is left with something unsaved in a Saved View. */
export const LEAVE_UNSAVED_DIALOG = "leave-with-unsaved";

/** How the project is left: closed, or replaced by another one; when that loses what is unsaved. */
const LEAVING = {
  close: {
    lost: "Es geht beim Schließen des Projekts verloren.",
    discard: "Verwerfen und schließen",
  },
  replace: {
    lost: "Es geht verloren, sobald das andere Projekt geöffnet ist.",
    discard: "Verwerfen und öffnen",
  },
} as const;

/** What the dialog asks about. */
interface Question {
  /** The Saved Views whose unsaved settings would be lost. */
  readonly lost: readonly { readonly id: string; readonly name: string }[];
  /** What is lost and when, for one Saved View and for several, by their names. */
  readonly text: (names: readonly string[]) => string;
  /** The button that goes on without saving. */
  readonly discard: string;
  /** Goes on; the core's message if it did not, else `null`. */
  readonly goOn: () => Promise<string | null>;
}

const savedViewsOf = ({ savedViews }: ProjectState): SavedViews => ({ savedViews });

/** What the questions need of the open project. */
interface SavedViews {
  readonly savedViews?: readonly ProjectSavedView[];
}

/** Registers the dialog as `id`; the function returned opens it with a question. */
function useUnsavedDialog(
  id: string,
  project: SavedViews,
  onChanged: (state: ProjectState) => void,
) {
  return useDialogFor<Question | undefined>({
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
}

/**
 * The question before the project is left while a Saved View has something unsaved, which would be
 * lost. The function returned runs `goOn`, which leaves it as `how` says or lets the user choose the
 * other project, after the question if there is one. `onChanged` gets the state after „Erst
 * speichern“.
 */
export function useLeaveQuestion(
  project: SavedViews,
  onChanged: (state: ProjectState) => void,
): (how: keyof typeof LEAVING, goOn: () => Promise<void> | void) => Promise<void> {
  const ask = useUnsavedDialog(LEAVE_UNSAVED_DIALOG, project, onChanged);
  return async (how, goOn) => {
    const lost = (project.savedViews ?? []).filter(({ unsaved }) => unsaved);
    if (lost.length === 0) {
      return goOn();
    }
    ask({
      lost: lost.map(({ id, name }) => ({ id, name: name || id })),
      text: (names) =>
        `In ${names.length === 1 ? "der Saved View" : "den Saved Views"} ${names.join(", ")} ist etwas ungespeichert. ${LEAVING[how].lost}`,
      discard: LEAVING[how].discard,
      goOn: async () => {
        await goOn();
        return null;
      },
    });
  };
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
  onChanged: (state: ProjectState) => void,
) {
  const backend = useBackend();
  const project = useProject(savedViewsOf);
  const ask = useUnsavedDialog(id, project, onChanged);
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
        ask({
          lost: lost.data.map((id) => ({ id, name: nameOf(id) })),
          text: (names) =>
            names.length === 1
              ? `Die Saved View ${names[0]} gibt es auf „${branch}“ nicht. Was in ihr ungespeichert ist, geht beim Wechsel verloren.`
              : `Die Saved Views ${names.join(", ")} gibt es auf „${branch}“ nicht. Was in ihnen ungespeichert ist, geht beim Wechsel verloren.`,
          discard: "Verwerfen und wechseln",
          goOn,
        });
        return null;
      }
    }
    return goOn();
  };
}

/**
 * The dialog of {@link useUnsavedLostQuestion} and {@link useLeaveQuestion}: „Erst speichern“ saves
 * each of the Saved Views on the current branch and goes on, where the change then counts as any
 * Working Change; the button `discard` goes on without; „Abbrechen“ and Escape leave everything as
 * it is, also while it still saves: what is saved by then stays saved, and it does not go on. The
 * core's message that one could not be saved or that going on did not work stays in the dialog.
 */
function UnsavedLostDialog({
  dialog,
  question: { lost, text, discard, goOn },
  project,
  onChanged,
}: {
  dialog: string;
  question: Question;
  project: SavedViews;
  onChanged: (state: ProjectState) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // From when it goes on, „Abbrechen“ comes too late.
  const [going, setGoing] = useState(false);
  // Whether the dialog is still open: closed, nothing goes on any more.
  const open = useRef(true);
  useEffect(() => {
    open.current = true;
    return () => {
      open.current = false;
    };
  }, []);

  /** Saves the Saved Views; the core's message if one could not be saved. */
  async function save(): Promise<string | null> {
    // What an earlier try saved has nothing unsaved any more.
    const unsaved = lost.filter(({ id }) =>
      project.savedViews?.some((savedView) => savedView.id === id && savedView.unsaved),
    );
    for (const { id } of unsaved) {
      if (!open.current) {
        return null;
      }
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
      let message = await first();
      if (!open.current) {
        return;
      }
      if (message === null) {
        setGoing(true);
        message = await goOn();
      }
      if (message === null) {
        contract.closeDialog(dialog);
      } else {
        setRefusal(message);
      }
    } finally {
      setBusy(false);
      setGoing(false);
    }
  }

  return (
    <div className="dialog-ask unsaved-lost">
      <p>{text(lost.map(({ name }) => `„${name}“`))}</p>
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
          {discard}
        </LockableButton>
        <button
          type="button"
          className="btn"
          disabled={going}
          onClick={() => contract.closeDialog(dialog)}
        >
          Abbrechen
        </button>
      </div>
    </div>
  );
}
