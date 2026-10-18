import { useCallback, useState } from "react";

import type { BackendClient, ProjectState } from "./backend/BackendClient";
import { BackendProvider } from "./backend/BackendContext";
import { StartScreen } from "./start/StartScreen";
import { Workspace } from "./workspace/Workspace";

/**
 * The UI of Formwerk. It reaches the core only through `backend`. Without an open project
 * it shows the start screen, with one the workspace in the shell; the open project's state
 * lives here, so the start screen and the workspace stay apart. After a change, the state
 * the backend returns replaces it, and everything shown of the project follows.
 */
export function App({ backend }: { backend: BackendClient }) {
  const [project, setProject] = useState<ProjectState | null>(null);
  const closed = useCallback(() => setProject(null), []);
  // A state that arrives after its project was closed opens nothing again.
  const changed = useCallback(
    (state: ProjectState) =>
      setProject((open) => (open !== null && open.folder === state.folder ? state : open)),
    [],
  );

  return (
    <BackendProvider backend={backend}>
      {project === null ? (
        <StartScreen onProjectOpened={setProject} />
      ) : (
        <Workspace project={project} onChanged={changed} onClosed={closed} />
      )}
    </BackendProvider>
  );
}
