import { useEffect, useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import type { ProjectPoint } from "../viewport";
import { drawingAid, type DrawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { parseLength, parseNumber, useUnits } from "./Units";

/**
 * The Eingabefeld am Zeiger of a tool that sets a point from a point it goes out from: its
 * texts for length and angle, which of both has the focus and which is marked invalid, and
 * what its keys do.
 */
export interface PointerField {
  /**
   * The length as typed, in the length unit of the project; it may be a sum (see
   * {@link parseLength}).
   */
  readonly length: string;
  /** The angle as typed, in degrees counter-clockwise from +x; empty: the pointer's direction. */
  readonly angle: string;
  /** Which of both fields has the focus. */
  readonly focus: "length" | "angle";
  /** Which of both fields Enter found invalid, until it is changed. */
  readonly invalid: { readonly length: boolean; readonly angle: boolean };
  readonly onLengthChange: (text: string) => void;
  readonly onAngleChange: (text: string) => void;
  /** Tab: the focus to the other field. */
  readonly onTab: () => void;
  /** Enter: sets the point like a click, or marks what is invalid and sets nothing. */
  readonly onEnter: () => void;
  /** Escape: closes the field; the point hangs on at the pointer. */
  readonly onEscape: () => void;
}

/** The state of the Eingabefeld am Zeiger, without what its keys do. */
type FieldState = Pick<PointerField, "length" | "angle" | "focus" | "invalid">;

/** The keys that open the Eingabefeld am Zeiger. */
const OPENING_KEY = /^[0-9(\-−]$/;

/**
 * How near a typed point must lie to a wall end, the middle or the reference line of a wall
 * for it to snap there (Verknüpfung), in metres: the typed values stay exact.
 */
const TYPED_SNAP_METRES = 0.001;

/** What {@link usePointerField} gives a tool. */
export interface TypedPoint {
  /** The open field; `null` while it is closed or cannot open. */
  readonly field: PointerField | null;
  /**
   * The point the typed values set, with the drawing aid at it (see {@link drawingAid}); `null`
   * while the field is closed or the values set none: no length, a length of 0 or no number
   * as angle.
   */
  readonly typed: DrawingAid | null;
  /** Closes the field, e.g. when the tool sets its point or is cancelled. */
  readonly close: () => void;
}

/**
 * The Eingabefeld am Zeiger, one for every tool that sets a point from a point it goes out
 * from (`origin`): the wall tool, „Verschieben“ and „Ecke verschieben“. While there is an
 * origin, typing a digit, a minus or a bracket outside any input field (without Ctrl, Alt
 * or Meta) opens it with that key as the length; Tab goes to the angle. The point lies at
 * the typed length from `origin`, in the typed angle or, without one, in the direction of
 * `pointer`, the point the pointer sets. Lying on a wall end (or the middle or the reference
 * line of a wall) of `walls` within {@link TYPED_SNAP_METRES}, it snaps there like a click,
 * without the angle snap. Enter hands it to `onEnter`, unless a value is no number or the
 * length is 0: then that field is marked and nothing is set. Escape closes the field only.
 * Without `origin` the field is closed.
 */
export function usePointerField({
  origin,
  pointer,
  walls,
  aids,
  onEnter,
}: {
  origin: ProjectPoint | null;
  pointer: ProjectPoint | null;
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Sets the point the typed values set, like a click there. */
  onEnter: (typed: DrawingAid) => void;
}): TypedPoint {
  const units = useUnits();
  const [field, setField] = useState<FieldState | null>(null);

  // Typing opens the field while there is an origin and none is open.
  const opens = origin !== null && field === null;
  useEffect(() => {
    if (!opens) {
      return;
    }
    const listener = (event: KeyboardEvent) => {
      if (
        event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        !OPENING_KEY.test(event.key) ||
        leavesKeysAlone(event.target)
      ) {
        return;
      }
      // The key is the start of the length, not typed a second time into the field.
      event.preventDefault();
      setField({
        length: event.key,
        angle: "",
        focus: "length",
        invalid: { length: false, angle: false },
      });
    };
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [opens]);

  // The typed values: the length in metres and the angle, `undefined` for none; `null` for
  // no number.
  const values = useMemo(
    () =>
      field === null
        ? null
        : {
            length: parseLength(field.length, units),
            angle: field.angle.trim() === "" ? undefined : parseNumber(field.angle),
          },
    [field, units],
  );

  const typed = useMemo((): DrawingAid | null => {
    if (values === null || origin === null) {
      return null;
    }
    const { length, angle: typedAngle } = values;
    if (length === null || length === 0 || typedAngle === null) {
      return null;
    }
    const radians =
      typedAngle === undefined
        ? pointer === null || (pointer.x === origin.x && pointer.y === origin.y)
          ? 0
          : Math.atan2(pointer.y - origin.y, pointer.x - origin.x)
        : (typedAngle * Math.PI) / 180;
    const end = {
      x: origin.x + length * Math.cos(radians),
      y: origin.y + length * Math.sin(radians),
    };
    // Like a click at the point, without the angle snap, which would move it.
    return drawingAid({
      pointer: { point: end },
      walls,
      origin,
      aids,
      snapRadius: TYPED_SNAP_METRES,
      angleSnap: false,
      units,
    });
  }, [values, origin, pointer, walls, aids, units]);

  const close = () => setField(null);
  const pointerField: PointerField | null =
    field === null || origin === null
      ? null
      : {
          ...field,
          onLengthChange: (text) =>
            setField({ ...field, length: text, invalid: { ...field.invalid, length: false } }),
          onAngleChange: (text) =>
            setField({ ...field, angle: text, invalid: { ...field.invalid, angle: false } }),
          onTab: () => setField({ ...field, focus: field.focus === "length" ? "angle" : "length" }),
          onEnter: () => {
            if (typed !== null) {
              onEnter(typed);
              return;
            }
            setField({
              ...field,
              invalid: {
                length: values?.length === null || values?.length === 0,
                angle: values?.angle === null,
              },
            });
          },
          onEscape: close,
        };
  return { field: pointerField, typed: pointerField === null ? null : typed, close };
}
