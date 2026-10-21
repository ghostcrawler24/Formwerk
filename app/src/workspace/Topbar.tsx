/**
 * The workspace's component in the topbar: the name of the open project and „Projekt
 * schließen“, which hands on to `onCloseProject`. The offered actions (menus, commands and
 * tools, e.g. those of `ProjectActions`) are placed by the shell, not here.
 */
export function Topbar({
  projectName,
  onCloseProject,
}: {
  projectName: string;
  onCloseProject: () => void;
}) {
  return (
    <div className="topbar">
      <span className="logo">FORMWERK</span>
      <h1 className="topbar-project">{projectName}</h1>
      <button type="button" className="btn" onClick={onCloseProject}>
        Projekt schließen
      </button>
    </div>
  );
}
