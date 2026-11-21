import { useCallback, useState } from "react";

import type { BackendClient, ProjectState } from "./backend/BackendClient";
import { BackendProvider } from "./backend/BackendContext";
import { TitleBar } from "./layout/TitleBar";
import { StartScreen } from "./start/StartScreen";
import { AppWindowProvider, type AppWindow } from "./window/AppWindow";
import { Workspace } from "./workspace/Workspace";
import "./App.css";

/**
 * The UI of Formwerk. It reaches the core only through `backend`. Without an open project
 * it shows the start screen, with one the workspace in the shell; the open project's state
 * lives here, so the start screen and the workspace stay apart. After a change, the state
 * the backend returns replaces it, and everything shown of the project follows.
 *
 * The window buttons of the title bar go to `appWindow` (#206); without one they do
 * nothing. The start screen has the title bar without menus.
 */
export function App({ backend, appWindow }: { backend: BackendClient; appWindow?: AppWindow }) {
  const [project, setProject] = useState<ProjectState | null>(null);
  const closed = useCallback(() => setProject(null), []);
  // A state that arrives after its project was closed opens nothing again.
  const changed = useCallback(
    (state: ProjectState) =>
      setProject((open) => (open !== null && open.folder === state.folder ? state : open)),
    [],
  );

  const content = (
    <BackendProvider backend={backend}>
      {project === null ? (
        <div className="start-frame">
          <TitleBar />
          <StartScreen onProjectOpened={setProject} />
        </div>
      ) : (
        // Keyed by the folder: a project cloned from GitHub replaces this one with fresh tabs.
        <Workspace
          key={project.folder}
          project={project}
          onChanged={changed}
          onClosed={closed}
          onOpened={setProject}
        />
      )}
    </BackendProvider>
  );
  return appWindow === undefined ? (
    content
  ) : (
    <AppWindowProvider appWindow={appWindow}>{content}</AppWindowProvider>
  );
}
