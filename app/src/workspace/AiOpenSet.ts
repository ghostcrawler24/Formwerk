import { useCallback, useSyncExternalStore } from "react";

import type { AiChatLine, AiOpenSet, AiPreview, BackendClient } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/**
 * The open AI Change Set of the project (Approval Mode, #223) as the workspace shows it: the
 * chat lists its entries, the floor plans and the 3D view draw its preview. One per backend,
 * shared by every component that reads it; {@link AiOpenSetStore.reload} reads it anew, which
 * the chat does after every order and every new state of the project.
 */
interface AiOpenSetStore {
  current: AiOpenSet | null;
  readonly listeners: Set<() => void>;
  /** The number of the last reload, so that an older answer does not win. */
  loading: number;
}

const stores = new WeakMap<BackendClient, AiOpenSetStore>();

function storeOf(backend: BackendClient): AiOpenSetStore {
  let store = stores.get(backend);
  if (store === undefined) {
    store = { current: null, listeners: new Set(), loading: 0 };
    stores.set(backend, store);
  }
  return store;
}

/** Reads the open set of `backend` anew and tells every reader. */
function reload(backend: BackendClient): void {
  const store = storeOf(backend);
  const loading = ++store.loading;
  void backend.aiOpenSet().then((openSet) => {
    if (loading === store.loading) {
      store.current = openSet;
      store.listeners.forEach((listener) => listener());
    }
  });
}

/** The open AI Change Set and a way to read it anew. */
export interface AiOpenSetState {
  /** `null` without one. */
  readonly openSet: AiOpenSet | null;
  /** Reads it anew from the backend. */
  reload(): void;
}

/** The open AI Change Set of the backend's project, as last read (see {@link AiOpenSetState}). */
export function useAiOpenSet(): AiOpenSetState {
  const backend = useBackend();
  const store = storeOf(backend);
  const subscribe = useCallback(
    (listener: () => void) => {
      store.listeners.add(listener);
      return () => void store.listeners.delete(listener);
    },
    [store],
  );
  const openSet = useSyncExternalStore(subscribe, () => store.current);
  const read = useCallback(() => reload(backend), [backend]);
  return { openSet, reload: read };
}

/** The preview of the open AI Change Set for the views; `null` without one. */
export function useAiPreview(): AiPreview | null {
  return useAiOpenSet().openSet?.preview ?? null;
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
