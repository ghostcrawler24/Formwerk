import { useRef } from "react";

import type { ChangeResult, ChangeStatus, ErrorMessage, Result } from "../backend/BackendClient";
import { useAction, type Action } from "../layout/contract";
import type { ChangeHandler } from "./Changes";

/**
 * An action of a view that sends one change of the open project, while the calling component
 * is mounted: offered as `action` (see {@link useAction}), greyed out while `subject`, what
 * the change is about (e.g. the selected IDs), is `null`. Running it first calls `before`, so
 * an input begun on the selection (the Pet Palette, a mode begun from it) stops, then sends
 * `send(subject)`; the answer of the backend goes to `handleChange`, and its status (`null`
 * for an error of the backend) to `after`. While the backend works on it, running it again
 * sends nothing. Returns the run, e.g. for a key.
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
}): () => void {
  // While the backend works on the change.
  const sending = useRef(false);

  async function sendChange(of: Subject): Promise<void> {
    sending.current = true;
    try {
      const status = handleChange(await send(of));
      after?.(status);
    } finally {
      sending.current = false;
    }
  }

  const run = () => {
    if (subject === null || sending.current) {
      return;
    }
    before();
    void sendChange(subject);
  };

  useAction({ ...action, disabled: subject === null, run });
  return run;
}
