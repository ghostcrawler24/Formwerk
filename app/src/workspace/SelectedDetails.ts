import { useMemo } from "react";

import type { SceneOpening } from "../backend/BackendClient";
import type { DetailComponents } from "./ComponentListSource";
import type { Selection } from "./Selection";

/**
 * `ids` without the promoted details (`part`) whose window or door, or whose wall, is among them:
 * what happens to a host happens to all that sits in it, so the core leaves them out as well
 * (`listed_components`). The wall of an opening comes from `openings`, those of the view. `ids`
 * itself if that leaves out none.
 */
export function withoutHostedDetails(
  ids: ReadonlySet<string>,
  details: DetailComponents | undefined,
  openings: readonly SceneOpening[] = [],
): ReadonlySet<string> {
  const isHosted = (id: string) => {
    const opening = details?.parts.get(id)?.hostId;
    if (opening === undefined) {
      return false;
    }
    const wall = openings.find(({ entityId }) => entityId === opening)?.hostId;
    return ids.has(opening) || (wall !== undefined && ids.has(wall));
  };
  const kept = [...ids].filter((id) => !isHosted(id));
  return kept.length === ids.size ? ids : new Set(kept);
}

/** `selection` with the IDs of {@link withoutHostedDetails}, the same as long as they are. */
export function useSelectionOfHosts(
  selection: Selection,
  details: DetailComponents | undefined,
  openings: readonly SceneOpening[] | undefined,
): Selection {
  const ids = useMemo(
    () => withoutHostedDetails(selection.ids, details, openings),
    [selection.ids, details, openings],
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
