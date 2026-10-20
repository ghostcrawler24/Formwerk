import { useActions } from "../layout/contract";

/**
 * The topbar of the open project: the name of the project, the actions offered through the
 * layout contract (e.g. the wall tool, or those of the project itself, see
 * `ProjectActions`), and „Projekt schließen“, which hands on to `onCloseProject`.
 */
export function Topbar({
  projectName,
  onCloseProject,
}: {
  projectName: string;
  onCloseProject: () => void;
}) {
  // The tools stand in the shell's toolbar.
  const actions = useActions().filter((action) => action.group !== "tool");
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
