import { useCallback, useEffect, useRef, useState } from "react";

import type { CoreClient, ProjectState } from "./backend/BackendClient";
import {
  BackendProvider,
  useBackend,
  useBackendActivity,
  useMeshStore,
} from "./backend/BackendContext";
import { TitleBar } from "./layout/TitleBar";
import { UpdateBar } from "./layout/UpdateBar";
import { UpdatesContext, useUpdateCheck } from "./layout/updates";
import { frameRendered, takeUnshown } from "./profile";
import { ProjectProvider } from "./project/ProjectContext";
import { ProjectStore } from "./project/ProjectStore";
import { StartScreen } from "./start/StartScreen";
import { useToast } from "./toast/useToast";
import { AppWindowProvider, type AppWindow } from "./window/AppWindow";
import { Workspace } from "./workspace/Workspace";
import "./App.css";

/**
 * The UI of Formwerk. It reaches the core only through `backend`. Without an open project
 * it shows the start screen, with one the workspace in the shell. The state of the open project
 * lives in a {@link ProjectStore}, which is made here, so the start screen and the workspace stay
 * apart. After a change it takes the state the backend returns, and what shows a part of the
 * project that changed follows, without this component or the frame of the workspace (#627).
 *
 * The window buttons of the title bar go to `appWindow` (#206); without one they do
 * nothing.
 */
export function App({ backend, appWindow }: { backend: CoreClient; appWindow?: AppWindow }) {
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
  const activity = useBackendActivity();
  const [store, setStore] = useState<ProjectStore | null>(null);
  // The same at once, for an answer that arrives before the next render.
  const openStore = useRef<ProjectStore | null>(null);
  const show = useCallback((next: ProjectStore | null) => {
    openStore.current = next;
    setStore(next);
  }, []);
  const { toast, showToast } = useToast();
  const updates = useUpdateCheck(backend, showToast);
  const meshStore = useMeshStore();
  useEffect(() => meshStore.onFailure(showToast), [meshStore, showToast]);
  // The way of a command to the picture (#616) ends here where no view got a new scene.
  useEffect(() => store?.onShown(() => frameRendered(takeUnshown())), [store]);
  const closed = useCallback(() => show(null), [show]);
  // A state that arrives after its project was closed opens nothing again.
  const changed = useCallback((state: ProjectState) => openStore.current?.take(state), []);
  // What the core draws behind, e.g. the other Storeys after the opening (#667).
  useEffect(
    () => (store === null ? undefined : activity.onDrawn(changed)),
    [store, activity, changed],
  );
  // The backend has this project open now: without its meshes, the picture of another one, whose
  // changes would go to this one, must not stay either.
  const opened = useCallback(
    (state: ProjectState) => {
      if (openStore.current?.project.folder === state.folder) {
        openStore.current.take(state);
      } else {
        show(meshStore.holds(state) ? new ProjectStore(state, meshStore, activity) : null);
      }
    },
    [meshStore, activity, show],
  );

  return (
    <UpdatesContext.Provider value={updates}>
      {store === null ? (
        <div className="start-frame">
          <TitleBar />
          <UpdateBar />
          <StartScreen onProjectOpened={opened} />
        </div>
      ) : (
        // Keyed by the folder: a project cloned from GitHub replaces this one with fresh tabs.
        <ProjectProvider key={store.project.folder} store={store}>
          <Workspace onChanged={changed} onClosed={closed} onOpened={opened} />
        </ProjectProvider>
      )}
      {toast}
    </UpdatesContext.Provider>
  );
}
