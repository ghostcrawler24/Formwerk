import { useCallback, useState } from "react";

import type { BackendClient, ProjectState } from "./backend/BackendClient";
import { BackendProvider } from "./backend/BackendContext";
import { StartScreen } from "./start/StartScreen";
import { Workspace } from "./workspace/Workspace";

/**
 * The UI of Formwerk. It reaches the core only through `backend`. Without an open project
 * it shows the start screen, with one the workspace in the shell; the open project's state
 * lives here, so the start screen and the workspace stay apart.
 */
export function App({ backend }: { backend: BackendClient }) {
  const [project, setProject] = useState<ProjectState | null>(null);
  const closed = useCallback(() => setProject(null), []);

  return (
    <BackendProvider backend={backend}>
      {project === null ? (
        <StartScreen onProjectOpened={setProject} />
      ) : (
        <Workspace project={project} onClosed={closed} />
      )}
    </BackendProvider>
  );
}
