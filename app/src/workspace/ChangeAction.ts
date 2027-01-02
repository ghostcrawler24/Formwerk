import { useRef } from "react";

import type { ChangeResult, ChangeStatus, ErrorMessage, Result } from "../backend/BackendClient";
import { useAction, type Action } from "../layout/contract";
import type { ChangeHandler } from "./Changes";
import type { EditActionInstance, HotspotClick } from "./EditActions";

/**
 * An action of a view that sends one change of the open project, while the calling component
 * is mounted: offered as `action` (see {@link useAction}), greyed out while `subject`, what
 * the change is about (e.g. the selected IDs), is `null`. Running it first calls `before`, so
 * an input begun on the selection (a move or a corner move) stops, then sends
 * `send(subject)`; the answer of the backend goes to `handleChange`, and its status (`null`
 * for an error of the backend) to `after`. While the backend works on it, running it again
 * sends nothing. Returns the run and whether it is greyed out, e.g. for a key or an entry
 * of a menu.
 */
export function useChangeAction<Subject>({
  action,
  subject,
  before,
  send,
  handleChange,
  after,
}: {
  action: Omit<Action, "run" | "disabled">;
  subject: Subject | null;
  before: () => void;
  send: (subject: Subject) => Promise<Result<ChangeResult, ErrorMessage>>;
  handleChange: ChangeHandler;
  after?: (status: ChangeStatus | null) => void;
}): ChangeCommand {
  const sendChange = useSendChange({ before, send, handleChange, after });
  const run = () => {
    if (subject !== null) {
      sendChange(subject);
    }
  };

  const disabled = subject === null;
  useAction({ ...action, disabled, changesProject: true, run });
  return { run, disabled };
}

/**
 * The way of {@link useChangeAction} to send a change about a subject, for one that is no action
 * of the view, e.g. an entry of a menu about the row it opens on.
 */
export function useSendChange<Subject>({
  before,
  send,
  handleChange,
  after,
}: {
  before: () => void;
  send: (subject: Subject) => Promise<Result<ChangeResult, ErrorMessage>>;
  handleChange: ChangeHandler;
  /** Gets what was sent and the answer as well, e.g. to select what the change created. */
  after?: (
    status: ChangeStatus | null,
    subject: Subject,
    result: Result<ChangeResult, ErrorMessage>,
  ) => void;
}): (subject: Subject) => void {
  // While the backend works on the change.
  const sending = useRef(false);

  async function sendChange(of: Subject): Promise<void> {
    sending.current = true;
    try {
      const result = await send(of);
      const status = handleChange(result);
      after?.(status, of, result);
    } finally {
      sending.current = false;
    }
  }

  return (subject) => {
    if (sending.current) {
      return;
    }
    before();
    void sendChange(subject);
  };
}

/** A change a view offers, as {@link useChangeAction} returns it. */
export interface ChangeCommand {
  /** Sends the change, unless it is greyed out or already being sent. */
  readonly run: () => void;
  /** Whether it is greyed out: there is nothing to change. */
  readonly disabled: boolean;
}

/**
 * An Edit Action done at once, e.g. „Löschen“ or the opening of a dialog: never on, without
 * preview, hint and points; `start` does it.
 */
export function doneAtOnce(start: (from: HotspotClick | null) => void): EditActionInstance {
  return {
    active: false,
    preview: [],
    hint: null,
    onPointer: () => {},
    cancel: () => false,
    start,
  };
}
