import { useCallback, useSyncExternalStore } from "react";

import type { AiChatLine, AiOpenSet, AiPreview, BackendClient } from "../backend/BackendClient";
import { useBackend, useMeshStore } from "../backend/BackendContext";
import { keysOfMeshes, keysOfPlans, type MeshHold, type MeshStore } from "../backend/MeshStore";
import { SUBJECTS, type Subject } from "../backend/Subjects";

/**
 * The open AI Change Set of the project (Approval Mode, #223) as the workspace shows it: the
 * chat lists its entries, the floor plans and the 3D view draw its preview. One per backend,
 * shared by every component that reads it; {@link AiOpenSetStore.reload} reads it anew, which
 * the chat does after every order and whenever a change may have touched it.
 */
interface AiOpenSetStore {
  current: AiOpenSet | null;
  /**
   * What the views draw of it: its preview once the mesh store has its meshes, until then the one
   * before (#622).
   */
  preview: AiPreview | null;
  /** Keeps the meshes of {@link preview} in the mesh store. */
  hold: MeshHold | null;
  readonly listeners: Set<() => void>;
  /** The number of the last reload, so that an older answer does not win. */
  loading: number;
  /** How many reloads the backend has not answered yet. */
  asking: number;
}

const stores = new WeakMap<BackendClient, AiOpenSetStore>();

function storeOf(backend: BackendClient): AiOpenSetStore {
  let store = stores.get(backend);
  if (store === undefined) {
    store = {
      current: null,
      preview: null,
      hold: null,
      listeners: new Set(),
      loading: 0,
      asking: 0,
    };
    stores.set(backend, store);
  }
  return store;
}

/**
 * Reads the open set of `backend` anew and tells every reader; its preview once `meshStore` has
 * the meshes, none if they cannot be had.
 */
async function reload(backend: BackendClient, meshStore: MeshStore): Promise<void> {
  const store = storeOf(backend);
  const loading = ++store.loading;
  const newest = () => loading === store.loading;
  const show = (preview: AiPreview | null, hold: MeshHold | null) => {
    store.hold?.release();
    store.hold = hold;
    store.preview = preview;
    store.listeners.forEach((listener) => listener());
  };
  store.asking += 1;
  const openSet = await backend.aiOpenSet().finally(() => {
    store.asking -= 1;
  });
  if (!newest()) {
    return;
  }
  store.current = openSet;
  if (openSet === null) {
    show(null, null);
    return;
  }
  store.listeners.forEach((listener) => listener());
  const { scenes, viewScenes = [], allStoreysScene } = openSet.preview;
  const plans = [...scenes, ...viewScenes.map(({ scene }) => scene)];
  const keys = [
    ...keysOfMeshes(allStoreysScene.meshes, ...plans.map(({ meshes }) => meshes)),
    ...keysOfPlans(...plans.map(({ planKeys }) => planKeys)),
  ];
  const hold = await meshStore.load(keys, newest);
  if (newest()) {
    show(hold === null ? null : openSet.preview, hold);
  } else {
    hold?.release();
  }
}

/** The open AI Change Set and a way to read it anew. */
export interface AiOpenSetState {
  /** `null` without one. */
  readonly openSet: AiOpenSet | null;
  /**
   * What a change can touch of it: nothing as long as there surely is none, since only an order
   * opens one. A state that does not say what changed always counts.
   */
  readonly touchedBy: () => readonly Subject[];
  /** Reads it anew from the backend. */
  reload(): void;
}

/** What only changes with a state that does not say what changed. */
const ONLY_UNKNOWN: readonly Subject[] = ["repository"];

/** The open AI Change Set of the backend's project, as last read (see {@link AiOpenSetState}). */
export function useAiOpenSet(): AiOpenSetState {
  const backend = useBackend();
  const store = storeOf(backend);
  const openSet = useSyncExternalStore(useSubscribe(store), () => store.current);
  const meshStore = useMeshStore();
  const read = useCallback(() => void reload(backend, meshStore), [backend, meshStore]);
  const touchedBy = useCallback(
    () => (store.current !== null || store.asking > 0 ? SUBJECTS : ONLY_UNKNOWN),
    [store],
  );
  return { openSet, touchedBy, reload: read };
}

/** The preview of the open AI Change Set for the views, with all its meshes; `null` without one. */
export function useAiPreview(): AiPreview | null {
  const store = storeOf(useBackend());
  return useSyncExternalStore(useSubscribe(store), () => store.preview);
}

/** How a component listens to `store`, the same function as long as the store is the same. */
function useSubscribe(store: AiOpenSetStore): (listener: () => void) => () => void {
  return useCallback(
    (listener: () => void) => {
      store.listeners.add(listener);
      return () => void store.listeners.delete(listener);
    },
    [store],
  );
}

/**
 * What the chat says when the open AI Change Set went from `before` to `after` through a
 * change of the user (User Story 33): a line per entry of the same order that was open and is
 * blocked now, or, when the set is gone, that it lapsed. Nothing for a set of another order.
 */
export function lapsedLines(before: AiOpenSet, after: AiOpenSet | null): AiChatLine[] {
  if (after === null) {
    return [
      {
        kind: "system",
        ok: false,
        text: "Die Vorschläge der KI sind verfallen: nach deiner Änderung ist keiner mehr gültig.",
      },
    ];
  }
  if (after.order !== before.order) {
    return [];
  }
  return after.entries
    .filter(
      (entry) =>
        entry.status === "blocked" &&
        before.entries.some((old) => old.number === entry.number && old.status === "open"),
    )
    .map((entry) => ({
      kind: "system",
      ok: false,
      text: `Eintrag ${entry.number} „${entry.title}“ ist nach deiner Änderung ungültig: ${entry.message ?? ""}`,
    }));
}
