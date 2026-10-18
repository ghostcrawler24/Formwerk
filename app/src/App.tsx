import { useState } from "react";

import type { BackendClient, ProjectState } from "./backend/BackendClient";
import { BackendProvider } from "./backend/BackendContext";
import { StartScreen } from "./start/StartScreen";

/**
 * The UI of Formwerk. It reaches the core only through `backend`. Without an open project
 * it shows the start screen; the open project's state lives here, so the start screen and
 * whatever shows the project stay apart.
 */
export function App({ backend }: { backend: BackendClient }) {
  const [project, setProject] = useState<ProjectState | null>(null);

  return (
    <BackendProvider backend={backend}>
      {project === null ? (
        <StartScreen onProjectOpened={setProject} />
      ) : (
        <OpenProject project={project} />
      )}
    </BackendProvider>
  );
}

/** The open project, for now only its name; the shell takes this place (#29). */
function OpenProject({ project }: { project: ProjectState }) {
  return (
    <main className="open-project">
      <span className="logo">FORMWERK</span>
      <h1 className="open-project-name">{project.name}</h1>
    </main>
  );
}
