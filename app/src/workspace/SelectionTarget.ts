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
   * Makes `entityIds` the selection of the view, adds them to it or takes them out of it
   * (see {@link Selection.select}).
   */
  readonly select: (entityIds: readonly string[], how: SelectionUpdate) => void;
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
 * while the calling view is mounted; its latest `select` counts.
 */
export function useSelectionTarget(
  targets: SelectionTargets,
  storeyId: string | null,
  selection: Selection,
): void {
  const latest = useRef(selection);
  useLayoutEffect(() => {
    latest.current = selection;
  });
  useEffect(
    () => targets.offer({ storeyId, select: (ids, how) => latest.current.select(ids, how) }),
    [targets, storeyId],
  );
}

/** The selection of the view shown, anew when the view changes. */
export function useCurrentSelectionTarget(targets: SelectionTargets): SelectionTarget | null {
  return useSyncExternalStore(targets.subscribe, targets.current);
}
