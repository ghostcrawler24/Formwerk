import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import type {
  BackendClient,
  ComponentEntry,
  ErrorMessage,
  ProjectState,
  Result,
  SavedViewSettings,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { shownSettings } from "./SavedViews";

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
 * The {@link UndrawnComponents} of the views: `model` those of 3D, `ofViews` those of each floor
 * plan shown otherwise (#593): of a Storey, by its ID, and of an open Saved View (#599), by its.
 */
interface UndrawnOfViews {
  readonly model: UndrawnComponents;
  readonly ofViews: ReadonlyMap<string, UndrawnComponents>;
}

/** None in any view, the same object on every render. */
const NONE_IN_VIEWS: UndrawnOfViews = { model: NONE_UNDRAWN, ofViews: new Map() };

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
 * The {@link UndrawnComponents} of the open project that any view may take; none outside a
 * {@link ComponentListProvider}.
 */
export function useUndrawnComponents(): UndrawnComponents {
  const { model, ofViews } = useContext(UndrawnComponentsContext);
  return useMemo(
    () => new Map([model, ...ofViews.values()].flatMap((components) => [...components])),
    [model, ofViews],
  );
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
  const { model, ofViews } = useContext(UndrawnComponentsContext);
  const view = savedViewId ?? storeyId;
  const undrawn = (view === null ? undefined : ofViews.get(view)) ?? model;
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
 * projects have none, and nothing more is asked. That is asked for 3D and for each floor plan that
 * may show others: with something chosen for it (#599, #593), or once 3D has another Umbau-Filter
 * than the standard. `null` if the core does not answer.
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
        ...(scene.stairs ?? []),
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
  const selectableIn = async (
    storeyId: string | null,
    savedViewId: string | null,
  ): Promise<UndrawnComponents | null> => {
    const selectable = await backend.selectByCriteria([], storeyId, savedViewId);
    if (selectable.status === "error") {
      return null;
    }
    const allowed = new Set(selectable.data);
    return new Map(
      undrawn.filter(({ id }) => allowed.has(id)).map((entry) => [entry.id, storeyOf(entry)]),
    );
  };
  // With the first Umbau-Filter 3D shows what a floor plan with nothing chosen shows.
  const { renovationFilter, renovationFilters = [] } = project;
  const filtered = (renovationFilter ?? "") !== "" && renovationFilter !== renovationFilters[0]?.id;
  const differs = (shown: SavedViewSettings | null | undefined) =>
    filtered ||
    (shown?.combinations.length ?? 0) > 0 ||
    (shown?.overrideRules ?? []).length > 0 ||
    (shown?.own ?? []).length > 0;
  const storeyIds = [...new Set(undrawn.map(storeyOf))].filter((id) => id !== null);
  const views = [
    ...storeyIds
      .filter((id) => differs(shownSettings(project, undefined, id)))
      .map((id) => ({ id, storeyId: id, savedViewId: null })),
    ...viewScenes
      .filter(({ viewId }) => differs(project.savedViews?.find(({ id }) => id === viewId)?.shown))
      .map(({ viewId }) => ({ id: viewId, storeyId: null, savedViewId: viewId })),
  ];
  const [model, ...inViews] = await Promise.all([
    selectableIn(null, null),
    ...views.map((view) => selectableIn(view.storeyId, view.savedViewId)),
  ]);
  if (model === null) {
    return null;
  }
  return {
    model,
    ofViews: new Map(views.map(({ id }, index) => [id, inViews[index] ?? NONE_UNDRAWN])),
  };
}

/** Whether `left` and `right` have the same components in every view. */
function sameInViews(left: UndrawnOfViews, right: UndrawnOfViews): boolean {
  return (
    sameComponents(left.model, right.model) &&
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
