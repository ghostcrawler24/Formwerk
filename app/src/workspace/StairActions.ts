/*
 * The Edit Actions on the Walking Line and the edges of a selected stair (#610): at a point of
 * the line „Punkt der Lauflinie verschieben“ (a click there starts it at once) and „Knick
 * löschen“, on the line „Knick einfügen“, at an edge of its runs and landings „Laufbreite
 * ändern“. The first three send „Lauflinie bearbeiten“ with the operation as data
 * (`BackendClient.editWalkingLine`), the last the parameter `width`, so that the Walking Line
 * stays where it is.
 */

import { useMemo, useState } from "react";

import type {
  ProjectUnits,
  SceneStair,
  WalkingLineOperation,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { distance } from "../plan/Plane";
import { StairLayoutError, stairLayout, type StairLayout } from "../plan/StairLayout";
import { LEAST_POINTS, editedWalkingLine } from "../plan/WalkingLine";
import { roundCoordinate } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportHotspot, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { EditActionContext, EditActionDescription, EditActionInstance } from "./EditActions";
import type { HotspotOf } from "./HotspotActions";
import { roundToMillimetres } from "./Millimetres";
import { usePointerField, type TrackerField } from "./PointerField";
import { noStairReason, noStairText, stairPreview, stepsText } from "./StairPreview";
import { lengthWithSymbol, useUnits } from "./Units";

/** No walls: a typed width snaps to none. */
const NO_WALLS: EditActionContext["walls"] = [];

/** The one field of „Laufbreite ändern“. */
const WIDTH_FIELDS: readonly TrackerField[] = ["length"];

/** The stair of `stairs` the hotspot `hotspot` lies on; `null` for none. */
function stairAt(
  stairs: readonly SceneStair[] | undefined,
  hotspot: ViewportHotspot,
): SceneStair | null {
  return stairs?.find(({ entityId }) => entityId === hotspot.entityId) ?? null;
}

/** How the kernel would lay `stair` out along `walkingLine`, `width` wide. */
function layoutOf(
  { shape }: SceneStair,
  walkingLine: readonly (readonly [number, number])[],
  width = shape.width,
): StairLayout | StairLayoutError {
  return stairLayout({ ...shape, walkingLine, width });
}

/** The hint of an action whose stair would be laid out as `layout`: its steps or why none. */
function hintOf(
  layout: StairLayout | StairLayoutError | null,
  step: string,
  units: ProjectUnits,
): string {
  if (layout === null) {
    return step;
  }
  const said =
    layout instanceof StairLayoutError ? noStairText(layout, units) : stepsText(layout, units);
  return `${said}. ${step}`;
}

/** The hint while the Eingabefeld am Zeiger of a point is open. */
const TYPING_HINT = "Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.";

/** How one action that sets a point of a Walking Line differs from the other. */
interface StairPointRule<Kind extends "walkingLinePoint" | "walkingLine"> {
  /** The kind of hotspot it starts at. */
  readonly kind: Kind;
  /** The point length and angle are measured from: where the hotspot was hit. */
  readonly origin: (hotspot: HotspotOf<Kind>) => ProjectPoint;
  /** The operation that sets the point to `to`. */
  readonly operation: (hotspot: HotspotOf<Kind>, to: [number, number]) => WalkingLineOperation;
  /** The hint while the point is to be clicked. */
  readonly hint: string;
}

const MOVE_RULE: StairPointRule<"walkingLinePoint"> = {
  kind: "walkingLinePoint",
  origin: ({ point }) => point,
  operation: ({ index }, to) => ({ kind: "movePoint", index, to }),
  hint: "Neue Lage des Punkts klicken, Escape bricht ab.",
};

const INSERT_RULE: StairPointRule<"walkingLine"> = {
  kind: "walkingLine",
  origin: ({ point }) => point,
  operation: ({ segment }, point) => ({ kind: "insertPoint", segment, point }),
  hint: "Lage des Knicks klicken, Escape bricht ab.",
};

/**
 * An Edit Action that sets one point of the Walking Line of a stair with the next click, like
 * „Punkt verschieben“ of the slab (`useSlabPointAction`): the point follows the pointer, set by
 * the drawing aid from the point or the click on the line, and typing a length opens the
 * Eingabefeld am Zeiger. The preview shows the stair the kernel would make, the hint its risers
 * or why there is none; a click there sends nothing, and the action stays on. A click on the
 * origin itself, Escape and any other cancel change nothing.
 */
function useStairPointAction<Kind extends "walkingLinePoint" | "walkingLine">(
  { walls, stairs, aids, handleChange }: EditActionContext,
  rule: StairPointRule<Kind>,
): EditActionInstance {
  const backend = useBackend();
  const units = useUnits();
  // The hotspot it started at with its stair; `null` while it is off.
  const [started, setStarted] = useState<{
    readonly hotspot: HotspotOf<Kind>;
    readonly stair: SceneStair;
  } | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = started !== null;
  const origin = started === null ? null : rule.origin(started.hotspot);

  /** The Walking Line with the point at `to` and what comes of it; `null` while off. */
  const editedTo = (to: ProjectPoint) => {
    if (started === null) {
      return null;
    }
    const { hotspot, stair } = started;
    const operation = rule.operation(hotspot, [roundCoordinate(to.x), roundCoordinate(to.y)]);
    const line = editedWalkingLine(stair.walkingLine, operation);
    return line === null ? null : { operation, line, layout: layoutOf(stair, line) };
  };

  const cancel = () => {
    setStarted(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    return active;
  };

  const finish = (to: ProjectPoint) => {
    if (started === null || origin === null) {
      return;
    }
    const edited = editedTo(to);
    if (edited === null || (to.x === origin.x && to.y === origin.y)) {
      cancel();
      return;
    }
    if (edited.layout instanceof StairLayoutError) {
      // It stays on, and the hint says why.
      typing.close();
      setPointer(to);
      return;
    }
    cancel();
    void (async () => {
      handleChange(
        await backend.editWalkingLine({
          stairId: started.stair.entityId,
          operation: edited.operation,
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
  const { typed, field } = typing;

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
  const edited = at === null ? null : editedTo(at);

  return {
    active,
    preview:
      edited === null
        ? []
        : [...stairPreview(edited.line, edited.layout), ...(typed?.preview ?? aidPreview)],
    hint: active
      ? hintOf(edited?.layout ?? null, field === null ? rule.hint : TYPING_HINT, units)
      : null,
    live: active ? (typed?.live?.text ?? live) : null,
    field,
    start: (from) => {
      if (from?.hotspot.kind !== rule.kind) {
        return;
      }
      const hotspot = from.hotspot as HotspotOf<Kind>;
      const stair = stairAt(stairs, hotspot);
      if (stair !== null) {
        setStarted({ hotspot, stair });
        setPointer(rule.origin(hotspot));
      }
    },
    onPointer,
    cancel,
  };
}

/**
 * The Edit Action „Punkt der Lauflinie verschieben“, at a point of the Walking Line of a selected
 * stair, where a click starts it at once: the point goes to the next click (see
 * {@link useStairPointAction}).
 */
export const STAIR_POINT_MOVE_ACTION: EditActionDescription = {
  id: "stair-point-move",
  name: "Punkt der Lauflinie verschieben",
  icon: "corner",
  shortcut: null,
  kinds: ["stair"],
  hotspots: ["walkingLinePoint"],
  use: useStairPointMoveAction,
};

function useStairPointMoveAction(context: EditActionContext): EditActionInstance {
  return useStairPointAction(context, MOVE_RULE);
}

/**
 * The Edit Action „Knick einfügen“, on the Walking Line of a selected stair between its points,
 * where a click starts it at once: a new point at the next click (see
 * {@link useStairPointAction}).
 */
export const STAIR_POINT_INSERT_ACTION: EditActionDescription = {
  id: "stair-point-insert",
  name: "Knick einfügen",
  icon: "vertex-insert",
  shortcut: null,
  kinds: ["stair"],
  hotspots: ["walkingLine"],
  use: useStairPointInsertAction,
};

function useStairPointInsertAction(context: EditActionContext): EditActionInstance {
  return useStairPointAction(context, INSERT_RULE);
}

/** Why „Knick löschen“ is refused at a point of a Walking Line of two points. */
export const LAST_TWO_POINTS = "Ein Knick lässt sich nur löschen, solange zwei Punkte bleiben.";

/**
 * The Edit Action „Knick löschen“, at a point of the Walking Line of a selected stair, done at
 * once; at its first or last point the stair then begins or ends at the next one. Refused, greyed
 * out with the reason, while the line has no more than two points.
 */
export const STAIR_POINT_DELETE_ACTION: EditActionDescription = {
  id: "stair-point-delete",
  name: "Knick löschen",
  icon: "vertex-delete",
  shortcut: null,
  kinds: ["stair"],
  hotspots: ["walkingLinePoint"],
  refusal: (_selection, _walls, place) => {
    const stair = place === undefined ? null : stairAt(place.stairs, place.hotspot);
    return stair !== null && stair.walkingLine.length <= LEAST_POINTS ? LAST_TWO_POINTS : null;
  },
  use: useStairPointDeleteAction,
};

/**
 * „Knick löschen“ for one render: started from a point, it first calls `before`, which closes the
 * Pet Palette, and sends the change at once, unless no stair is possible without the point: then
 * `handleCommand` says why.
 */
function useStairPointDeleteAction({
  stairs,
  before,
  handleCommand,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const units = useUnits();
  return {
    active: false,
    preview: [],
    hint: null,
    start: (from) => {
      const hotspot = from?.hotspot;
      if (hotspot?.kind !== "walkingLinePoint") {
        return;
      }
      const stair = stairAt(stairs, hotspot);
      const operation: WalkingLineOperation = { kind: "deletePoint", index: hotspot.index };
      const line = stair === null ? null : editedWalkingLine(stair.walkingLine, operation);
      if (stair === null || line === null) {
        return;
      }
      before();
      const layout = layoutOf(stair, line);
      if (layout instanceof StairLayoutError) {
        const message = `Der Knick wurde nicht gelöscht: ${noStairReason(layout, units)}.`;
        handleCommand({ status: "error", error: { message } });
        return;
      }
      void (async () => {
        handleCommand(await backend.editWalkingLine({ stairId: stair.entityId, operation }));
      })();
    },
    onPointer: () => {},
    cancel: () => false,
  };
}

/** A width being set: from the click on an edge of a stair. */
interface Widening {
  readonly stair: SceneStair;
  /** Away from the stair across its edge, of length 1. */
  readonly outwards: ProjectPoint;
  /** The point of the Walking Line beside the click, where the width is measured from. */
  readonly foot: ProjectPoint;
  /** The width per metre from the Walking Line to the edge: 2 with the line in the middle. */
  readonly share: 1 | 2;
}

/**
 * The Edit Action „Laufbreite ändern“, at an edge of the runs and landings of a selected stair
 * beside its Walking Line, where a click starts it at once (see {@link useStairWidthAction}).
 */
export const STAIR_WIDTH_ACTION: EditActionDescription = {
  id: "stair-width",
  name: "Laufbreite ändern",
  icon: "offset",
  shortcut: null,
  kinds: ["stair"],
  hotspots: ["stairEdge"],
  use: useStairWidthAction,
};

/**
 * „Laufbreite ändern“ for one render: the edge goes through the next click, set by the drawing aid
 * among `walls`, the Walking Line stays. With the line in the middle the stair grows to both
 * sides alike, else to the side of the edge. A typed length is the whole width. The preview shows
 * the stair as the kernel would make it, the Live-Anzeige the width, to the millimetre. The click
 * sends „Einstellungen ändern“ of `width`; where no stair is possible it sends nothing, the hint
 * says why and the action stays on. The width it has, Escape and any other cancel change nothing.
 */
function useStairWidthAction({
  walls,
  stairs,
  aids,
  handleChange,
}: EditActionContext): EditActionInstance {
  const backend = useBackend();
  const units = useUnits();
  const [widening, setWidening] = useState<Widening | null>(null);
  const [pointed, setPointed] = useState<number | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = widening !== null;

  const cancel = () => {
    setWidening(null);
    setPointed(null);
    setAidPreview([]);
    typing.close();
    return active;
  };

  const finish = (width: number) => {
    if (widening === null) {
      return;
    }
    const { stair } = widening;
    if (width === stair.shape.width) {
      cancel();
      return;
    }
    if (layoutOf(stair, stair.walkingLine, width) instanceof StairLayoutError) {
      // It stays on, and the hint says why.
      typing.close();
      setPointed(width);
      return;
    }
    cancel();
    void (async () => {
      handleChange(
        await backend.changeObjectParameters([stair.entityId], [{ key: "width", value: width }]),
      );
    })();
  };

  // The field measures from the Walking Line to a point as far away as the stair is wide, so that
  // the length typed is the width.
  const origin = widening?.foot ?? null;
  const reach = useMemo(
    () => (widening === null || pointed === null ? null : beside(widening, pointed)),
    [widening, pointed],
  );
  const typing = usePointerField({
    active,
    origin,
    pointer: reach,
    walls: NO_WALLS,
    aids,
    fields: WIDTH_FIELDS,
    onEnter: (typed) => {
      if (origin !== null) {
        finish(roundToMillimetres(distance(origin, typed.point.point)));
      }
    },
  });
  const { typed, field } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (widening === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, aids });
    const width = widthAt(widening, aid.point.point);
    if (event.kind === "move") {
      setPointed(width);
      setAidPreview(aid.preview);
      return;
    }
    finish(width);
  };

  const width =
    typed === null || origin === null
      ? pointed
      : roundToMillimetres(distance(origin, typed.point.point));
  const layout =
    widening === null || width === null
      ? null
      : layoutOf(widening.stair, widening.stair.walkingLine, width);

  return {
    active,
    preview:
      widening === null || width === null
        ? []
        : [
            ...stairPreview(widening.stair.walkingLine, layout),
            {
              kind: "line",
              start: widening.foot,
              end: beside(widening, width / widening.share),
            },
            ...(typed === null ? aidPreview : []),
          ],
    hint: active
      ? hintOf(
          layout,
          field === null
            ? "Neue Lage der Kante klicken oder Laufbreite tippen, Escape bricht ab."
            : "Enter setzt die Laufbreite, Escape schließt das Feld.",
          units,
        )
      : null,
    live: width === null ? null : `Laufbreite ${lengthWithSymbol(width, units)}`,
    field,
    start: (from) => {
      const hotspot = from?.hotspot;
      if (hotspot?.kind !== "stairEdge") {
        return;
      }
      const stair = stairAt(stairs, hotspot);
      if (stair === null) {
        return;
      }
      const { width, walkingLineSide } = stair.shape;
      const share = walkingLineSide === "center" ? 2 : 1;
      const { point, outwards } = hotspot;
      setWidening({
        stair,
        outwards,
        foot: {
          x: point.x - (outwards.x * width) / share,
          y: point.y - (outwards.y * width) / share,
        },
        share,
      });
      setPointed(width);
    },
    onPointer,
    cancel,
  };
}

/** The point `metres` from the Walking Line across the edge of `widening`. */
function beside({ foot, outwards }: Widening, metres: number): ProjectPoint {
  return { x: foot.x + outwards.x * metres, y: foot.y + outwards.y * metres };
}

/** The width with which the edge of `widening` goes through `point`, to the millimetre. */
function widthAt({ foot, outwards, share }: Widening, point: ProjectPoint): number {
  const across = (point.x - foot.x) * outwards.x + (point.y - foot.y) * outwards.y;
  return roundToMillimetres(Math.max(0, across) * share);
}
