import { useCallback, useEffect, useState } from "react";

import type { BackendClient, ProjectState } from "./backend/BackendClient";
import { BackendProvider, useBackend, useMeshStore } from "./backend/BackendContext";
import { TitleBar } from "./layout/TitleBar";
import { UpdateBar } from "./layout/UpdateBar";
import { UpdatesContext, useUpdateCheck } from "./layout/updates";
import { StartScreen } from "./start/StartScreen";
import { useToast } from "./toast/useToast";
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
 * nothing.
 */
export function App({ backend, appWindow }: { backend: BackendClient; appWindow?: AppWindow }) {
  const content = (
    <BackendProvider backend={backend}>
      <OpenProjectOrStart />
    </BackendProvider>
  );
  return appWindow === undefined ? (
    content
  ) : (
    <AppWindowProvider appWindow={appWindow}>{content}</AppWindowProvider>
  );
}

/**
 * The open project, or the start screen, which has the title bar without menus. Below the
 * title bar, both show a new version (#529), asked for once and on demand (#531), so it lives
 * here too, with the toast that answers the demand. It asks through the `BackendProvider`,
 * which keeps the order of the installing and the changes (#502).
 *
 * It shows a state only with all its meshes (#620): one whose meshes could not be fetched leaves
 * the last picture, with the reason as a toast, until the next state.
 */
function OpenProjectOrStart() {
  const backend = useBackend();
  const [project, setProject] = useState<ProjectState | null>(null);
  const { toast, showToast } = useToast();
  const updates = useUpdateCheck(backend, showToast);
  const meshStore = useMeshStore();
  useEffect(() => meshStore.onFailure(showToast), [meshStore, showToast]);
  const closed = useCallback(() => setProject(null), []);
  // A state that arrives after its project was closed opens nothing again.
  const changed = useCallback(
    (state: ProjectState) => {
      if (meshStore.holds(state)) {
        setProject((open) => (open !== null && open.folder === state.folder ? state : open));
      }
    },
    [meshStore],
  );
  // The backend has this project open now: without its meshes, the picture of another one, whose
  // changes would go to this one, must not stay either.
  const opened = useCallback(
    (state: ProjectState) => {
      const complete = meshStore.holds(state);
      setProject((open) => (complete ? state : open?.folder === state.folder ? open : null));
    },
    [meshStore],
  );

  return (
    <UpdatesContext.Provider value={updates}>
      {project === null ? (
        <div className="start-frame">
          <TitleBar />
          <UpdateBar />
          <StartScreen onProjectOpened={opened} />
        </div>
      ) : (
        // Keyed by the folder: a project cloned from GitHub replaces this one with fresh tabs.
        <Workspace
          key={project.folder}
          project={project}
          onChanged={changed}
          onClosed={closed}
          onOpened={opened}
        />
      )}
      {toast}
    </UpdatesContext.Provider>
  );
}
