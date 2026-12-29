/*
 * The Edit Actions „Polygon addieren“ and „Polygon abziehen“ of a selected slab (#310),
 * „Umriss bearbeiten“ of the kernel with the operations `addPolygon` and `subtractPolygon`:
 * the user draws a polygon with the methods of the tool *Decke* (Polygon, Rechteck, Gedrehtes
 * Rechteck, Kreis; see `useSlabDrawing` in `SlabDrawing.ts`, which the tool shares), and the
 * kernel unites it with the ring or takes it from it, arcs included. They start at a point or an edge of a ring (that ring) and
 * at the body of the slab (its outline). The method is the one of the tool, set in its infobox;
 * the palette „Segment“ is the tool's, so an arc comes with „Kreis“.
 */

import { useState } from "react";

import type { OutlineRing } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Vertex } from "../plan/Polygon";
import { useSlabDrawing } from "./SlabDrawing";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import type { PointerField } from "./PointerField";

/** Why the actions are refused beyond a slab. */
export const ONLY_SLAB = "Nur an einer Decke.";

/** How the two actions differ. */
interface PolygonRule {
  readonly kind: "addPolygon" | "subtractPolygon";
  /** The start of the hint, e.g. „Polygon addieren“. */
  readonly name: string;
}

const ADD_RULE: PolygonRule = { kind: "addPolygon", name: "Polygon addieren" };
const SUBTRACT_RULE: PolygonRule = { kind: "subtractPolygon", name: "Polygon abziehen" };

/** The Edit Action „Polygon addieren“: the polygon is united with the ring. */
export const POLYGON_ADD_ACTION: EditActionDescription = {
  id: "polygon-add",
  name: "Polygon addieren",
  icon: "polygon-add",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["body", "vertex", "edge"],
  refusal: (_selection, _walls, place) => refusalAt(place),
  use: (context) => usePolygonAction(context, ADD_RULE),
};

/** The Edit Action „Polygon abziehen“: the polygon is taken from the ring. */
export const POLYGON_SUBTRACT_ACTION: EditActionDescription = {
  id: "polygon-subtract",
  name: "Polygon abziehen",
  icon: "polygon-subtract",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["body", "vertex", "edge"],
  refusal: (_selection, _walls, place) => refusalAt(place),
  use: (context) => usePolygonAction(context, SUBTRACT_RULE),
};

/** Why the actions are not possible at `place`; `null` at the body or a ring of a slab. */
function refusalAt(place: Parameters<NonNullable<EditActionDescription["refusal"]>>[2]) {
  return place !== undefined &&
    place.hotspot.kind !== "endpoint" &&
    place.hotspot.kind !== "referenceLine" &&
    place.slabs.some((slab) => slab.entityId === place.hotspot.entityId)
    ? null
    : ONLY_SLAB;
}

/** What the action gives the tools of the floor plan. */
interface PolygonAction extends EditActionInstance {
  readonly live: string | null;
  readonly field: PointerField | null;
}

/**
 * „Polygon addieren/abziehen“ for one render: started from a click on the body, a point or an
 * edge of a selected slab, it draws a polygon with the method of the tool *Decke* and sends
 * „Umriss bearbeiten“ with it on the ring of the hotspot (the outline at the body) through
 * `BackendClient`; the answer goes to `handleChange`, which shows the kernel's message of a
 * refused edit, e.g. a polygon that would cut the slab in two. Escape cancels it.
 */
function usePolygonAction(
  { walls, aids, handleChange }: EditActionContext,
  rule: PolygonRule,
): PolygonAction {
  const backend = useBackend();
  // The slab and the ring it works on; `null` while it is off.
  const [target, setTarget] = useState<{ slabId: string; ring: OutlineRing } | null>(null);

  const send = (outline: Vertex[]) => {
    if (target === null) {
      return;
    }
    const { slabId, ring } = target;
    setTarget(null);
    void (async () => {
      handleChange(
        await backend.editSlabOutline({
          slabId,
          ring,
          operation: {
            kind: rule.kind,
            ring: outline.map(({ point, bulge }) => ({
              point: [point[0], point[1]] as [number, number],
              bulge,
            })),
          },
        }),
      );
    })();
  };

  const drawing = useSlabDrawing({
    walls,
    aids,
    active: target !== null,
    startValues: rule.name,
    handleChange,
    onFinished: send,
  });

  return {
    active: target !== null,
    preview: drawing.preview,
    hint: drawing.hint,
    live: drawing.live,
    field: drawing.field,
    start: (from: HotspotClick | null) => {
      const hotspot = from?.hotspot;
      if (hotspot === undefined) {
        return;
      }
      if (hotspot.kind === "body") {
        setTarget({ slabId: hotspot.entityId, ring: { kind: "outline" } });
      } else if (hotspot.kind === "vertex" || hotspot.kind === "edge") {
        setTarget({ slabId: hotspot.entityId, ring: hotspot.ring });
      }
    },
    onPointer: drawing.onPointer,
    cancel: () => {
      drawing.cancel();
      const was = target !== null;
      setTarget(null);
      return was;
    },
  };
}
