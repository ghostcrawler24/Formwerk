import { useCallback, useMemo } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { Statusbar } from "./Statusbar";
import { Topbar } from "./Topbar";

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. „Projekt schließen“ closes the project in the backend and then
 * hands on to `onClosed`.
 */
export function Workspace({ project, onClosed }: { project: ProjectState; onClosed: () => void }) {
  const backend = useBackend();
  const closeProject = useCallback(async () => {
    await backend.closeProject();
    onClosed();
  }, [backend, onClosed]);
  const registrations = useMemo(
    () => workspaceRegistrations(project, () => void closeProject()),
    [project, closeProject],
  );
  return <Shell registrations={registrations} />;
}

/**
 * Every component of the open project, with its preferred place. A new panel, tab or
 * dialog gets its entry here; it gets what it needs of the project as props.
 */
function workspaceRegistrations(project: ProjectState, closeProject: () => void): Registration[] {
  return [
    {
      id: "topbar",
      title: "Topbar",
      place: "topbar",
      component: <Topbar projectName={project.name} onCloseProject={closeProject} />,
    },
    { id: "statusbar", title: "Statusleiste", place: "statusbar", component: <Statusbar /> },
  ];
}
