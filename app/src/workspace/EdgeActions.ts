/*
 * The Edit Actions at an edge of a selected slab that change the edge itself (#311), „Umriss
 * bearbeiten“ of the kernel with one operation each, on the outline and on every cut-out
 * alike: „Kante versetzen“ and „Alle Kanten versetzen“ take the distance across the edge from
 * the click on it to the next click, like „Versetzen“ of the wall (`OffsetAction.ts`), and
 * „Kante krümmen“ bends the edge through the next click, like the wall's (`CurveAction.ts`).
 */

import { useMemo, useState } from "react";

import type { OutlineOperation, SceneSlab } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { arcOf, ringPolyline, signedArea, type Vertex } from "../plan/Polygon";
import { editedRing } from "../plan/SlabOutline";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { EditActionContext, EditActionDescription, HotspotClick } from "./EditActions";
import type { HotspotOf } from "./HotspotActions";
import { roundToMillimetres } from "./Millimetres";
import { usePointerField } from "./PointerField";
import { ringAt, useSlabPointAction, type SlabPointAction, type SlabPointRule } from "./SlabPointAction";
import { lengthWithSymbol, useUnits } from "./Units";

/**
 * The Edit Action „Kante versetzen“, at an edge of a selected slab: the edge goes across itself
 * as far as the next click lies from the click on it, its neighbours follow (see
 * {@link useSlabOffsetAction}).
 */
export const EDGE_OFFSET_ACTION: EditActionDescription = {
  id: "edge-offset",
  name: "Kante versetzen",
  icon: "offset",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["edge"],
  use: useEdgeOffsetAction,
};

/** „Kante versetzen“: the edge clicked goes `distance` across itself. */
const OFFSET_EDGE = (hotspot: HotspotOf<"edge">, distance: number): OutlineOperation => ({
  kind: "offsetEdge",
  edge: hotspot.edge,
  distance,
});

function useEdgeOffsetAction(context: EditActionContext): SlabPointAction {
  return useSlabOffsetAction(context, OFFSET_EDGE);
}

/**
 * The Edit Action „Alle Kanten versetzen“, at an edge of a selected slab: every edge of its ring
 * goes across itself as far as the next click lies from the click on the edge (see
 * {@link useSlabOffsetAction}).
 */
export const EDGE_OFFSET_ALL_ACTION: EditActionDescription = {
  id: "edge-offset-all",
  name: "Alle Kanten versetzen",
  icon: "offset-all",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["edge"],
  use: useEdgeOffsetAllAction,
};

/** „Alle Kanten versetzen“: the whole ring of the edge clicked goes `distance` across itself. */
const OFFSET_ALL = (_hotspot: HotspotOf<"edge">, distance: number): OutlineOperation => ({
  kind: "offsetAll",
  distance,
});

function useEdgeOffsetAllAction(context: EditActionContext): SlabPointAction {
  return useSlabOffsetAction(context, OFFSET_ALL);
}

/** „Kante krümmen“: the edge on the arc through its ends and the next click. */
const CURVE_RULE: SlabPointRule<"edge"> = {
  kind: "edge",
  origin: (hotspot) => hotspot.point,
  operation: (hotspot, through) => ({ kind: "curveEdge", edge: hotspot.edge, through }),
  hint: "Punkt klicken, durch den der Bogen gehen soll, Escape bricht ab.",
  typingHint: "Enter krümmt, Tab wechselt das Feld, Escape schließt das Feld.",
};

/**
 * The Edit Action „Kante krümmen“, at an edge of a selected slab: the edge becomes the arc
 * through its ends and the next click, measured from the click on the edge; a click on the
 * chord makes it straight again (see `useSlabPointAction`).
 */
export const EDGE_CURVE_ACTION: EditActionDescription = {
  id: "edge-curve",
  name: "Kante krümmen",
  icon: "curve",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["edge"],
  use: useEdgeCurveAction,
};

function useEdgeCurveAction(context: EditActionContext): SlabPointAction {
  return useSlabPointAction(context, CURVE_RULE);
}

/** An offset being placed: from the click on an edge of a ring of a slab. */
interface Offset {
  readonly hotspot: HotspotOf<"edge">;
  readonly slab: SceneSlab;
  readonly ring: Vertex[];
  /** The click on the edge, where the distance is measured from. */
  readonly reference: ProjectPoint;
  /** How far a point lies across the edge, away from the area of the ring. */
  readonly outwards: (point: ProjectPoint) => number;
  /** The unit vector across the edge at the reference point, away from the area of the ring. */
  readonly normal: ProjectPoint;
}

/**
 * An Edit Action that offsets the edge clicked or its whole ring, like „Versetzen“ of the wall:
 * started from a click on an edge of a selected slab, the next click, set by the drawing aid
 * among `walls`, gives the distance as far as it lies across the edge from that click (radially
 * for an arc), positive away from the area of the ring, to the millimetre. The preview shows the
 * ring as the kernel would make it (see `editedRing`), with the line across the edge to the
 * pointer and the distance in the Live-Anzeige; typing a length opens the Eingabefeld am Zeiger,
 * whose Enter offsets like a click. The click sends „Umriss bearbeiten“ with `operation`; a
 * distance of 0, Escape and any other cancel change nothing. Afterwards the action is off and
 * the selection stays; the answer goes to `handleChange`, which shows the kernel's message of a
 * refused offset.
 */
function useSlabOffsetAction(
  { walls, slabs = [], aids, handleChange }: EditActionContext,
  operation: (hotspot: HotspotOf<"edge">, distance: number) => OutlineOperation,
): SlabPointAction {
  const backend = useBackend();
  const units = useUnits();
  const [offset, setOffset] = useState<Offset | null>(null);
  // The pointer, moved onto the line across the edge through the reference point.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = offset !== null;

  const cancel = () => {
    setOffset(null);
    setPointer(null);
    setAidPreview([]);
    typing.close();
    return active;
  };

  /** Ends the offset at `target`; one of 0 changes nothing. */
  const finish = (from: Offset, target: ProjectPoint) => {
    cancel();
    const distance = distanceTo(from, target);
    if (distance === 0) {
      return;
    }
    void (async () => {
      handleChange(
        await backend.editSlabOutline({
          slabId: from.slab.entityId,
          ring: from.hotspot.ring,
          operation: operation(from.hotspot, distance),
        }),
      );
    })();
  };

  const typing = usePointerField({
    active,
    origin: offset?.reference ?? null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (offset !== null) {
        finish(offset, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (offset === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, aids });
    if (event.kind === "move") {
      setPointer(across(offset, aid.point.point));
      setAidPreview(aid.preview);
      return;
    }
    finish(offset, aid.point.point);
  };

  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const distance = offset === null || target === null ? null : distanceTo(offset, target);
  const preview = useMemo((): readonly PreviewShape[] => {
    if (offset === null || target === null || distance === null) {
      return [];
    }
    const ring = editedRing(offset.ring, operation(offset.hotspot, distance));
    const shape: PreviewShape[] =
      ring === null ? [] : [{ kind: "polygon", points: ringPolyline(ring).map(([x, y]) => ({ x, y })) }];
    return [{ kind: "line", start: offset.reference, end: target }, ...shape, ...targetPreview];
  }, [offset, target, distance, targetPreview, operation]);

  return {
    active,
    preview,
    hint: !active
      ? null
      : typing.field !== null
        ? "Enter versetzt, Tab wechselt das Feld, Escape schließt das Feld."
        : "Neue Lage klicken oder Abstand tippen, Escape bricht ab.",
    live: distance === null ? null : lengthWithSymbol(distance, units),
    field: typing.field,
    start: (from: HotspotClick | null) => {
      if (from?.hotspot.kind !== "edge") {
        return;
      }
      const hotspot = from.hotspot;
      const found = ringAt(slabs, hotspot);
      const started = found === null ? null : offsetFrom(hotspot, found.slab, found.ring);
      if (started !== null) {
        setOffset(started);
        setPointer(started.reference);
      }
    },
    onPointer,
    cancel,
  };
}

/**
 * The offset from the click `hotspot` on an edge of `ring` of `slab`: across a straight edge
 * along its normal, across an arc along its radius, away from the area of the ring; `null`
 * without the edge.
 */
function offsetFrom(hotspot: HotspotOf<"edge">, slab: SceneSlab, ring: Vertex[]): Offset | null {
  const start = ring[hotspot.edge];
  if (start === undefined) {
    return null;
  }
  const end = ring[(hotspot.edge + 1) % ring.length].point;
  // Away from the area is to the right of a ring running counter-clockwise.
  const outwardsOfLeft = signedArea(ring) < 0 ? 1 : -1;
  const reference = hotspot.point;
  const arc = arcOf(start.point, end, start.bulge);
  let left: (point: ProjectPoint) => number;
  let leftNormal: ProjectPoint;
  if (arc === null) {
    const [dx, dy] = [end[0] - start.point[0], end[1] - start.point[1]];
    const span = Math.hypot(dx, dy);
    leftNormal = { x: -dy / span, y: dx / span };
    left = (point) => (dx * (point.y - start.point[1]) - dy * (point.x - start.point[0])) / span;
  } else {
    // Left of an arc running counter-clockwise is towards its centre.
    const [cx, cy] = arc.centre;
    const turn = Math.sign(arc.sweep);
    const radial = Math.hypot(reference.x - cx, reference.y - cy);
    leftNormal = { x: (-turn * (reference.x - cx)) / radial, y: (-turn * (reference.y - cy)) / radial };
    left = (point) => -turn * (Math.hypot(point.x - cx, point.y - cy) - arc.radius);
  }
  return {
    hotspot,
    slab,
    ring,
    reference,
    outwards: (point) => outwardsOfLeft * left(point),
    normal: { x: outwardsOfLeft * leftNormal.x, y: outwardsOfLeft * leftNormal.y },
  };
}

/** How far `point` lies across the edge of `offset` from its reference point, to the millimetre. */
function distanceTo(offset: Offset, point: ProjectPoint): number {
  return roundToMillimetres(offset.outwards(point) - offset.outwards(offset.reference));
}

/** `point` moved onto the line across the edge of `offset` through its reference point. */
function across(offset: Offset, point: ProjectPoint): ProjectPoint {
  const distance = offset.outwards(point) - offset.outwards(offset.reference);
  return {
    x: offset.reference.x + offset.normal.x * distance,
    y: offset.reference.y + offset.normal.y * distance,
  };
}
