import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";

import type { ProjectPoint, ViewportReveal } from "../viewport/ViewportTypes";
import type { Selection, SelectionUpdate } from "./Selection";

/**
 * The selection a component outside the views changes, e.g. the panel *Suchen & Auswählen*:
 * that of the view shown (only the active tab is mounted), with the Storey it shows.
 */
export interface SelectionTarget {
  /** The Storey of the floor plan; `null` for the tab 3D, which shows every Storey. */
  readonly storeyId: string | null;
  /** The Saved View whose floor plan it is, by which a search goes (#599, #593); else `null`. */
  readonly savedViewId: string | null;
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
  /** Selects what a change has just created (see {@link Selection.selectNew}). */
  readonly selectNew?: (entityIds: readonly string[]) => void;
  /**
   * Those of `entityIds` the view keeps a search to, before counting and selecting them: in a
   * floor plan those that touch its Markierungsbereich, in 3D those it shows; all without one.
   */
  readonly within: (entityIds: readonly string[]) => readonly string[];
  /**
   * Moves the view to the components `entityIds` (#347, #522), e.g. for a click on a row of
   * the panel *Prüfung*; missing where the view cannot.
   */
  readonly reveal?: (entityIds: readonly string[]) => void;
  /**
   * Selects the components and moves the view to them, on the floor plan of their Storey if
   * they lie on another one ({@link SelectionTargets.show}, Story 42).
   */
  readonly show: (entityIds: string | readonly string[]) => void;
}

/** How the workspace finds the Storey of a component and shows its floor plan (Story 42). */
export interface StoreySwitch {
  /** The Storey of the component `entityId`; `null` if the project has none. */
  readonly storeyOf: (entityId: string) => string | null;
  /** Shows the floor plan of the Storey `storeyId`, also a closed one. */
  readonly showFloorPlan: (storeyId: string) => void;
}

/**
 * Where the view shown hands its selection to components outside the views: one per
 * workspace ({@link useSelectionTargets}); a view offers its selection with
 * {@link useSelectionTarget}, a panel reads it with {@link useCurrentSelectionTarget}.
 */
export class SelectionTargets {
  #target: SelectionTarget | null = null;
  readonly #listeners = new Set<() => void>();
  #storeys: StoreySwitch | null = null;
  /** The components to select once the floor plan of their Storey is shown ({@link show}). */
  #pending: { readonly entityIds: readonly string[]; readonly storeyId: string } | null = null;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** The selection of the view shown; `null` without one, e.g. with every tab closed. */
  readonly current = (): SelectionTarget | null => this.#target;

  /** Lets the workspace switch the Storey for {@link show} until the returned function takes it back. */
  switchStoreysWith(storeys: StoreySwitch): () => void {
    this.#storeys = storeys;
    return () => {
      if (this.#storeys === storeys) {
        this.#storeys = null;
      }
    };
  }

  /**
   * Selects the components `entityIds` (one ID or a list) in the view shown and moves the view
   * to them, e.g. for a click on `#wall-001` in the chat with the AI, the Notizblock or an
   * issue (Story 42), or on an entry of the AI (#522). The floor plan shown stays if one of
   * them lies on its Storey; otherwise that of the Storey of the first is shown first. The tab
   * 3D shows every Storey.
   */
  show(entityIds: string | readonly string[]): void {
    const ids = typeof entityIds === "string" ? [entityIds] : entityIds;
    if (ids.length === 0) {
      return;
    }
    const target = this.#target;
    const storeyIds = ids.flatMap((id) => this.#storeys?.storeyOf(id) ?? []);
    if (
      target !== null &&
      (target.storeyId === null || storeyIds.length === 0 || storeyIds.includes(target.storeyId))
    ) {
      target.select(ids, "replace");
      target.reveal?.(ids);
      return;
    }
    if (storeyIds.length > 0 && this.#storeys !== null) {
      this.#pending = { entityIds: ids, storeyId: storeyIds[0] };
      this.#storeys.showFloorPlan(storeyIds[0]);
    }
  }

  /** Offers `target` until the returned function takes it back. */
  offer(target: SelectionTarget): () => void {
    this.#set(target);
    const pending = this.#pending;
    if (pending !== null && pending.storeyId === target.storeyId) {
      this.#pending = null;
      target.select(pending.entityIds, "replace");
      target.reveal?.(pending.entityIds);
    }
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
 * latest `select` and `within` count. `savedViewId` is the Saved View the view shows, if one. A change of the selected IDs offers a new target, so
 * that a panel reading {@link SelectionTarget.ids} follows it.
 */
export function useSelectionTarget(
  targets: SelectionTargets,
  storeyId: string | null,
  selection: Selection,
  within: (entityIds: readonly string[]) => readonly string[] = (entityIds) => entityIds,
  reveal?: (entityIds: readonly string[]) => void,
  savedViewId: string | null = null,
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
        savedViewId,
        ids,
        select: (ids, how) => latest.current.selection.select(ids, how),
        selectNew: (ids) => latest.current.selection.selectNew(ids),
        within: (ids) => latest.current.within(ids),
        reveal: canReveal ? (ids) => latest.current.reveal?.(ids) : undefined,
        show: (ids) => targets.show(ids),
      }),
    [targets, storeyId, savedViewId, ids, canReveal],
  );
}

/**
 * What a view hands to its viewport to bring components into view, and the function that
 * asks for it, the `reveal` of {@link useSelectionTarget}. A floor plan says with `placeOf`
 * where a component lies.
 */
export function useReveal(
  placeOf: (entityId: string) => ProjectPoint | null = () => null,
): [ViewportReveal | null, (entityIds: readonly string[]) => void] {
  const [request, setRequest] = useState<ViewportReveal | null>(null);
  const reveal = (entityIds: readonly string[]) =>
    setRequest((last) => ({
      entityIds,
      places: entityIds.flatMap((id) => placeOf(id) ?? []),
      signal: (last?.signal ?? 0) + 1,
    }));
  return [request, reveal];
}

/** The selection of the view shown, anew when the view changes. */
export function useCurrentSelectionTarget(targets: SelectionTargets): SelectionTarget | null {
  return useSyncExternalStore(targets.subscribe, targets.current);
}
