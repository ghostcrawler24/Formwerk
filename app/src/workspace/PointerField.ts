import { useEffect, useMemo, useState } from "react";

import type { ProjectUnits, SceneWall } from "../backend/BackendClient";
import { distance } from "../plan/Plane";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import type { ProjectPoint } from "../viewport";
import { drawingAid, type DrawingAid, type TrackerValues } from "./DrawingAid";
import { userZero, type InputAids } from "./InputAids";
import { directionText, lengthText, parseLength, parseNumber, useUnits } from "./Units";

/**
 * A field of the tracker (Tracker): length and angle from the origin (polar), the offset Δx,
 * Δy from it (relative), and X, Y from the user origin (absolute); besides them the height
 * difference of „Erhöhen“ (`dz`) and the slope of „Gefälle“ with its layer (`slope`, `layer`,
 * #314), which set no point.
 */
export type TrackerField =
  | "length"
  | "angle"
  | "dx"
  | "dy"
  | "x"
  | "y"
  | "dz"
  | "slope"
  | "layer";

/** The fields of the tracker in the order Tab goes through them. */
const FIELDS: readonly TrackerField[] = ["length", "angle", "dx", "dy", "x", "y"];

/** The fields without an origin: only X and Y. */
const ABSOLUTE_FIELDS: readonly TrackerField[] = ["x", "y"];

/** The group of each field; typing in one group drops what is typed in the others. */
const GROUPS: Readonly<
  Record<TrackerField, "polar" | "relative" | "absolute" | "height" | "slope">
> = {
  length: "polar",
  angle: "polar",
  dx: "relative",
  dy: "relative",
  x: "absolute",
  y: "absolute",
  dz: "height",
  slope: "slope",
  layer: "slope",
};

/**
 * A value the tracker only shows, which cannot be typed (Anzeigefeld), e.g. „Summe“ and
 * „Fläche“ of „Messen“: its name, its value as text in the units of the project, and its
 * unit symbol.
 */
export interface TrackerReadout {
  readonly name: string;
  readonly text: string;
  readonly unit: string;
}

/** The text of every field, `""` for one not typed. */
export type TrackerTexts = Readonly<Record<TrackerField, string>>;

/**
 * The tracker (Tracker, the Eingabefeld am Zeiger) of a tool that sets a point: the fields it
 * offers, their texts as typed and their live values, which of them has the focus and which
 * are marked invalid, and what its keys do.
 */
export interface PointerField {
  /** The fields offered, in the order of Tab: all six with an origin, else X and Y. */
  readonly fields: readonly TrackerField[];
  /**
   * The texts as typed, `""` for a field not typed: lengths in the length unit of the project,
   * the angle in degrees counter-clockwise from +x; each may be a sum (see {@link parseNumber}).
   */
  readonly texts: TrackerTexts;
  /**
   * The values at the point the tracker sets, or at the pointer while it sets none, in the
   * units of the project; `""` for one without a value.
   */
  readonly live: TrackerTexts;
  /** Which field has the focus. */
  readonly focus: TrackerField;
  /** The fields Enter found invalid, until they are changed. */
  readonly invalid: ReadonlySet<TrackerField>;
  /** Typing in `field`: what is typed in the other groups is dropped. */
  readonly onChange: (field: TrackerField, text: string) => void;
  /** Tab: the focus to the next field, with `backwards` (Shift+Tab) to the one before, round. */
  readonly onTab: (backwards: boolean) => void;
  /** Enter: sets the point like a click, or marks what is invalid and sets nothing. */
  readonly onEnter: () => void;
  /** Escape: closes the tracker; the point hangs on at the pointer. */
  readonly onEscape: () => void;
  /** The values it only shows, after its fields; none if missing. */
  readonly readouts?: readonly TrackerReadout[];
  /**
   * Whether it only shows its values, typed into nothing yet: its fields take no focus and
   * no keys, which go on to the tools; a key that opens the tracker opens it for typing.
   */
  readonly readOnly?: boolean;
}

/** The state of the tracker, without what its keys do. */
type FieldState = Pick<PointerField, "texts" | "focus" | "invalid">;

/** The keys that open the tracker. */
const OPENING_KEY = /^[0-9(\-−]$/;

/**
 * How near a typed point must lie to a wall end, the middle or the reference line of a wall
 * for it to snap there (Verknüpfung), in metres: the typed values stay exact.
 */
const TYPED_SNAP_METRES = 0.001;

/** No field typed. */
export const EMPTY_TEXTS: TrackerTexts = {
  length: "",
  angle: "",
  dx: "",
  dy: "",
  x: "",
  y: "",
  dz: "",
  slope: "",
  layer: "",
};

/** What {@link usePointerField} gives a tool. */
export interface TypedPoint {
  /** The open tracker; `null` while it is closed or cannot open. */
  readonly field: PointerField | null;
  /**
   * The point the typed values set, with the drawing aid at it (see {@link drawingAid}); `null`
   * while the tracker is closed or the values set none: nothing typed, a value that is no
   * number or a length of 0.
   */
  readonly typed: DrawingAid | null;
  /** Closes the tracker, e.g. when the tool sets its point or is cancelled. */
  readonly close: () => void;
  /**
   * Opens the tracker with `text` typed into `field` and the focus there, as if typed, e.g. a
   * length measured with „Messen“ (#164). While the tool sets no point, it shows once it does.
   */
  readonly open: (field: TrackerField, text: string) => void;
}

/**
 * The tracker (Tracker, Eingabefeld am Zeiger), one for every tool that sets a point: the wall
 * tool, „Verschieben“ and „Ecke verschieben“. While the tool sets a point (`active`), typing a
 * digit, a minus or a bracket outside any input field (without Ctrl, Alt or Meta) opens it
 * with that key in the length, or without `origin`, the point the tool goes out from, in X;
 * without origin it offers only X and Y. Tab and Shift+Tab go round its fields.
 *
 * Typed fields hold their value, the others come from `pointer`, the point the pointer sets:
 * X, Y from the user origin of `aids` (Benutzerursprung, else the project zero point), Δx, Δy
 * from `origin`, or the typed length from `origin` in the typed angle or, without one, in the
 * direction of the pointer (a typed angle alone keeps the distance of the pointer). Typing in
 * one group (polar, relative, absolute) drops what is typed in the others. Fields not typed
 * show the values at the point set ({@link PointerField.live}).
 *
 * Lying on a wall end (or the middle or the reference line of a wall) of `walls` within
 * {@link TYPED_SNAP_METRES}, the point snaps there like a click, without the angle snap. Enter
 * hands it to `onEnter`, unless a value is no number or the length is 0: then that field is
 * marked and nothing is set; with nothing typed, the field with the focus. Escape closes the
 * tracker only.
 *
 * A tool may offer fewer fields with an origin (`fields`, e.g. only the angle for „Drehen“),
 * the first of them opened by typing, and count the angle from another direction than +x
 * (`angleFrom`, in degrees counter-clockwise, e.g. the start direction of a rotation): the
 * typed angle and its live value are then measured from there.
 */
export function usePointerField({
  active,
  origin,
  pointer,
  walls,
  aids,
  onEnter,
  fields: offered = FIELDS,
  angleFrom = 0,
}: {
  /** Whether the tool sets a point now: else the tracker is closed. */
  active: boolean;
  origin: ProjectPoint | null;
  pointer: ProjectPoint | null;
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Sets the point the typed values set, like a click there. */
  onEnter: (typed: DrawingAid) => void;
  /** The fields offered with an origin, in the order of Tab; left out, all six. */
  fields?: readonly TrackerField[];
  /** The direction the angle counts from, in degrees counter-clockwise from +x; left out, 0. */
  angleFrom?: number;
}): TypedPoint {
  const units = useUnits();
  const [field, setField] = useState<FieldState | null>(null);
  const fields = origin === null ? ABSOLUTE_FIELDS : offered;

  // Typing opens the tracker while the tool sets a point and none is open.
  const opens = active && field === null;
  const first = fields[0];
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
      // The key is the start of the first field, not typed a second time into it.
      event.preventDefault();
      setField({ texts: { ...EMPTY_TEXTS, [first]: event.key }, focus: first, invalid: new Set() });
    };
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [opens, first]);

  // The typed values in metres and degrees, `null` for no number; only those of the fields
  // offered.
  const values = useMemo(
    () => (field === null ? null : typedValues(field.texts, fields, units)),
    [field, fields, units],
  );

  const { typed, shown } = useMemo(() => {
    if (values === null) {
      return { typed: null, shown: null };
    }
    const zero = userZero(aids.userOrigin);
    const base = pointer ?? origin ?? zero;
    // Like a click at the point, without the angle snap, which would move it.
    const aidAt = (point: ProjectPoint) =>
      drawingAid({
        pointer: { point },
        walls,
        origin: origin ?? undefined,
        aids,
        snapRadius: TYPED_SNAP_METRES,
        units,
      });
    const point = pointOf(values, origin, base, zero, angleFrom);
    const typed = point === null ? null : aidAt(point);
    return { typed, shown: typed ?? aidAt(base) };
  }, [values, origin, pointer, walls, aids, units, angleFrom]);

  const close = () => setField(null);
  const open = (name: TrackerField, text: string) =>
    setField({ texts: { ...EMPTY_TEXTS, [name]: text }, focus: name, invalid: new Set() });
  if (field === null || !active || shown === null || values === null) {
    return { field: null, typed: null, close, open };
  }
  const focus = fields.includes(field.focus) ? field.focus : first;
  const pointerField: PointerField = {
    fields,
    texts: field.texts,
    live: liveTexts(shown.tracker, units, angleFrom),
    focus,
    invalid: field.invalid,
    onChange: (name, text) => {
      const group = GROUPS[name];
      const kept = (other: TrackerField) => GROUPS[other] === group;
      const texts = Object.fromEntries(
        FIELDS.map((other) => [other, kept(other) ? field.texts[other] : ""]),
      ) as Record<TrackerField, string>;
      texts[name] = text;
      const invalid = new Set([...field.invalid].filter((other) => other !== name && kept(other)));
      setField({ texts, focus: name, invalid });
    },
    onTab: (backwards) => {
      const index = fields.indexOf(focus) + (backwards ? -1 : 1);
      setField({ ...field, focus: fields[(index + fields.length) % fields.length] });
    },
    onEnter: () => {
      if (typed !== null) {
        onEnter(typed);
        return;
      }
      setField({ ...field, invalid: invalidFields(values, focus) });
    },
    onEscape: close,
  };
  return { field: pointerField, typed, close, open };
}

/** The typed value of each field of `fields` typed in `texts`; `null` for no number. */
type TypedValues = Partial<Record<TrackerField, number | null>>;

/** The values typed in `texts` into the fields `fields`, lengths in `units`. */
function typedValues(
  texts: TrackerTexts,
  fields: readonly TrackerField[],
  units: ProjectUnits,
): TypedValues {
  const values: TypedValues = {};
  for (const name of fields) {
    const text = texts[name];
    if (text.trim() !== "") {
      values[name] = name === "angle" ? parseNumber(text) : parseLength(text, units);
    }
  }
  return values;
}

/**
 * The point `values` set, the values not typed taken from `base`: X, Y from `zero`, Δx, Δy
 * from `origin`, length and angle from `origin`, the angle counted from `angleFrom`. `null`
 * if nothing is typed, a value is no number or the length is 0.
 */
function pointOf(
  values: TypedValues,
  origin: ProjectPoint | null,
  base: ProjectPoint,
  zero: ProjectPoint,
  angleFrom: number,
): ProjectPoint | null {
  const typed = Object.values(values);
  if (typed.length === 0 || typed.includes(null) || values.length === 0) {
    return null;
  }
  const { length, angle, dx, dy, x, y } = values as Partial<Record<TrackerField, number>>;
  if (x !== undefined || y !== undefined) {
    return { x: x === undefined ? base.x : zero.x + x, y: y === undefined ? base.y : zero.y + y };
  }
  if (origin === null) {
    return null;
  }
  if (dx !== undefined || dy !== undefined) {
    return {
      x: dx === undefined ? base.x : origin.x + dx,
      y: dy === undefined ? base.y : origin.y + dy,
    };
  }
  const reach = length ?? distance(base, origin);
  const radians =
    angle === undefined
      ? base.x === origin.x && base.y === origin.y
        ? 0
        : Math.atan2(base.y - origin.y, base.x - origin.x)
      : ((angle + angleFrom) * Math.PI) / 180;
  return {
    x: origin.x + reach * Math.cos(radians),
    y: origin.y + reach * Math.sin(radians),
  };
}

/**
 * The fields Enter marks for `values`: those that are no number and a length of 0; with
 * nothing typed, `focus`.
 */
function invalidFields(values: TypedValues, focus: TrackerField): ReadonlySet<TrackerField> {
  const entries = Object.entries(values) as [TrackerField, number | null][];
  if (entries.length === 0) {
    return new Set([focus]);
  }
  return new Set(
    entries
      .filter(([name, value]) => value === null || (name === "length" && value === 0))
      .map(([name]) => name),
  );
}

/** The values of `tracker` as texts in `units`, `""` for none, the angle from `angleFrom`. */
function liveTexts(tracker: TrackerValues, units: ProjectUnits, angleFrom: number): TrackerTexts {
  const length = (metres: number | null) => (metres === null ? "" : lengthText(metres, units));
  return {
    length: length(tracker.length),
    angle:
      tracker.angle === null
        ? ""
        : directionText((((tracker.angle - angleFrom) % 360) + 360) % 360, units),
    dx: length(tracker.dx),
    dy: length(tracker.dy),
    x: length(tracker.x),
    y: length(tracker.y),
    dz: "",
    slope: "",
    layer: "",
  };
}
