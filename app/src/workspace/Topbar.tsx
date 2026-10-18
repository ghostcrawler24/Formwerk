import type { ProjectState } from "../backend/BackendClient";
import { useActions } from "../layout/contract";
import { useHistoryActions } from "./History";
import { useModelCommitAction } from "./ModelCommitDialog";
import { useStoreysAction } from "./StoreysDialog";

/**
 * The topbar of the open project: the name of the project, the actions offered through the
 * layout contract (e.g. the wall tool), and „Projekt schließen“, which hands on to
 * `onCloseProject`. It offers the actions of the project itself, like the others, so a
 * later shell can show them elsewhere: „Rückgängig“ and „Wiederholen“ with the names of
 * the next Undo Steps `undo` and `redo` (see {@link useHistoryActions}, which gets
 * `onHistoryStep`, `onChanged` and `notify`), „Model Commit“ and „Geschosse“.
 */
export function Topbar({
  projectName,
  undo,
  redo,
  onHistoryStep,
  onChanged,
  notify,
  onCloseProject,
}: {
  projectName: string;
  undo: string | null;
  redo: string | null;
  onHistoryStep: () => void;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
  onCloseProject: () => void;
}) {
  useHistoryActions({ undo, redo, onStep: onHistoryStep, onChanged, notify });
  useModelCommitAction();
  useStoreysAction();
  const actions = useActions();
  return (
    <div className="topbar">
      <span className="logo">FORMWERK</span>
      <h1 className="topbar-project">{projectName}</h1>
      <div className="topbar-actions">
        {actions.map((action) => (
          <button
            key={action.id}
            type="button"
            className="btn"
            title={action.title}
            aria-pressed={action.pressed}
            disabled={action.disabled}
            onClick={action.run}
          >
            {action.label}
          </button>
        ))}
      </div>
      <button type="button" className="btn" onClick={onCloseProject}>
        Projekt schließen
      </button>
    </div>
  );
}
