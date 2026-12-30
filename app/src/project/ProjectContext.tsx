import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type DependencyList,
  type EffectCallback,
  type ReactNode,
} from "react";

import type { ProjectState } from "../backend/BackendClient";
import { keepEqual } from "./keepEqual";
import type { ProjectStore } from "./ProjectStore";

const ProjectContext = createContext<ProjectStore | null>(null);

/** Makes `store` the open project of every component inside. */
export function ProjectProvider({
  store,
  children,
}: {
  store: ProjectStore;
  children: ReactNode;
}) {
  return <ProjectContext.Provider value={store}>{children}</ProjectContext.Provider>;
}

/** The whole state, another object after each one (see {@link ProjectStore}). */
export const wholeProject = (project: ProjectState): ProjectState => project;

/**
 * What `select` takes of the state of the open project, e.g. `(project) => project.units`. The
 * component renders anew only when that changed: an equal part is the same object, also one that
 * `select` puts together. With {@link wholeProject} it renders with every state.
 */
export function useProject<Part>(select: (project: ProjectState) => Part): Part {
  const store = useContext(ProjectContext);
  if (store === null) {
    throw new Error("useProject needs a ProjectProvider around the component");
  }
  // The part read last, for a `select` that is another function with each render: also of a render
  // React starts over, which has to get the same object again. Only which of two equal objects it
  // is depends on it.
  const last = useRef<Part | undefined>(undefined);
  const read = useMemo(() => {
    let read: { readonly project: ProjectState; readonly part: Part } | null = null;
    return () => {
      const { project } = store;
      if (read?.project !== project) {
        const part = select(project);
        read = {
          project,
          // The whole state stays another object, however equal.
          part: Object.is(part, project) ? part : keepEqual(last.current, part),
        };
        last.current = read.part;
      }
      return read.part;
    };
  }, [store, select]);
  return useSyncExternalStore(store.subscribe, read);
}

/**
 * `useEffect` that also runs anew after each new state of the open project, without rendering the
 * component: for a question to the core whose answer may be another one then, although nothing the
 * component shows of the state changed. It runs once per state, after the render the state brings,
 * so with the `deps` of that. Without a {@link ProjectProvider} it is a `useEffect`.
 */
export function useProjectEffect(effect: EffectCallback, deps: DependencyList): void {
  const store = useContext(ProjectContext);
  useEffect(() => {
    let stop = effect();
    if (store === null) {
      return stop;
    }
    let seen = store.project;
    const stopListening = store.onShown(() => {
      if (seen !== store.project) {
        seen = store.project;
        stop?.();
        stop = effect();
      }
    });
    return () => {
      stopListening();
      stop?.();
    };
  }, [store, ...deps]);
}
