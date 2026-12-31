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
import { isUndrawnKind, type UndrawnKind } from "./ComponentKinds";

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

/**
 * The Freiformen and Objekte of the open project by ID, which may stand alone or sit in another
 * component (#642), each with its host, `null` without one. Unlike {@link UndrawnComponents} it
 * knows nothing of Layers and scenes: a selection only takes what it may.
 */
export type NestableComponents = ReadonlyMap<
  string,
  { readonly kind: UndrawnKind; readonly hostId: string | null }
>;

/** No such component, the same map on every render. */
const NONE_NESTABLE: NestableComponents = new Map();

/**
 * The windows and doors of the open project and the details promoted out of them (`part`, #647),
 * each of these with its opening and the components that sit in it.
 */
export interface DetailComponents {
  readonly openings: ReadonlySet<string>;
  readonly parts: ReadonlyMap<
    string,
    { readonly hostId: string; readonly subblocks: readonly string[] }
  >;
}

/** No such component, the same object on every render. */
const NO_DETAILS: DetailComponents = { openings: new Set(), parts: new Map() };

const DetailComponentsContext = createContext<DetailComponents>(NO_DETAILS);

const NestableComponentsContext = createContext<NestableComponents>(NONE_NESTABLE);

const UndrawnComponentsContext = createContext<UndrawnComponents>(NONE_UNDRAWN);

/**
 * Gives the components inside what the views do not draw of the open project
 * ({@link useUndrawnComponents}) and what of it may sit in another component
 * ({@link useNestableComponents}), found with the same Bauteil-Liste the panels show (#497).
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
  const [nestable, setNestable] = useState(NONE_NESTABLE);
  const [details, setDetails] = useState(NO_DETAILS);
  useAnswerEffect(
    ["components"],
    () => {
      let current = true;
      void load().then((listed) => {
        if (current && listed.status === "ok") {
          const found = nestableAmong(listed.data);
          setNestable((last) => (sameNestable(last, found) ? last : found));
          const listedDetails = detailsAmong(listed.data);
          setDetails((last) => (sameDetails(last, listedDetails) ? last : listedDetails));
        }
      });
      return () => {
        current = false;
      };
    },
    [load],
  );
  return (
    <UndrawnComponentsContext.Provider value={undrawn}>
      <NestableComponentsContext.Provider value={nestable}>
        <DetailComponentsContext.Provider value={details}>
          {children}
        </DetailComponentsContext.Provider>
      </NestableComponentsContext.Provider>
    </UndrawnComponentsContext.Provider>
  );
}

/** The {@link UndrawnComponents} of the open project; none outside a {@link ComponentListProvider}. */
export function useUndrawnComponents(): UndrawnComponents {
  return useContext(UndrawnComponentsContext);
}

/** The {@link NestableComponents} of the open project; none outside a {@link ComponentListProvider}. */
export function useNestableComponents(): NestableComponents {
  return useContext(NestableComponentsContext);
}

/** The {@link DetailComponents} of the open project; none outside a {@link ComponentListProvider}. */
export function useDetailComponents(): DetailComponents {
  return useContext(DetailComponentsContext);
}

/** Whether `left` and `right` have the same openings and the same details with the same in them. */
function sameDetails(left: DetailComponents, right: DetailComponents): boolean {
  return (
    left.openings.size === right.openings.size &&
    [...left.openings].every((id) => right.openings.has(id)) &&
    left.parts.size === right.parts.size &&
    [...left.parts].every(([id, { hostId, subblocks }]) => {
      const other = right.parts.get(id);
      return other?.hostId === hostId && other.subblocks.join() === subblocks.join();
    })
  );
}

/** The {@link DetailComponents} among `listed`. */
function detailsAmong(listed: readonly ComponentEntry[]): DetailComponents {
  const openings = listed.filter(({ objectType }) => ["window", "door"].includes(objectType));
  return {
    openings: new Set(openings.map(({ id }) => id)),
    parts: new Map(
      listed.flatMap(({ id, objectType, hostId }) =>
        objectType === "part" && hostId != null
          ? [
              [
                id,
                {
                  hostId,
                  subblocks: listed.filter((other) => other.hostId === id).map((other) => other.id),
                },
              ] as const,
            ]
          : [],
      ),
    ),
  };
}

/** The {@link NestableComponents} among `listed`. */
function nestableAmong(listed: readonly ComponentEntry[]): NestableComponents {
  return new Map(
    listed.flatMap(({ id, objectType, hostId }) =>
      isUndrawnKind(objectType) ? [[id, { kind: objectType, hostId: hostId ?? null }]] : [],
    ),
  );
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
  const meshes = [
    ...project.allStoreysScene.meshes,
    ...project.scenes.flatMap((scene) => scene.meshes),
  ];
  const drawn = new Set(
    [
      ...meshes,
      // The promoted details are drawn with their opening (#646).
      ...meshes.flatMap((mesh) => mesh.parts ?? []),
      ...project.scenes.flatMap((scene) => [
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
  return new Map(
    undrawn.filter(({ id }) => allowed.has(id)).map(({ id, storeyId }) => [id, storeyId ?? null]),
  );
}

/** Whether `left` and `right` have the same components on the same Storeys. */
function sameComponents(left: UndrawnComponents, right: UndrawnComponents): boolean {
  return (
    left.size === right.size &&
    [...left].every(([id, storeyId]) => right.has(id) && right.get(id) === storeyId)
  );
}

/** Whether `left` and `right` have the same components of the same kinds in the same hosts. */
function sameNestable(left: NestableComponents, right: NestableComponents): boolean {
  return (
    left.size === right.size &&
    [...left].every(([id, { kind, hostId }]) => {
      const other = right.get(id);
      return other?.kind === kind && other.hostId === hostId;
    })
  );
}
