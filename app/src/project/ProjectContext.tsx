import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type DependencyList,
  type EffectCallback,
  type ReactNode,
} from "react";

import type { ErrorMessage, ProjectState, Result } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Subject } from "../backend/Subjects";
import { keepEqual } from "./keepEqual";
import type { ProjectStore, Question } from "./ProjectStore";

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
  const store = useStore("useProject");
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
 * so with the `deps` of that. Without a {@link ProjectProvider} it is a `useEffect`. Where only some
 * changes can bring another answer, {@link useAnswerEffect} asks after those alone.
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

/**
 * `useEffect` that also runs anew once the core may answer otherwise on one of the subjects `of`
 * (#628), without rendering the component: for a question to the core. A change of a wall asks for
 * no notes again; a state that does not say what changed (another branch, a Pull, a merge,
 * „Aktualisieren“, an order of the AI) runs every one. `of` may be a function, called each time, and
 * its latest counts. It runs after the render the state brings. Without a {@link ProjectProvider}
 * it is a `useEffect`.
 */
export function useAnswerEffect(
  of: readonly Subject[] | (() => readonly Subject[]),
  effect: EffectCallback,
  deps: DependencyList,
): void {
  const store = useContext(ProjectContext);
  const latest = useRef(of);
  useLayoutEffect(() => {
    latest.current = of;
  });
  useEffect(() => {
    let stop = effect();
    if (store === null) {
      return stop;
    }
    let seen = store.revisions;
    const stopListening = store.onAnswers(() => {
      const before = seen;
      seen = store.revisions;
      const subjects = typeof latest.current === "function" ? latest.current() : latest.current;
      if (subjects.some((subject) => seen[subject] !== before[subject])) {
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

/** A number that changes once the core may answer otherwise on `subject` (see {@link useAnswerEffect}). */
export function useRevision(subject: Subject): number {
  const store = useStore("useRevision");
  return useSyncExternalStore(store.onAnswers, () => store.revisions[subject]);
}

/**
 * Asks the core a {@link Question} that others ask as well, once for all of them (see
 * {@link ProjectStore.load}); the same function on every render. Without a
 * {@link ProjectProvider} everybody asks for himself.
 */
export function useLoad(): <Data>(
  question: Question<Data>,
) => Promise<Result<Data, ErrorMessage>> {
  const store = useContext(ProjectContext);
  const backend = useBackend();
  return useCallback(
    (question) => (store === null ? question.ask(backend) : store.load(backend, question)),
    [store, backend],
  );
}

/** The store itself, to read the state without rendering with it, or to {@link ProjectStore.outdate}. */
export function useProjectStore(): ProjectStore {
  return useStore("useProjectStore");
}

function useStore(hook: string): ProjectStore {
  const store = useContext(ProjectContext);
  if (store === null) {
    throw new Error(`${hook} needs a ProjectProvider around the component`);
  }
  return store;
}
