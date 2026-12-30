import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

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
 * The components of the open project that no view draws, by ID, each with its Storey (`null`
 * without one): e.g. a Freiform or an imported Objekt, of which no scene has a part (#554). One
 * on a hidden or locked Layer (#171) or hidden by the Umbau-Filter (#326) is not among them.
 */
export type UndrawnComponents = ReadonlyMap<string, string | null>;

/** No such component, the same map on every render. */
const NONE_UNDRAWN: UndrawnComponents = new Map();

/**
 * The {@link UndrawnComponents} of the views: `project` by the Layers of the project, `ofViews`
 * those of each open Saved View with a Layer Combination (#599), by its ID.
 */
interface UndrawnOfViews {
  readonly project: UndrawnComponents;
  readonly ofViews: ReadonlyMap<string, UndrawnComponents>;
}

/** None in any view, the same object on every render. */
const NONE_IN_VIEWS: UndrawnOfViews = { project: NONE_UNDRAWN, ofViews: new Map() };

const UndrawnComponentsContext = createContext<UndrawnOfViews>(NONE_IN_VIEWS);

/**
 * Gives the components inside one {@link ComponentListLoader} per state of the open project,
 * which they share (#497): the panels „Bauteile“, „KI-Chat“, „Kommentare“ and „Notizen“ all
 * need the list after every change, and the core is asked once. The views get from it what they
 * do not draw ({@link useUndrawnComponents}).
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
  // Those of the last state stay until the list of the new one is there.
  const [undrawn, setUndrawn] = useState(NONE_IN_VIEWS);
  useEffect(() => {
    let current = true;
    void undrawnOf(backend, project, load).then((found) => {
      if (current && found !== null) {
        setUndrawn((last) => (sameInViews(last, found) ? last : found));
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, load]);
  return (
    <ComponentListContext.Provider value={load}>
      <UndrawnComponentsContext.Provider value={undrawn}>
        {children}
      </UndrawnComponentsContext.Provider>
    </ComponentListContext.Provider>
  );
}

/**
 * The {@link UndrawnComponents} of the open project, in the Saved View `savedViewId` by its Layers
 * (#599); none outside a {@link ComponentListProvider}.
 */
export function useUndrawnComponents(savedViewId: string | null = null): UndrawnComponents {
  const { project, ofViews } = useContext(UndrawnComponentsContext);
  return (savedViewId === null ? undefined : ofViews.get(savedViewId)) ?? project;
}

/**
 * The IDs of the {@link UndrawnComponents} on the Storey `storeyId`, for the selection of its
 * floor plan, that of the Saved View `savedViewId` if one is given; `null` for those of every
 * Storey, as in 3D. The same list until they change.
 */
export function useUndrawnIds(
  storeyId: string | null,
  savedViewId: string | null = null,
): readonly string[] {
  const undrawn = useUndrawnComponents(savedViewId);
  return useMemo(
    () => [...undrawn].filter(([, on]) => storeyId === null || on === storeyId).map(([id]) => id),
    [undrawn, storeyId],
  );
}

/** The loader of the Bauteil-Liste for the current state of the open project. */
export function useComponentListLoader(): ComponentListLoader {
  const load = useContext(ComponentListContext);
  if (load === null) {
    throw new Error("useComponentListLoader needs a ComponentListProvider around the component");
  }
  return load;
}

/**
 * The {@link UndrawnComponents} of `project`: those of its Bauteil-Liste of which no scene has a
 * part and which a selection may take. The list says nothing of Layers, so where it has any such
 * component, the core says which it would select (`selectByCriteria` without a criterion); most
 * projects have none, and nothing more is asked. For an open Saved View with a Layer Combination
 * it says so too (#599). `null` if the core does not answer.
 */
async function undrawnOf(
  backend: BackendClient,
  project: ProjectState,
  load: ComponentListLoader,
): Promise<UndrawnOfViews | null> {
  const listed = await load();
  if (listed.status === "error") {
    return null;
  }
  const viewScenes = project.viewScenes ?? [];
  const drawn = new Set(
    [
      ...project.allStoreysScene.meshes,
      ...[...project.scenes, ...viewScenes.map(({ scene }) => scene)].flatMap((scene) => [
        ...scene.meshes,
        ...scene.walls,
        ...(scene.slabs ?? []),
        ...(scene.openings ?? []),
      ]),
    ].map((part) => part.entityId),
  );
  const undrawn = listed.data.filter(({ id }) => !drawn.has(id));
  if (undrawn.length === 0) {
    return NONE_IN_VIEWS;
  }
  const entries = new Map(listed.data.map((entry) => [entry.id, entry]));
  // A Subblock stands on the Storey of its host.
  const storeyOf = (entry: ComponentEntry): string | null =>
    entry.storeyId ?? (entry.hostId == null ? null : (entries.get(entry.hostId)?.storeyId ?? null));
  const selectableIn = async (savedViewId: string | null): Promise<UndrawnComponents | null> => {
    const selectable = await backend.selectByCriteria([], null, savedViewId);
    if (selectable.status === "error") {
      return null;
    }
    const allowed = new Set(selectable.data);
    return new Map(
      undrawn.filter(({ id }) => allowed.has(id)).map((entry) => [entry.id, storeyOf(entry)]),
    );
  };
  const layered = viewScenes
    .map(({ viewId }) => viewId)
    .filter((viewId) =>
      project.savedViews
        ?.find(({ id }) => id === viewId)
        ?.shown.combinations.some(({ kind }) => kind === "layerCombination"),
    );
  const [inProject, ...inViews] = await Promise.all([null, ...layered].map(selectableIn));
  if (inProject === null) {
    return null;
  }
  return {
    project: inProject,
    ofViews: new Map(layered.map((viewId, index) => [viewId, inViews[index] ?? NONE_UNDRAWN])),
  };
}

/** Whether `left` and `right` have the same components in every view. */
function sameInViews(left: UndrawnOfViews, right: UndrawnOfViews): boolean {
  return (
    sameComponents(left.project, right.project) &&
    left.ofViews.size === right.ofViews.size &&
    [...left.ofViews].every(([viewId, components]) => {
      const others = right.ofViews.get(viewId);
      return others !== undefined && sameComponents(components, others);
    })
  );
}

/** Whether `left` and `right` have the same components on the same Storeys. */
function sameComponents(left: UndrawnComponents, right: UndrawnComponents): boolean {
  return (
    left.size === right.size &&
    [...left].every(([id, storeyId]) => right.has(id) && right.get(id) === storeyId)
  );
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
