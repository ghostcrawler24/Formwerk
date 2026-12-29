import { useMemo, useState } from "react";

import type { SceneSlab } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { placed, slopeAreas } from "../plan/SlopeAreas";
import { unitDirection } from "../plan/SlopeArrow";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { arrowPreview, slopeRatio } from "./SlopeArrows";
import { useUnits } from "./Units";

/**
 * The Edit Action „Gefälle“ (#314), on the body of one selected slab (see
 * {@link useSlopeAction}); refused for a wall and for more than one component.
 */
export const SLOPE_ACTION: EditActionDescription = {
  id: "slope",
  name: "Gefälle",
  icon: "slope",
  shortcut: null,
  kinds: ["slab"],
  hotspots: ["body"],
  refusal: (selection, walls) =>
    selection.size !== 1
      ? "Nur an einer Decke auf einmal lässt sich ein Gefälle setzen."
      : walls.some((wall) => selection.has(wall.entityId))
        ? "Nur an einer Decke lässt sich ein Gefälle setzen."
        : null,
  use: useSlopeAction,
};

/** What the Edit Action „Gefälle“ gives the tools of the floor plan. */
export interface SlopeAction extends EditActionInstance {
  /** Whether „Gefälle“ is on: from its start until Enter or a cancel. */
  readonly active: boolean;
  /**
   * The preview while it is on: the shapes of the drawing aid at the pointer, and from the
   * start point on the arrow towards the pointer, then towards the direction clicked.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step; `null` while it is off. */
  readonly hint: string | null;
  /** While the direction is set, length and angle from the start point, as text. */
  readonly live: string | null;
  /** The tracker with „Gefälle“ and „Schicht“ once the direction is clicked; `null` before. */
  readonly field: PointerField | null;
  /** „Gefälle“ from the Pet Palette: the next click is the start point; the click plays no part. */
  readonly start: () => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels „Gefälle“; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/**
 * The steps of „Gefälle“ on the slab `slabId`: its start point next, its direction next, or
 * the slope and the layer typed, with the field that has the focus and those Enter found
 * invalid.
 */
type Phase =
  | { readonly step: "start"; readonly slabId: string }
  | { readonly step: "direction"; readonly slabId: string; readonly start: ProjectPoint }
  | {
      readonly step: "value";
      readonly slabId: string;
      readonly start: ProjectPoint;
      readonly direction: ProjectPoint;
      readonly texts: { readonly slope: string; readonly layer: string };
      readonly focus: (typeof SLOPE_FIELDS)[number];
      readonly invalid: ReadonlySet<TrackerField>;
    };

/**
 * The index of the arrow of `slab` that a new one from `start` along `direction` replaces: the
 * one that slopes the slope area the new one would lie in (#315), by the rule of the kernel
 * (see `placed` in `plan/SlopeAreas.ts`); `null` where none does, for a new arrow.
 */
function replacedArrow(
  slab: SceneSlab,
  start: ProjectPoint,
  direction: ProjectPoint,
): number | null {
  const unit = unitDirection([direction.x, direction.y]);
  if (unit === null) {
    return null;
  }
  const areas = slopeAreas(slab.outline, slab.slopeDividers ?? []);
  const arrows = [...(slab.slopes ?? []), { start: [start.x, start.y] as const, direction: unit }];
  const place = placed(areas, arrows).at(-1);
  return place?.kind === "taken" ? place.by : null;
}

/** The tracker of „Gefälle“ offers the slope and the layer in slope, in the order of Tab. */
const SLOPE_FIELDS = ["slope", "layer"] as const satisfies readonly TrackerField[];

/**
 * The layer typed as `text`: `null` for none, the whole slab; a whole number from 1, the layer
 * from the top; `undefined` for anything else.
 */
function layerOf(text: string): number | null | undefined {
  const trimmed = text.trim();
  if (trimmed === "") {
    return null;
  }
  const layer = Number(trimmed);
  return Number.isInteger(layer) && layer >= 1 ? layer : undefined;
}

/**
 * The Edit Action „Gefälle“ (#314) on the one selected slab of a view, outside the viewport:
 * started from the Pet Palette on its body, two clicks set the start point of the slope arrow
 * and the way the slab falls („Startpunkt des Gefälles klicken“, „Richtung des Gefälles
 * klicken“, each with „Escape bricht ab.“), both set by the drawing aid among `walls` (see
 * {@link drawingAid}), the direction from the start point. Then the tracker opens with the
 * fields „Gefälle“, in per cent, or in degrees with „°“ after the value (see
 * {@link slopeRatio}), and „Schicht“, empty for the whole slab or the number of the layer
 * from the top whose top lies in slope; Tab goes from one to the other. Enter sends „Gefälle
 * setzen“ through `BackendClient`: in place of the arrow of the slab that slopes the slope
 * area the start lies in, else as a new one (see {@link replacedArrow}); without slope
 * dividers the outline is the one slope area, so a second slope replaces the first, with
 * them (#315) each slope area gets its own arrow. A value that is no slope or no layer marks
 * its field; a layer the slab lacks the kernel blocks with its message.
 * Escape and a click in the plan while the field is open cancel it. The preview shows the
 * arrow as the floor plan draws it. The answer of the backend goes to `handleChange`.
 */
function useSlopeAction({
  selection,
  walls,
  slabs = [],
  aids,
  handleChange,
}: EditActionContext): SlopeAction {
  const backend = useBackend();
  const units = useUnits();
  const [phase, setPhase] = useState<Phase | null>(null);
  // The pointer as the drawing aid sets it, with its shapes and its live display there.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = phase !== null;

  const cancel = () => {
    setPhase(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    return active;
  };

  async function setSlope(
    slabId: string,
    start: ProjectPoint,
    direction: ProjectPoint,
    slope: number,
    layer: number | null,
  ): Promise<void> {
    const slab = slabs.find((candidate) => candidate.entityId === slabId);
    handleChange(
      await backend.editSlabSlope({
        slabId,
        operation: {
          kind: "set",
          index: slab === undefined ? null : replacedArrow(slab, start, direction),
          slope: {
            start: [start.x, start.y],
            direction: [direction.x, direction.y],
            slope,
            layer,
          },
        },
      }),
    );
  }

  /** Enter: sets the slope typed; a value that is no slope or no layer marks its field. */
  const finish = (current: Extract<Phase, { step: "value" }>) => {
    const slope = slopeRatio(current.texts.slope);
    const layer = layerOf(current.texts.layer);
    if (slope === null || layer === undefined) {
      const invalid: TrackerField[] = [
        ...(slope === null ? ["slope" as const] : []),
        ...(layer === undefined ? ["layer" as const] : []),
      ];
      setPhase({ ...current, invalid: new Set(invalid) });
      return;
    }
    cancel();
    void setSlope(current.slabId, current.start, current.direction, slope, layer);
  };

  const onPointer = (event: ViewportPointer) => {
    if (phase === null) {
      return;
    }
    if (phase.step === "value") {
      if (event.kind === "click") {
        cancel();
      }
      return;
    }
    const origin = phase.step === "direction" ? phase.start : undefined;
    const aid = drawingAid({ pointer: event, walls, origin, aids, units });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(point);
      setAidPreview(aid.preview);
      setLive(origin === undefined ? null : (aid.live?.text ?? null));
      return;
    }
    if (phase.step === "start") {
      setPhase({ step: "direction", slabId: phase.slabId, start: point });
      setPointer(point);
      setAidPreview([]);
      return;
    }
    const direction = { x: point.x - phase.start.x, y: point.y - phase.start.y };
    if (direction.x === 0 && direction.y === 0) {
      return;
    }
    setPhase({
      ...phase,
      step: "value",
      direction,
      texts: { slope: "", layer: "" },
      focus: "slope",
      invalid: new Set(),
    });
    setAidPreview([]);
    setLive(null);
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (phase === null) {
      return [];
    }
    if (phase.step === "value") {
      return arrowPreview(phase.start, phase.direction);
    }
    const arrow =
      phase.step === "direction" && pointer !== null
        ? arrowPreview(phase.start, { x: pointer.x - phase.start.x, y: pointer.y - phase.start.y })
        : [];
    return [...arrow, ...aidPreview];
  }, [phase, pointer, aidPreview]);

  const field: PointerField | null =
    phase?.step !== "value"
      ? null
      : {
          fields: SLOPE_FIELDS,
          texts: { ...EMPTY_TEXTS, ...phase.texts },
          live: EMPTY_TEXTS,
          focus: phase.focus,
          invalid: phase.invalid,
          onChange: (changed, text) => {
            if (changed !== "slope" && changed !== "layer") {
              return;
            }
            const invalid = new Set(phase.invalid);
            invalid.delete(changed);
            setPhase({ ...phase, texts: { ...phase.texts, [changed]: text }, invalid });
          },
          // Two fields: either way Tab goes to the other one.
          onTab: () => setPhase({ ...phase, focus: phase.focus === "slope" ? "layer" : "slope" }),
          onEnter: () => finish(phase),
          onEscape: () => {
            cancel();
          },
        };

  const hint =
    phase === null
      ? null
      : phase.step === "start"
        ? "Startpunkt des Gefälles klicken, Escape bricht ab."
        : phase.step === "direction"
          ? "Richtung des Gefälles klicken, Escape bricht ab."
          : "Gefälle in % tippen (mit ° in Grad), Tab wechselt zur Schicht, Enter setzt, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live,
    field,
    start: () => {
      const [slabId] = [...selection.ids];
      if (slabId === undefined) {
        return;
      }
      setPointer(null);
      setAidPreview([]);
      setLive(null);
      setPhase({ step: "start", slabId });
    },
    onPointer,
    cancel,
  };
}
