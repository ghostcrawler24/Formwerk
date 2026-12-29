/*
 * The Edit Action „Kantenwinkel setzen“ at an edge of a selected slab (#313), „Umriss
 * bearbeiten“ of the kernel with the operation `setEdgeAngle`, on the outline and on every
 * cut-out alike: like „Erhöhen“ (`RaiseAction.ts`) it opens the one field „Winkel“ at the
 * pointer, with the angle the edge has, and Enter sets the angle typed.
 */

import { useState } from "react";

import type { OutlineRing, SceneSlab } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ViewportPointer } from "../viewport";
import type { EditActionContext, EditActionDescription, EditActionInstance, HotspotClick } from "./EditActions";
import type { HotspotOf } from "./HotspotActions";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { ringAt } from "./SlabPointAction";
import { parseNumber } from "./Units";

/** Why „Kantenwinkel setzen“ is refused at an arc. */
export const STRAIGHT_EDGES_ONLY = "Nur eine gerade Kante hat einen Kantenwinkel.";

/**
 * The Edit Action „Kantenwinkel setzen“, at an edge of a selected slab: the face of the edge
 * leans by the angle typed (see {@link useEdgeAngleAction}). Refused, greyed out with the reason,
 * at an arc.
 */
export const EDGE_ANGLE_ACTION: EditActionDescription = {
  id: "edge-angle",
  name: "Kantenwinkel setzen",
  icon: "edge-angle",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["edge"],
  refusal: (_selection, _walls, place) => {
    const found = place === undefined ? null : ringAt(place.slabs, place.hotspot);
    const edge = place?.hotspot.kind === "edge" ? place.hotspot.edge : null;
    return found !== null && edge !== null && (found.ring[edge]?.bulge ?? 0) !== 0
      ? STRAIGHT_EDGES_ONLY
      : null;
  },
  use: useEdgeAngleAction,
};

/** What „Kantenwinkel setzen“ gives the tools of the floor plan. */
export interface EdgeAngleAction extends EditActionInstance {
  /** Whether it is on: from its start until Enter or a cancel. */
  readonly active: boolean;
  /** Nothing: the plan shows the edge as it is. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says while it is on; `null` otherwise. */
  readonly hint: string | null;
  /** The tracker with the one field „Winkel“ while it is on; `null` otherwise. */
  readonly field: PointerField | null;
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels it; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** The tracker of „Kantenwinkel setzen“ offers only the angle. */
const ANGLE_FIELDS: readonly TrackerField[] = ["angle"];

/** The edge whose angle is typed, what is typed and whether Enter found it no number. */
interface Typing {
  readonly hotspot: HotspotOf<"edge">;
  readonly text: string;
  readonly invalid: boolean;
}

/**
 * „Kantenwinkel setzen“ for one render: started from a click on an edge of a slab among `slabs`,
 * it opens the tracker with the one field „Winkel“ at the pointer, holding the edge angle the
 * edge has in degrees (0 for an upright one), which may be a sum (see {@link parseNumber}); the
 * hint says what to type. Enter sends „Umriss bearbeiten“ with `setEdgeAngle` and the angle
 * typed, which the kernel takes from -80° to 80° (0 makes the edge upright again); a text that
 * is no number marks the field and sends nothing. Escape in the field and a click in the plan
 * cancel it. The answer goes to `handleChange`, which shows the kernel's message of a refused
 * angle.
 */
function useEdgeAngleAction({ slabs = [], handleChange }: EditActionContext): EdgeAngleAction {
  const backend = useBackend();
  const [typing, setTyping] = useState<Typing | null>(null);
  const active = typing !== null;

  const cancel = () => {
    setTyping(null);
    return active;
  };

  /** Enter: sets the angle typed; no number marks the field. */
  const finish = (current: Typing) => {
    const angle = parseNumber(current.text);
    if (angle === null) {
      setTyping({ ...current, invalid: true });
      return;
    }
    cancel();
    const { hotspot } = current;
    void (async () => {
      handleChange(
        await backend.editSlabOutline({
          slabId: hotspot.entityId,
          ring: hotspot.ring,
          operation: { kind: "setEdgeAngle", edge: hotspot.edge, angle },
        }),
      );
    })();
  };

  const field: PointerField | null =
    typing === null
      ? null
      : {
          fields: ANGLE_FIELDS,
          texts: { ...EMPTY_TEXTS, angle: typing.text },
          live: EMPTY_TEXTS,
          focus: "angle",
          invalid: new Set<TrackerField>(typing.invalid ? ["angle"] : []),
          onChange: (_field, text) => setTyping({ ...typing, text, invalid: false }),
          onTab: () => {},
          onEnter: () => finish(typing),
          onEscape: () => {
            cancel();
          },
        };

  return {
    active,
    preview: [],
    hint: active
      ? "Kantenwinkel in Grad tippen (-80 bis 80, 0 senkrecht), Enter setzt ihn, Escape bricht ab."
      : null,
    field,
    start: (from: HotspotClick | null) => {
      const hotspot = from?.hotspot;
      if (hotspot?.kind !== "edge") {
        return;
      }
      const found = ringAt(slabs, hotspot);
      if (found === null) {
        return;
      }
      const angle = edgeAngleOf(found.slab, hotspot.ring, hotspot.edge);
      setTyping({ hotspot, text: String(angle).replace(".", ","), invalid: false });
    },
    onPointer: (pointer) => {
      if (pointer.kind === "click") {
        cancel();
      }
    },
    cancel,
  };
}

/** The edge angle of edge `edge` of `ring` of `slab` in degrees, 0 for an upright one. */
function edgeAngleOf(slab: SceneSlab, ring: OutlineRing, edge: number): number {
  const points = ring.kind === "outline" ? slab.outline : slab.cutouts?.[ring.index];
  return points?.[edge]?.edgeAngle ?? 0;
}
