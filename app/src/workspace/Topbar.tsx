import { useActions } from "../layout/contract";
import { useModelCommitAction } from "./ModelCommitDialog";

/**
 * The topbar of the open project: the name of the project, the actions offered through the
 * layout contract (e.g. the wall tool), and „Projekt schließen“, which hands on to
 * `onCloseProject`. It offers „Model Commit“ itself, as an action like the others, so a
 * later shell can show it elsewhere.
 */
export function Topbar({
  projectName,
  onCloseProject,
}: {
  projectName: string;
  onCloseProject: () => void;
}) {
  useModelCommitAction();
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
