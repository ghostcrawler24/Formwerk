import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";

import type { Selection, SelectionUpdate } from "./Selection";

/**
 * The selection a component outside the views changes, e.g. the panel *Suchen & Auswählen*:
 * that of the view shown (only the active tab is mounted), with the Storey it shows.
 */
export interface SelectionTarget {
  /** The Storey of the floor plan; `null` for the tab 3D, which shows every Storey. */
  readonly storeyId: string | null;
  /**
   * The IDs the view has selected now; a panel reads them (e.g. the Bauteil-Liste, #224, and
   * *Auswahl übernehmen*) and gets a new target when they change. The same set as long as
   * the selection does not change.
   */
  readonly ids: ReadonlySet<string>;
  /**
   * Makes `entityIds` the selection of the view, adds them to it or takes them out of it
   * (see {@link Selection.select}).
   */
  readonly select: (entityIds: readonly string[], how: SelectionUpdate) => void;
  /**
   * Those of `entityIds` the view keeps a search to, before counting and selecting them: in a
   * floor plan those that touch its Markierungsbereich, in 3D those it shows; all without one.
   */
  readonly within: (entityIds: readonly string[]) => readonly string[];
  /**
   * Moves the view to the component `entityId` (#347), e.g. for a click on a row of the panel
   * *Prüfung*; missing where the view cannot, e.g. in 3D.
   */
  readonly reveal?: (entityId: string) => void;
}

/**
 * Where the view shown hands its selection to components outside the views: one per
 * workspace ({@link useSelectionTargets}); a view offers its selection with
 * {@link useSelectionTarget}, a panel reads it with {@link useCurrentSelectionTarget}.
 */
export class SelectionTargets {
  #target: SelectionTarget | null = null;
  readonly #listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** The selection of the view shown; `null` without one, e.g. with every tab closed. */
  readonly current = (): SelectionTarget | null => this.#target;

  /** Offers `target` until the returned function takes it back. */
  offer(target: SelectionTarget): () => void {
    this.#set(target);
    return () => {
      if (this.#target === target) {
        this.#set(null);
      }
    };
  }

  #set(target: SelectionTarget | null): void {
    this.#target = target;
    for (const listener of this.#listeners) {
      listener();
    }
  }
}

/** The {@link SelectionTargets} of a workspace, the same while it lives. */
export function useSelectionTargets(): SelectionTargets {
  const [targets] = useState(() => new SelectionTargets());
  return targets;
}

/**
 * Offers `selection` of the view on the Storey `storeyId` (`null` for 3D) to `targets`
 * while the calling view is mounted, keeping searches to `within` (all without it); the
 * latest `select` and `within` count. A change of the selected IDs offers a new target, so
 * that a panel reading {@link SelectionTarget.ids} follows it.
 */
export function useSelectionTarget(
  targets: SelectionTargets,
  storeyId: string | null,
  selection: Selection,
  within: (entityIds: readonly string[]) => readonly string[] = (entityIds) => entityIds,
  reveal?: (entityId: string) => void,
): void {
  const ids = selection.ids;
  const canReveal = reveal !== undefined;
  const latest = useRef({ selection, within, reveal });
  useLayoutEffect(() => {
    latest.current = { selection, within, reveal };
  });
  useEffect(
    () =>
      targets.offer({
        storeyId,
        ids,
        select: (ids, how) => latest.current.selection.select(ids, how),
        within: (ids) => latest.current.within(ids),
        reveal: canReveal ? (id) => latest.current.reveal?.(id) : undefined,
      }),
    [targets, storeyId, ids, canReveal],
  );
}

/** The selection of the view shown, anew when the view changes. */
export function useCurrentSelectionTarget(targets: SelectionTargets): SelectionTarget | null {
  return useSyncExternalStore(targets.subscribe, targets.current);
}
