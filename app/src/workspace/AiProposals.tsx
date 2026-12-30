import { Fragment, useRef, useState } from "react";

import type {
  AiDecision,
  AiLockAnswer,
  AiOpenEntry,
  AiOpenSet,
  ChangeOperation,
  ProjectState,
} from "../backend/BackendClient";
import { useBackend, useLockReason } from "../backend/BackendContext";
import {
  AiCommandField,
  AiMoreFields,
  AiPatchDetails,
  AiPatchFields,
  SHOWN_FIELDS,
} from "./AiPatchFields";
import type { SelectionTarget } from "./SelectionTarget";
import "./AiProposals.css";

/** What a Change Entry does, as the lists of the chat say it: „Wand wall-004 erstellt“. */
const CHANGE_DONE: Record<ChangeOperation, string> = {
  created: "erstellt",
  updated: "geändert",
  deleted: "gelöscht",
};

/**
 * The open AI Change Set (Approval Mode, #223) in the chat: the list „Vorschläge der KI“, an
 * item per entry not yet decided with the components it would create, change or delete and
 * its warnings, or ✗ and the kernel's message when blocked; an AI Patch with its fields and
 * file instead of the components (#514, {@link AiPatchFields}). A click on an entry selects its
 * components in the view shown (`target`) and moves the view to them (#522); *Annehmen* and
 * *Ablehnen* decide over it, *Alle annehmen* over every open entry and *Alle ablehnen* over
 * all. An entry whose dependency is still open cannot be accepted yet: its *Annehmen* is
 * greyed out. An entry blocked by a lock for the AI asks instead (#226): *Einmalig erlauben*
 * and, unless a Layer is locked, *Sperre aufheben*. The project state after a decision or
 * answer goes to `onChanged`; one the core refuses shows its message. A notice of the core
 * with it (a Provenance Log that could not be written, #227) goes to `onNotice`, as the set
 * may be gone with the decision.
 */
export function AiProposals({
  openSet,
  target,
  onChanged,
  onDecided,
  onNotice,
}: {
  openSet: AiOpenSet;
  target: SelectionTarget | null;
  onChanged?: (state: ProjectState) => void;
  /** After every decision, e.g. to read the open set anew. */
  onDecided: () => void;
  /** With the notice of the core about a decision. */
  onNotice?: (notice: string) => void;
}) {
  const backend = useBackend();
  // Why nothing is decided now, while a long action runs (#502).
  const locked = useLockReason();
  const [notice, setNotice] = useState<string | null>(null);

  // The entries the core still decides about: a second click on one sends nothing.
  const deciding = useRef(new Set<number>());

  function decide(numbers: number[], decision: AiDecision) {
    send(numbers, (open) => backend.decideAiEntries(open, decision));
  }

  function answer(number: number, lockAnswer: AiLockAnswer) {
    send([number], () => backend.answerAiLock(number, lockAnswer));
  }

  /** Sends `call` for those of the entries `numbers` the core does not decide about already. */
  function send(
    numbers: number[],
    call: (open: number[]) => ReturnType<typeof backend.decideAiEntries>,
  ) {
    const open = numbers.filter((number) => !deciding.current.has(number));
    if (open.length === 0) {
      return;
    }
    open.forEach((number) => deciding.current.add(number));
    setNotice(null);
    void call(open)
      .finally(() => open.forEach((number) => deciding.current.delete(number)))
      .then((result) => {
        if (result.status === "error") {
          setNotice(result.error.message);
        } else {
          if (result.data.status === "blocked") {
            setNotice(result.data.message ?? null);
          }
          if (result.data.notice != null) {
            onNotice?.(result.data.notice);
          }
          onChanged?.(result.data.state);
        }
        onDecided();
      });
  }

  const open = openSet.entries.filter((entry) => entry.status === "open");
  return (
    <section className="ai-proposals" aria-label="Offene Vorschläge">
      <ul className="ai-proposals-list" aria-label="Vorschläge der KI">
        {openSet.entries.map((entry) => (
          <li key={entry.number} className={`ai-proposal ai-proposal-${entry.status}`}>
            <button
              type="button"
              className="ai-proposal-show"
              aria-label={`Eintrag ${entry.number}: ${entry.title}`}
              title="Im Modell auswählen"
              onClick={() => target?.show(shownIds(entry))}
            >
              <span className="ai-change-title">
                {entry.status === "open" ? entry.title : `✗ ${entry.title}: blockiert`}
              </span>
              <EntryChanges entry={entry} />
              {entry.warnings.map((warning, at) => (
                <span key={at} className="ai-change-detail ai-change-warning">
                  {`⚠ ${warning}`}
                </span>
              ))}
              {entry.message != null ? (
                <span className="ai-change-detail ai-change-message">{entry.message}</span>
              ) : null}
            </button>
            {entry.patch != null ? (
              <AiPatchDetails patch={entry.patch} label={`Felder von Eintrag ${entry.number}`} />
            ) : null}
            <span className="ai-proposal-actions">
              {entry.question != null ? (
                <>
                  <button
                    type="button"
                    className="btn"
                    disabled={locked !== null}
                    title={locked ?? "Die KI darf diese Bauteile nur in diesem Auftrag ändern"}
                    onClick={() => answer(entry.number, "allowOnce")}
                  >
                    Einmalig erlauben
                  </button>
                  {entry.question.unlockable ? (
                    <button
                      type="button"
                      className="btn"
                      disabled={locked !== null}
                      title={locked ?? "Die Bauteile sind danach für die KI frei"}
                      onClick={() => answer(entry.number, "unlock")}
                    >
                      Sperre aufheben
                    </button>
                  ) : null}
                </>
              ) : (
                <button
                  type="button"
                  className="btn"
                  disabled={locked !== null || !entry.acceptable}
                  title={locked ?? acceptTitle(entry, openSet.entries)}
                  onClick={() => decide([entry.number], "accept")}
                >
                  Annehmen
                </button>
              )}
              <button
                type="button"
                className="btn"
                disabled={locked !== null}
                title={locked ?? undefined}
                onClick={() => decide([entry.number], "reject")}
              >
                Ablehnen
              </button>
            </span>
          </li>
        ))}
      </ul>
      <div className="ai-proposals-all">
        <button
          type="button"
          className="btn"
          disabled={locked !== null || open.length === 0}
          title={locked ?? undefined}
          onClick={() =>
            decide(
              open.map((entry) => entry.number),
              "accept",
            )
          }
        >
          Alle annehmen
        </button>
        <button
          type="button"
          className="btn"
          disabled={locked !== null}
          title={locked ?? undefined}
          onClick={() =>
            decide(
              openSet.entries.map((entry) => entry.number),
              "reject",
            )
          }
        >
          Alle ablehnen
        </button>
      </div>
      {notice !== null ? <p className="ai-proposals-notice">{notice}</p> : null}
    </section>
  );
}

/** An entry of the open set or of the summary, as far as both show it alike. */
type ShownEntry = Pick<AiOpenEntry, "changes" | "patch">;

/**
 * What an entry does: the fields of an AI Patch (#514), else a line per component, below it
 * the fields the command changes (#612), at most {@link SHOWN_FIELDS} of the whole entry.
 */
export function EntryChanges({ entry }: { entry: ShownEntry }) {
  if (entry.patch != null) {
    return <AiPatchFields patch={entry.patch} />;
  }
  let room = SHOWN_FIELDS;
  let more = 0;
  const components = entry.changes.map((change) => {
    const parameters = change.parameters ?? [];
    const shown = parameters.slice(0, room);
    room -= shown.length;
    more += parameters.length - shown.length;
    return (
      <Fragment key={change.entityId}>
        <span className="ai-change-detail">
          {`${change.label} ${CHANGE_DONE[change.operation]}`}
        </span>
        {shown.map((parameter) => (
          <AiCommandField key={parameter.path} parameter={parameter} />
        ))}
      </Fragment>
    );
  });
  return (
    <>
      {components}
      <AiMoreFields more={more} />
    </>
  );
}

/**
 * The components a click on an entry shows: those it does not delete, for a View Override the
 * component it draws, also when it goes; for an AI Patch the component it changes or those that
 * use the changed CAD Attribute.
 */
export function shownIds({ changes, patch }: ShownEntry): string[] {
  if (patch != null) {
    return patch.components;
  }
  const deleted = new Set(
    changes
      .filter((change) => change.component == null && change.operation === "deleted")
      .map((change) => change.entityId),
  );
  const shown = new Set(changes.map((change) => change.component ?? change.entityId));
  return [...shown].filter((id) => !deleted.has(id));
}

/** Why *Annehmen* of `entry` is greyed out, as its tooltip; none when it is not. */
function acceptTitle(entry: AiOpenEntry, entries: readonly AiOpenEntry[]): string | undefined {
  if (entry.acceptable) {
    return undefined;
  }
  if (entry.status === "blocked") {
    return "Blockiert: nur Ablehnen ist möglich";
  }
  const waiting = entry.dependsOn.find((number) =>
    entries.some((other) => other.number === number),
  );
  return waiting === undefined ? undefined : `Erst über Eintrag ${waiting} entscheiden`;
}
