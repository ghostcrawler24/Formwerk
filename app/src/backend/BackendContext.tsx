import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";

import type { BackendClient, CoreClient } from "./BackendClient";
import {
  BackendGuard,
  IDLE,
  type BackendActivity,
  type RunningAction,
} from "./BackendGuard";
import type { MeshHold, MeshStore } from "./MeshStore";

const BackendContext = createContext<BackendGuard | null>(null);

/**
 * Makes `backend`, the core or its mock, the {@link BackendClient} of every component inside, behind a
 * {@link BackendGuard}: while a long action runs, it refuses what would change the project.
 */
export function BackendProvider({
  backend,
  children,
}: {
  backend: CoreClient;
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

/**
 * `value`, what a view shows beside the state of the project (a comparison, another branch, a
 * merge), once the mesh store has the meshes `meshKeysOf` names of it, which it holds as long as
 * the view shows them (#622). Until then the value before, at first `empty`, so that a view never
 * draws a part; also if they cannot be had, which the user reads (see {@link MeshStore.load}) and
 * `onFailure` gets it for: the core may not have them any more, so whoever asked for `value` asks
 * again with the next state of the project, and the new answer brings its meshes.
 * `value` must stay the same object as long as nothing changes, and `meshKeysOf` the same function.
 */
export function useWithMeshes<Value>(
  value: Value,
  meshKeysOf: (value: Value) => Iterable<string>,
  empty: Value,
  onFailure?: (value: Value) => void,
): Value {
  const meshStore = useMeshStore();
  const [shown, setShown] = useState<{ readonly value: Value }>({ value: empty });
  const held = useRef<MeshHold | null>(null);
  useEffect(() => {
    let current = true;
    void meshStore.load(meshKeysOf(value), () => current).then((hold) => {
      if (!current) {
        hold?.release();
      } else if (hold === null) {
        onFailure?.(value);
      } else {
        held.current?.release();
        held.current = hold;
        setShown({ value });
      }
    });
    return () => {
      current = false;
    };
  }, [meshStore, value, meshKeysOf]);
  useEffect(
    () => () => {
      held.current?.release();
      held.current = null;
    },
    [meshStore],
  );
  return shown.value;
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
