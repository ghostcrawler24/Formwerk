import { createContext, useContext, useMemo, type ReactNode } from "react";

import type {
  BackendClient,
  ComponentEntry,
  ErrorMessage,
  ProjectState,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/**
 * Gives the Bauteil-Liste (`componentList`) of the open project as `project` has it: asked of
 * the core with the first call, the same answer for every further one. A new project state
 * has a loader of its own, so an effect with the loader as its dependency runs anew after
 * every change and never gets a list of the state before.
 */
export type ComponentListLoader = () => Promise<Result<ComponentEntry[], ErrorMessage>>;

const ComponentListContext = createContext<ComponentListLoader | null>(null);

/**
 * Gives the components inside one {@link ComponentListLoader} per state of the open project,
 * which they share (#497): the panels „Bauteile“, „KI-Chat“, „Kommentare“ and „Notizen“ all
 * need the list after every change, and the core is asked once.
 */
export function ComponentListProvider({
  project,
  children,
}: {
  project: ProjectState;
  children: ReactNode;
}) {
  const backend = useBackend();
  const load = useMemo(() => loaderFor(backend, project), [backend, project]);
  return <ComponentListContext.Provider value={load}>{children}</ComponentListContext.Provider>;
}

/** The loader of the Bauteil-Liste for the current state of the open project. */
export function useComponentListLoader(): ComponentListLoader {
  const load = useContext(ComponentListContext);
  if (load === null) {
    throw new Error("useComponentListLoader needs a ComponentListProvider around the component");
  }
  return load;
}

/** The loader for the state `_project`, which only tells it from that of another state. */
function loaderFor(backend: BackendClient, _project: ProjectState): ComponentListLoader {
  let asked: ReturnType<ComponentListLoader> | null = null;
  return () => {
    asked ??= backend.componentList().then((result) => {
      if (result.status === "error") {
        // Not kept: the next one who needs the list asks again.
        asked = null;
      }
      return result;
    });
    return asked;
  };
}
