import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

import type {
  BackendClient,
  ComponentEntry,
  ErrorMessage,
  ProjectState,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useLoad, useProjectStore } from "../project/ProjectContext";
import { COMPONENT_LIST } from "../project/questions";

/**
 * Gives the Bauteil-Liste (`componentList`) of the open project as it is now: asked of the core
 * with the first call, the same answer for every further one until the components may have
 * changed (see {@link COMPONENT_LIST}).
 */
export type ComponentListLoader = () => Promise<Result<ComponentEntry[], ErrorMessage>>;

/**
 * The components of the open project that no view draws, by ID, each with its Storey (`null`
 * without one): e.g. a Freiform or an imported Objekt, of which no scene has a part (#554). One
 * on a hidden or locked Layer (#171) or hidden by the Umbau-Filter (#326) is not among them.
 */
export type UndrawnComponents = ReadonlyMap<string, string | null>;

/** No such component, the same map on every render. */
const NONE_UNDRAWN: UndrawnComponents = new Map();

const UndrawnComponentsContext = createContext<UndrawnComponents>(NONE_UNDRAWN);

/**
 * Gives the components inside what the views do not draw of the open project
 * ({@link useUndrawnComponents}), found with the same Bauteil-Liste the panels show (#497).
 */
export function ComponentListProvider({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const store = useProjectStore();
  const load = useComponentListLoader();
  // Those of the last state stay until the list of the new one is there.
  const [undrawn, setUndrawn] = useState(NONE_UNDRAWN);
  // What a scene draws changes with nothing else either.
  useAnswerEffect(
    ["components"],
    () => {
      let current = true;
      void undrawnOf(backend, store.project, load).then((found) => {
        if (current && found !== null) {
          setUndrawn((last) => (sameComponents(last, found) ? last : found));
        }
      });
      return () => {
        current = false;
      };
    },
    [backend, store, load],
  );
  return (
    <UndrawnComponentsContext.Provider value={undrawn}>
      {children}
    </UndrawnComponentsContext.Provider>
  );
}

/** The {@link UndrawnComponents} of the open project; none outside a {@link ComponentListProvider}. */
export function useUndrawnComponents(): UndrawnComponents {
  return useContext(UndrawnComponentsContext);
}

/**
 * The IDs of the {@link UndrawnComponents} on the Storey `storeyId`, for the selection of its
 * floor plan; `null` for those of every Storey, as in 3D. The same list until they change.
 */
export function useUndrawnIds(storeyId: string | null): readonly string[] {
  const undrawn = useUndrawnComponents();
  return useMemo(
    () => [...undrawn].filter(([, on]) => storeyId === null || on === storeyId).map(([id]) => id),
    [undrawn, storeyId],
  );
}

/** The loader of the Bauteil-Liste of the open project, the same function on every render. */
export function useComponentListLoader(): ComponentListLoader {
  const load = useLoad();
  return useCallback(() => load(COMPONENT_LIST), [load]);
}

/**
 * The {@link UndrawnComponents} of `project`: those of its Bauteil-Liste of which no scene has a
 * part and which a selection may take. The list says nothing of Layers, so where it has any such
 * component, the core says which it would select (`selectByCriteria` without a criterion); most
 * projects have none, and nothing more is asked. `null` if the core does not answer.
 */
async function undrawnOf(
  backend: BackendClient,
  project: ProjectState,
  load: ComponentListLoader,
): Promise<UndrawnComponents | null> {
  const listed = await load();
  if (listed.status === "error") {
    return null;
  }
  const drawn = new Set(
    [
      ...project.allStoreysScene.meshes,
      ...project.scenes.flatMap((scene) => [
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
    return NONE_UNDRAWN;
  }
  const selectable = await backend.selectByCriteria([], null);
  if (selectable.status === "error") {
    return null;
  }
  const allowed = new Set(selectable.data);
  const entries = new Map(listed.data.map((entry) => [entry.id, entry]));
  // A Subblock stands on the Storey of its host.
  const storeyOf = (entry: ComponentEntry): string | null =>
    entry.storeyId ?? (entry.hostId == null ? null : (entries.get(entry.hostId)?.storeyId ?? null));
  return new Map(
    undrawn.filter(({ id }) => allowed.has(id)).map((entry) => [entry.id, storeyOf(entry)]),
  );
}

/** Whether `left` and `right` have the same components on the same Storeys. */
function sameComponents(left: UndrawnComponents, right: UndrawnComponents): boolean {
  return (
    left.size === right.size &&
    [...left].every(([id, storeyId]) => right.has(id) && right.get(id) === storeyId)
  );
}
