import { useState } from "react";

import type { ProjectPoint, ViewportHotspot, ViewportPointer } from "../viewport";

/** An action of the Pet Palette; each kind of change on a selected component has one. */
export type PaletteActionId = "move" | "offset-edge" | "corner";

/** An action of the Pet Palette as it shows it. */
export interface PaletteAction {
  readonly id: PaletteActionId;
  /** The name on its entry, e.g. „Verschieben“. */
  readonly label: string;
}

/**
 * The actions the Pet Palette offers on each kind of hotspot of a selected component, in
 * the order it shows them: on an end point of a wall's axis „Ecke verschieben“, on a long
 * edge „Kante versetzen“, on its body „Verschieben“. A new action of the palette gets its
 * entry here and its start in the tools (see `useTools`).
 */
export const PALETTE_ACTIONS: {
  readonly [Kind in ViewportHotspot["kind"]]: readonly PaletteAction[];
} = {
  endpoint: [{ id: "corner", label: "Ecke verschieben" }],
  edge: [{ id: "offset-edge", label: "Kante versetzen" }],
  body: [{ id: "move", label: "Verschieben" }],
};

/** An entry of the Pet Palette: an action on the hotspot it belongs to. */
export interface PaletteEntry extends PaletteAction {
  readonly hotspot: ViewportHotspot;
}

/**
 * The entries of the Pet Palette for a click on `hotspots` (as the viewport reports them,
 * the most specific first) with the selection `selection`: the actions of every hotspot of
 * a selected component, in the order of the hotspots, each action once, at its first
 * hotspot. None if the click hits no selected component or none with an action, and none if
 * it hits the body of a component not selected but no selected body: end points and long
 * edges of a selected wall reach a few pixels beyond its body, but there the body of another
 * component, e.g. at an L corner, is a click to select that one. Where the bodies of both
 * overlap, the selected one wins.
 */
export function paletteEntries(
  hotspots: readonly ViewportHotspot[],
  selection: ReadonlySet<string>,
): PaletteEntry[] {
  const bodies = hotspots.filter((hotspot) => hotspot.kind === "body");
  if (bodies.length > 0 && !bodies.some((body) => selection.has(body.entityId))) {
    return [];
  }
  const entries: PaletteEntry[] = [];
  for (const hotspot of hotspots) {
    if (!selection.has(hotspot.entityId)) {
      continue;
    }
    for (const action of PALETTE_ACTIONS[hotspot.kind]) {
      if (!entries.some((entry) => entry.id === action.id)) {
        entries.push({ ...action, hotspot });
      }
    }
  }
  return entries;
}

/** The open Pet Palette: where it was opened and what it offers. */
export interface OpenPalette {
  /** The clicked point in project coordinates, to the full precision of the pointer. */
  readonly point: ProjectPoint;
  /** Where it stands, at the click: in px from the top left corner of the viewport. */
  readonly offset: { readonly x: number; readonly y: number };
  /** Its entries; the first is preselected. */
  readonly entries: readonly PaletteEntry[];
}

/** The Pet Palette of one view, as {@link usePetPalette} keeps it. */
export interface PetPalette {
  /** The open palette; `null` while it is closed. */
  readonly open: OpenPalette | null;
  /**
   * Opens the palette at the click `pointer` with the entries for `hotspots` and the
   * selection `selection` (see {@link paletteEntries}). Whether it opened: without entries it
   * stays closed.
   */
  readonly openAt: (
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
    selection: ReadonlySet<string>,
  ) => boolean;
  /** Closes the palette. Whether it was open. */
  readonly close: () => boolean;
}

/**
 * The Pet Palette of a view, outside the viewport: like in ArchiCAD, a click on a selected
 * component offers at the pointer the actions possible at the hotspot it hits. Which entry
 * starts what, and when the palette closes, is up to the tools of the view (see `useTools`).
 */
export function usePetPalette(): PetPalette {
  const [open, setOpen] = useState<OpenPalette | null>(null);
  return {
    open,
    openAt: (pointer, hotspots, selection) => {
      const entries = paletteEntries(hotspots, selection);
      if (entries.length === 0) {
        return false;
      }
      setOpen({ point: pointer.point, offset: pointer.offset, entries });
      return true;
    },
    close: () => {
      setOpen(null);
      return open !== null;
    },
  };
}
