import type {
  ChangeResult,
  ChangeStatus,
  ErrorMessage,
  ProjectState,
  Result,
} from "../backend/BackendClient";

/**
 * Takes the answer of the backend to a change of the open project (`createWall`,
 * `moveObjects`, `moveCorner`, `changeThickness`, `deleteObjects`, `joinCorners`,
 * `switchReferenceSides`, `undo`, `redo`, `changeStoreys`) and gives the status of the
 * change, `null` for an error of the backend. See {@link changeHandler}.
 */
export type ChangeHandler = (result: Result<ChangeResult, ErrorMessage>) => ChangeStatus | null;

/**
 * The IDs of the components the change of `result` created, by its Change Entries
 * (`created`), e.g. the copies of „Kopieren“ or the new parts of „Teilen“; none for an error.
 */
export function createdIds(result: Result<ChangeResult, ErrorMessage>): string[] {
  return result.status === "ok"
    ? result.data.entries
        .filter((entry) => entry.operation === "created")
        .map((entry) => entry.entityId)
    : [];
}

/**
 * Whether there is a `reason` why nothing changes now (see `BackendActivity.refusal`); it then
 * goes to `handleChange`, which shows it like the message of an error of the backend.
 */
export function refused(reason: string | null, handleChange: ChangeHandler): boolean {
  if (reason === null) {
    return false;
  }
  handleChange({ status: "error", error: { message: reason } });
  return true;
}

/**
 * The common end of every change to the open project: the project state afterwards goes to
 * `onChanged`, also when the core blocked the change; the core's message of a blocked
 * change, its notice beside an accepted one (e.g. a reference of the
 * Werkzeug-Voreinstellungen that fell back) and the message of an error of the backend go
 * to `notify`.
 */
export function changeHandler(
  onChanged: (state: ProjectState) => void,
  notify: (message: string) => void,
): ChangeHandler {
  return (result) => {
    if (result.status === "error") {
      notify(result.error.message);
      return null;
    }
    onChanged(result.data.state);
    if (result.data.status === "blocked" && result.data.message !== null) {
      notify(result.data.message);
    } else if (result.data.notice != null) {
      notify(result.data.notice);
    }
    return result.data.status;
  };
}
