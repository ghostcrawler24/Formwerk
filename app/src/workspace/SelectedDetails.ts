import { useMemo } from "react";

import type { SceneOpening } from "../backend/BackendClient";
import type { DetailComponents, NestableComponents } from "./ComponentListSource";
import type { Selection } from "./Selection";

/** What says in which component another one sits, as far as it is known. */
export interface KnownHosts {
  /** The promoted details (`part`), each in its window or door. */
  readonly details?: DetailComponents;
  /** The Freiformen and Objekte, which sit in any component or in none. */
  readonly nestable?: NestableComponents;
  /** The windows and doors of the view, each in its wall. */
  readonly openings?: readonly SceneOpening[];
}

/**
 * `ids` without the promoted details, Freiformen and Objekte with a host among them, at any
 * distance above them: what happens to a host happens to all that sits in it, so the core leaves
 * them out as well (`listed_components`). A window or door selected with its wall stays. `ids`
 * itself if that leaves out none.
 */
export function withoutHosted(
  ids: ReadonlySet<string>,
  { details, nestable, openings = [] }: KnownHosts,
): ReadonlySet<string> {
  const hostOf = (id: string) =>
    details?.parts.get(id)?.hostId ??
    nestable?.get(id)?.hostId ??
    openings.find(({ entityId }) => entityId === id)?.hostId;
  const isHosted = (id: string) => {
    if (details?.parts.has(id) !== true && nestable?.has(id) !== true) {
      return false;
    }
    // Each host once, as hosts in a circle, an error of the project, would never end.
    const above = new Set([id]);
    for (let host = hostOf(id); host !== undefined && !above.has(host); host = hostOf(host)) {
      if (ids.has(host)) {
        return true;
      }
      above.add(host);
    }
    return false;
  };
  const kept = [...ids].filter((id) => !isHosted(id));
  return kept.length === ids.size ? ids : new Set(kept);
}

/** `selection` with the IDs of {@link withoutHosted}, the same as long as they are. */
export function useSelectionOfHosts(
  selection: Selection,
  { details, nestable, openings }: KnownHosts,
): Selection {
  const ids = useMemo(
    () => withoutHosted(selection.ids, { details, nestable, openings }),
    [selection.ids, details, nestable, openings],
  );
  return ids === selection.ids ? selection : { ...selection, ids };
}

/**
 * The window or door of the promoted detail that alone is selected in `ids`, `null` for any other
 * selection: in a floor plan, which draws an opening as a whole, a click on it means the detail.
 */
export function hostOfSelectedDetail(
  ids: ReadonlySet<string>,
  details: DetailComponents | undefined,
): string | null {
  const [id] = ids;
  return ids.size === 1 && id !== undefined ? (details?.parts.get(id)?.hostId ?? null) : null;
}
