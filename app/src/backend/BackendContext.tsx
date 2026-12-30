import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react";

import type { BackendClient } from "./BackendClient";
import {
  BackendGuard,
  IDLE,
  type BackendActivity,
  type RunningAction,
} from "./BackendGuard";
import type { MeshStore } from "./MeshStore";

const BackendContext = createContext<BackendGuard | null>(null);

/**
 * Makes `backend` the {@link BackendClient} of every component inside, behind a
 * {@link BackendGuard}: while a long action runs, it refuses what would change the project.
 */
export function BackendProvider({
  backend,
  children,
}: {
  backend: BackendClient;
  children: ReactNode;
}) {
  const guard = useMemo(() => new BackendGuard(backend), [backend]);
  useEffect(() => guard.connect(), [guard]);
  return <BackendContext.Provider value={guard}>{children}</BackendContext.Provider>;
}

/** The {@link BackendClient} of the app, the only way for a component to reach the core. */
export function useBackend(): BackendClient {
  return useGuard().client;
}

/** The geometry of the display meshes by their Mesh Keys (#620). */
export function useMeshStore(): MeshStore {
  return useGuard().meshStore;
}

function useGuard(): BackendGuard {
  const guard = useContext(BackendContext);
  if (guard === null) {
    throw new Error("useBackend and useMeshStore need a BackendProvider around the component");
  }
  return guard;
}

/** What runs in the backend, to ask at the moment of a click or key (see {@link BackendActivity}). */
export function useBackendActivity(): BackendActivity {
  return useContext(BackendContext) ?? IDLE;
}

/** The long action to show, e.g. the opening of a project; `null` without one (#502, #503). */
export function useRunningAction(): RunningAction | null {
  const activity = useBackendActivity();
  return useSyncExternalStore(activity.subscribe, activity.shown);
}

/**
 * Why the project cannot be changed right now, to grey out what would change it and say why;
 * `null` if it can. Like {@link useRunningAction} only for a lock worth showing, but it does
 * not change with every report.
 */
export function useLockReason(): string | null {
  const activity = useBackendActivity();
  return useSyncExternalStore(activity.subscribe, activity.lockShown);
}
