/*
 * What the Edit Actions on the points and edges of a slab share (#309): the ring a hotspot of
 * the Pet Palette lies on, and the hook of an action that sets one point with the next click,
 * „Punkt verschieben“ and „Punkt einfügen“. They send „Umriss bearbeiten“ with the operation
 * as data (`BackendClient.editSlabOutline`); further operations (#310, #311, #313) are further
 * actions on the same hotspots.
 */

import { useMemo, useState } from "react";

import type { OutlineOperation, OutlineRing, SceneSlab } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { ringPolyline, type Vertex } from "../plan/Polygon";
import { editedRing } from "../plan/SlabOutline";
import type { PreviewShape, ProjectPoint, ViewportHotspot, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { EditActionContext, EditActionInstance, HotspotClick } from "./EditActions";
import type { HotspotOf } from "./HotspotActions";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/** A hotspot on a ring of a slab: one of its points or one of its edges. */
export type RingHotspot = HotspotOf<"vertex"> | HotspotOf<"edge">;

/** The ring `ring` of `slab`, as the plan math takes it; `null` if the slab lacks it. */
export function ringOf(slab: SceneSlab, ring: OutlineRing): Vertex[] | null {
  const points = ring.kind === "outline" ? slab.outline : slab.cutouts?.[ring.index];
  return points?.map(({ point, bulge }) => ({ point, bulge })) ?? null;
}

/** The ring of `slabs` the hotspot `hotspot` lies on, with its slab; `null` for none. */
export function ringAt(
  slabs: readonly SceneSlab[],
  hotspot: ViewportHotspot,
): { slab: SceneSlab; ring: Vertex[] } | null {
  if (hotspot.kind !== "vertex" && hotspot.kind !== "edge") {
    return null;
  }
  const slab = slabs.find((candidate) => candidate.entityId === hotspot.entityId);
  const ring = slab === undefined ? null : ringOf(slab, hotspot.ring);
  return slab === undefined || ring === null ? null : { slab, ring };
}

/** What an Edit Action that sets one point of a slab gives the tools of the floor plan. */
export interface SlabPointAction extends EditActionInstance {
  /** Whether it is on: from its start until the point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while it is on: the ring with the point at the pointer, a closed outline,
   * with the shapes of the drawing aid at the pointer (snap marker, length and angle).
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step; `null` while it is off. */
  readonly hint: string | null;
  /** While it is on, length and angle from where it started to the pointer; `null` otherwise. */
  readonly live: string | null;
  /** While it is on and a length is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
}

/** How one action that sets a point differs from the other. */
export interface SlabPointRule<Kind extends "vertex" | "edge"> {
  /** The kind of hotspot it starts at. */
  readonly kind: Kind;
  /** Where the drawing aid measures from: the point itself, or the click on the edge. */
  readonly origin: (hotspot: HotspotOf<Kind>) => ProjectPoint;
  /** The operation that sets the point to `to`. */
  readonly operation: (hotspot: HotspotOf<Kind>, to: [number, number]) => OutlineOperation;
  /** The hint while the point is to be clicked, e.g. „Neue Lage des Punkts klicken, …“. */
  readonly hint: string;
  /** The hint while the Eingabefeld am Zeiger is open. */
  readonly typingHint: string;
}

/**
 * An Edit Action that sets one point of a ring of a slab with the next click, like „Ecke
 * verschieben“ of the wall: started from a click on its hotspot (see `rule.kind`), the point
 * follows the pointer, set by the drawing aid among `walls` from `rule.origin` with length and
 * angle there and in the Live-Anzeige, and the preview shows the ring with it, as the kernel
 * would make it (see `editedRing`); typing a length opens the Eingabefeld am Zeiger, whose
 * Enter sets the point like a click. The click sends „Umriss bearbeiten“ with
 * `rule.operation` through `BackendClient`; one on the origin itself changes nothing. Escape
 * and any other cancel change nothing. Afterwards the action is off and the selection stays;
 * the answer goes to `handleChange`, which shows the kernel's message of a refused edit.
 */
export function useSlabPointAction<Kind extends "vertex" | "edge">(
  { walls, slabs = [], aids, handleChange }: EditActionContext,
  rule: SlabPointRule<Kind>,
): SlabPointAction {
  const backend = useBackend();
  const units = useUnits();
  // The hotspot it started at and the ring there; `null` while it is off.
  const [started, setStarted] = useState<{
    hotspot: HotspotOf<Kind>;
    slab: SceneSlab;
    ring: Vertex[];
  } | null>(null);
  // The point the pointer sets, and the shapes of the drawing aid there.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = started !== null;
  const origin = started === null ? null : rule.origin(started.hotspot);

  const cancel = () => {
    setStarted(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    return active;
  };

  /** Sets the point at `to`; one on the origin itself changes nothing. */
  const finish = (to: ProjectPoint) => {
    if (started === null || origin === null) {
      return;
    }
    const { hotspot, slab } = started;
    cancel();
    if (to.x === origin.x && to.y === origin.y) {
      return;
    }
    void (async () => {
      handleChange(
        await backend.editSlabOutline({
          slabId: slab.entityId,
          ring: (hotspot as RingHotspot).ring,
          operation: rule.operation(hotspot, [to.x, to.y]),
        }),
      );
    })();
  };

  const typing = usePointerField({
    active,
    origin,
    pointer,
    walls,
    aids,
    onEnter: (typed) => finish(typed.point.point),
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (origin === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin, aids, units });
    if (event.kind === "move") {
      setPointer(aid.point.point);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    finish(aid.point.point);
  };

  const at = typed?.point.point ?? pointer;
  const atPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (started === null || at === null) {
      return [];
    }
    const ring = editedRing(started.ring, rule.operation(started.hotspot, [at.x, at.y]));
    const shape: PreviewShape[] =
      ring === null
        ? []
        : [{ kind: "polygon", points: ringPolyline(ring).map(([x, y]) => ({ x, y })) }];
    return [...shape, ...atPreview];
  }, [started, at, atPreview, rule]);

  return {
    active,
    preview,
    hint: !active ? null : typing.field !== null ? rule.typingHint : rule.hint,
    live: active ? (typed?.live?.text ?? live) : null,
    field: typing.field,
    start: (from: HotspotClick | null) => {
      if (from === null || from.hotspot.kind !== rule.kind) {
        return;
      }
      const hotspot = from.hotspot as HotspotOf<Kind>;
      const found = ringAt(slabs, hotspot);
      if (found === null) {
        return;
      }
      setStarted({ hotspot, ...found });
      setPointer(rule.origin(hotspot));
    },
    onPointer,
    cancel,
  };
}
