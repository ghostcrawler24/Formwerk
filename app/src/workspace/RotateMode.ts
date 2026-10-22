import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { useCopying } from "./Copying";
import { drawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { usePointerField, type PointerField, type TrackerField } from "./PointerField";
import { directionDegrees, directionText, parseNumber, useUnits } from "./Units";

/** What the mode „Drehen“ gives the tools of the floor plan. */
export interface RotateMode {
  /** Whether a rotation is on: from its start until the target direction or a cancel. */
  readonly active: boolean;
  /**
   * The preview while a rotation is on: the snap marker of the point being set, the arms of
   * the start and the target direction from the centre, the outlines of the selection
   * turned by the angle, and the angle as a label at the pointer; while a copy is on, its
   * sign „+“ or „++“ at the pointer.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next point of a rotation; `null` without one. */
  readonly hint: string | null;
  /** While the target direction is set, the angle as text for the status bar, e.g. „90.0°“. */
  readonly live: string | null;
  /** While the target direction is set and an angle is typed, the tracker; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * „Drehen“ from the Pet Palette: the click on the selection that opened it, as the drawing
   * aid sets it, is the centre; the next clicks are the start and the target direction.
   */
  readonly start: (centre: ViewportPointer) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a rotation; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The points a rotation has so far: none yet (Strg+E, the next click is the centre), the
 * centre, or the centre and the start direction, as the point clicked for it.
 */
type Phase =
  | { readonly step: "centre" }
  | { readonly step: "start"; readonly centre: ProjectPoint }
  | { readonly step: "target"; readonly centre: ProjectPoint; readonly start: ProjectPoint };

/** The tracker of „Drehen“ offers only the angle, counted from the start direction. */
const ROTATION_FIELDS: readonly TrackerField[] = ["angle"];

/**
 * The mode „Drehen“ on the selection `selection` of a view, outside the viewport, like in
 * ArchiCAD: Strg+E (while `startable`, with a selection) starts it, and three clicks set
 * the centre of the rotation, the start direction and the target direction („Drehzentrum
 * klicken“, „Startrichtung klicken“, „Zielrichtung klicken“, each with „Escape bricht ab.“);
 * from the Pet Palette (see {@link RotateMode.start}) the click on the selection is the
 * centre. All three points are set by the drawing aid among `walls` (see
 * {@link drawingAid}), with every snap. The angle is the one from the start to the target
 * direction, counter-clockwise in [0°, 360°); with Shift it snaps onto the nearest angle of
 * the angle list of the working environment, counted from the start direction. Typing a
 * digit opens the tracker with the field „Winkel“ (see {@link usePointerField}), which counts
 * from the start direction too, and Enter rotates by the angle typed. The target click
 * rotates the selected components through `BackendClient` about the centre by the angle, in
 * the change „Transformieren“ without copies; an angle of 0° rotates nothing, and a click
 * on the centre sets no direction. The preview shows the outlines turned, with the angle at
 * the pointer and in {@link RotateMode.live}. The answer of the backend goes to
 * `handleChange`. `onStart` runs before Strg+E starts it, e.g. to cancel another mode.
 *
 * „Kopie mit Strg“ (see {@link useCopying}): after Strg the target click makes a copy of the
 * selection turned by the angle instead (the change „Transformieren“ with one copy, the Undo
 * Step „Kopieren“), and the copies go to `onCopied`; after Strg+Alt each target click makes
 * one more, about the same centre from the same start direction, until Escape. The mode
 * rotates or copies the components selected when it started.
 */
export function useRotateMode({
  selection,
  walls,
  aids,
  startable,
  onStart,
  handleChange,
  onCopied,
}: {
  selection: ReadonlySet<string>;
  /** The walls of the Storey, which the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Whether Strg+E may start a rotation now, e.g. with „Auswahl“ on. */
  startable: boolean;
  onStart: () => void;
  handleChange: ChangeHandler;
  /** Takes the IDs of the copies of an accepted copy, e.g. to select them. */
  onCopied: (entityIds: readonly string[]) => void;
}): RotateMode {
  const backend = useBackend();
  const units = useUnits();
  const [phase, setPhase] = useState<Phase | null>(null);
  // The pointer as the drawing aid sets it, with the shapes of the drawing aid there, and
  // the angle of the target direction it gives.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [pointerAngle, setPointerAngle] = useState<number | null>(null);
  // The components selected when the rotation started, which it rotates or copies.
  const [subjects, setSubjects] = useState<readonly string[]>([]);
  const active = phase !== null;
  const copying = useCopying({ active, handleChange, onCopied });
  const centre = phase === null || phase.step === "centre" ? null : phase.centre;
  const startDirection =
    phase?.step === "target" ? directionOf(phase.centre, phase.start) : null;

  const cancel = () => {
    setPhase(null);
    setPointer(null);
    setAidPreview([]);
    setPointerAngle(null);
    typing.close();
    copying.reset();
    return active;
  };
  const start = (event: ViewportPointer) => {
    setPhase({ step: "start", centre: drawingAid({ pointer: event, walls, aids }).point.point });
    setSubjects([...selection]);
  };
  useShortcuts({
    "Ctrl+E": () => {
      if (!startable || selection.size === 0) {
        return;
      }
      onStart();
      setPointer(null);
      setAidPreview([]);
      setPointerAngle(null);
      setPhase({ step: "centre" });
      setSubjects([...selection]);
    },
  });

  async function rotate(
    entityIds: string[],
    about: ProjectPoint,
    angle: number,
  ): Promise<void> {
    handleChange(
      await backend.transformObjects({
        entityIds,
        transformation: { kind: "rotate", centre: [about.x, about.y], angle },
        copies: 0,
      }),
    );
  }

  /**
   * Ends the rotation about `about` by `angle`, or copies by it; 0° rotates or copies
   * nothing. With a copy per click, the mode stays on.
   */
  const finish = (about: ProjectPoint, angle: number) => {
    const transformation = {
      kind: "rotate" as const,
      centre: [about.x, about.y] as [number, number],
      angle,
    };
    if (copying.kind === "several") {
      typing.close();
      if (angle !== 0) {
        void copying.copy(subjects, transformation);
      }
      return;
    }
    const copy = copying.kind === "one";
    cancel();
    if (angle !== 0) {
      void (copy ? copying.copy(subjects, transformation) : rotate([...subjects], about, angle));
    }
  };

  // The tracker of the target direction; Enter rotates by the angle typed.
  const typing = usePointerField({
    active: phase?.step === "target",
    origin: centre,
    pointer,
    walls,
    aids,
    fields: ROTATION_FIELDS,
    angleFrom: startDirection ?? 0,
    onEnter: () => {
      const angle = typedAngle;
      if (centre !== null && angle !== null) {
        finish(centre, angle);
      }
    },
  });
  const typedAngle =
    typing.field === null ? null : normalized(parseNumber(typing.field.texts.angle));

  const onPointer = (event: ViewportPointer) => {
    if (phase === null) {
      return;
    }
    if (phase.step !== "target") {
      // The centre, then the start direction from it, with every snap.
      const aid = drawingAid({
        pointer: event,
        walls,
        origin: phase.step === "start" ? phase.centre : undefined,
        aids,
      });
      const { point } = aid.point;
      if (event.kind === "move") {
        setPointer(point);
        setAidPreview(aid.preview);
        return;
      }
      if (phase.step === "centre") {
        setPhase({ step: "start", centre: point });
      } else if (point.x !== phase.centre.x || point.y !== phase.centre.y) {
        setPhase({ step: "target", centre: phase.centre, start: point });
      }
      setPointer(null);
      setAidPreview([]);
      return;
    }
    const target = targetOf(event, phase, walls, aids);
    if (event.kind === "move") {
      setPointer(target.point);
      setAidPreview(target.preview);
      setPointerAngle(target.angle);
      return;
    }
    if (target.angle !== null) {
      finish(phase.centre, target.angle);
    }
  };

  const angle = typedAngle ?? pointerAngle;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (phase === null) {
      return [];
    }
    if (phase.step !== "target") {
      return [
        ...(phase.step === "start" && pointer !== null
          ? [{ kind: "line" as const, start: phase.centre, end: pointer }]
          : []),
        ...aidPreview,
        ...copying.preview(pointer),
      ];
    }
    const shapes: PreviewShape[] = [{ kind: "line", start: phase.centre, end: phase.start }];
    if (angle !== null) {
      // The target arm as long as the pointer is from the centre, in the direction of the angle.
      const end = pointer ?? phase.start;
      const radius = Math.hypot(end.x - phase.centre.x, end.y - phase.centre.y);
      const radians = ((directionOf(phase.centre, phase.start) + angle) * Math.PI) / 180;
      const arm =
        typedAngle === null
          ? end
          : {
              x: phase.centre.x + radius * Math.cos(radians),
              y: phase.centre.y + radius * Math.sin(radians),
            };
      shapes.push(
        { kind: "line", start: phase.centre, end: arm },
        {
          kind: "outlines",
          entityIds: [...subjects],
          offset: { x: 0, y: 0 },
          rotation: { centre: phase.centre, angle },
        },
        ...(typedAngle === null ? aidPreview : []),
        { kind: "label", point: arm, text: `${directionText(angle, units)}°` },
      );
    }
    return [...shapes, ...copying.preview(pointer)];
  }, [phase, pointer, aidPreview, angle, typedAngle, subjects, units, copying.kind]);

  const hint =
    phase === null
      ? null
      : phase.step === "centre"
        ? "Drehzentrum klicken, Escape bricht ab."
        : phase.step === "start"
          ? "Startrichtung klicken, Escape bricht ab."
          : typing.field !== null
            ? "Enter dreht, Escape schließt das Feld."
            : "Zielrichtung klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: phase?.step === "target" && angle !== null ? `${directionText(angle, units)}°` : null,
    field: typing.field,
    start,
    onPointer,
    cancel,
  };
}

/**
 * The target direction the pointer `event` sets in `phase`: the point the drawing aid sets
 * there with every snap, or with Shift the pointer turned onto the nearest angle of the
 * angle list from the start direction, without a snap; the angle from the start direction,
 * `null` for the pointer on the centre.
 */
function targetOf(
  event: ViewportPointer,
  phase: Extract<Phase, { step: "target" }>,
  walls: readonly SceneWall[],
  aids: InputAids,
): { point: ProjectPoint; preview: readonly PreviewShape[]; angle: number | null } {
  const { centre } = phase;
  const from = directionOf(centre, phase.start);
  if (event.shift) {
    const radius = Math.hypot(event.point.x - centre.x, event.point.y - centre.y);
    if (radius === 0) {
      return { point: centre, preview: [], angle: null };
    }
    const angle = nearestAngle(
      normalized(directionOf(centre, event.point) - from) ?? 0,
      aids.environment.angles,
    );
    const radians = ((from + angle) * Math.PI) / 180;
    const point = {
      x: centre.x + radius * Math.cos(radians),
      y: centre.y + radius * Math.sin(radians),
    };
    return { point, preview: [], angle };
  }
  const aid = drawingAid({ pointer: event, walls, origin: centre, aids });
  const { point } = aid.point;
  if (point.x === centre.x && point.y === centre.y) {
    return { point, preview: aid.preview, angle: null };
  }
  return { point, preview: aid.preview, angle: normalized(directionOf(centre, point) - from) };
}

/** The direction from `from` to `to`, in degrees counter-clockwise from +x in [0°, 360°). */
function directionOf(from: ProjectPoint, to: ProjectPoint): number {
  return directionDegrees(to.x - from.x, to.y - from.y);
}

/**
 * `degrees` in [0°, 360°), rounded to 1e-9° so that rests of floating point arithmetic do
 * not reach the change; `null` for no number.
 */
function normalized(degrees: number | null): number | null {
  if (degrees === null || !Number.isFinite(degrees)) {
    return null;
  }
  const rounded = Math.round((((degrees % 360) + 360) % 360) * 1e9) / 1e9 + 0;
  return rounded === 360 ? 0 : rounded;
}

/** Of `angles` (degrees), the one nearest to `degrees` round the circle; `degrees` without any. */
function nearestAngle(degrees: number, angles: readonly number[]): number {
  let nearest: { angle: number; distance: number } | null = null;
  for (const angle of angles) {
    const difference = Math.abs((((degrees - angle) % 360) + 540) % 360 - 180);
    if (nearest === null || difference < nearest.distance) {
      nearest = { angle: normalized(angle) ?? 0, distance: difference };
    }
  }
  return nearest?.angle ?? degrees;
}
