import type { ProjectUnits, Transformation } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { parseLength, parseNumber } from "./Units";

/** What „Multiplizieren“ does to each copy: the transformation of one of the single commands. */
export type MultiplyAction = "move" | "rotate" | "mirror" | "raise";

/**
 * How the copies of a row lie, like in ArchiCAD: each one step further, the step being the
 * vector, angle or height clicked or typed (`"spacing"`, Abstand); evenly between the start
 * and the target, the last on the target (`"distribute"`, Verteilen); or each a typed
 * spacing further, as many as fit up to the target (`"fill"`, Füllen).
 */
export type MultiplyMethod = "spacing" | "distribute" | "fill";

/** The actions of the dialog „Multiplizieren“ with their labels, in its order. */
export const MULTIPLY_ACTIONS: readonly { readonly value: MultiplyAction; readonly label: string }[] =
  [
    { value: "move", label: "Verschieben" },
    { value: "rotate", label: "Drehen" },
    { value: "mirror", label: "Spiegeln" },
    { value: "raise", label: "Erhöhen" },
  ];

/** The methods of the dialog „Multiplizieren“ with their labels, in its order. */
export const MULTIPLY_METHODS: readonly { readonly value: MultiplyMethod; readonly label: string }[] =
  [
    { value: "spacing", label: "Abstand" },
    { value: "distribute", label: "Verteilen" },
    { value: "fill", label: "Füllen" },
  ];

/**
 * The values of the dialog „Multiplizieren“ as chosen and typed, which the workspace keeps
 * for the session: the action, the method, the number of copies („Anzahl“) and, for
 * Füllen, the spacing of the copies, in the length unit of the project (Verschieben,
 * Erhöhen) or in degrees (Drehen).
 */
export interface MultiplySettings {
  readonly action: MultiplyAction;
  readonly method: MultiplyMethod;
  readonly count: string;
  readonly spacing: string;
}

/** The dialog at the start of the session: Verschieben, one copy at a spacing. */
export const DEFAULT_MULTIPLY_SETTINGS: MultiplySettings = {
  action: "move",
  method: "spacing",
  count: "1",
  spacing: "",
};

/** A row of copies as the dialog sets it, all values valid. */
export interface Multiplication {
  readonly action: MultiplyAction;
  readonly method: MultiplyMethod;
  /** How many copies with Abstand and Verteilen; always 1 with Spiegeln. */
  readonly count: number;
  /** With Füllen the spacing of the copies, in metres or, for Drehen, in degrees; > 0. */
  readonly spacing: number;
}

/** The values of the dialog checked: the row, or why a field it uses is not valid. */
export interface CheckedMultiplication {
  /** The row, `null` while a field it uses is not valid. */
  readonly multiplication: Multiplication | null;
  /** Why „Anzahl“ is not valid; `null` if it is or the row does not use it. */
  readonly countRefusal: string | null;
  /** Why the spacing of Füllen is not valid; `null` if it is or the row does not use it. */
  readonly spacingRefusal: string | null;
}

/** Whether the row of `settings` takes its number from „Anzahl“: not with Füllen nor Spiegeln. */
export function usesCount(settings: Pick<MultiplySettings, "action" | "method">): boolean {
  return settings.action !== "mirror" && settings.method !== "fill";
}

/** Whether the row of `settings` takes a spacing: with Füllen, unless it is Spiegeln. */
export function usesSpacing(settings: Pick<MultiplySettings, "action" | "method">): boolean {
  return settings.action !== "mirror" && settings.method === "fill";
}

/**
 * The values of the dialog checked, in the units `units`: „Anzahl“ a whole number from 1
 * (also a sum, see {@link parseNumber}), the spacing of Füllen a length (in the length unit)
 * or for Drehen an angle in degrees, greater than 0. A mirroring makes exactly one copy, so
 * with Spiegeln neither field counts.
 */
export function checkedMultiplication(
  settings: MultiplySettings,
  units: ProjectUnits,
): CheckedMultiplication {
  const { action, method } = settings;
  let count = 1;
  let countRefusal: string | null = null;
  if (usesCount(settings)) {
    const typed = parseNumber(settings.count);
    if (typed === null || !Number.isInteger(typed) || typed < 1) {
      countRefusal = "Die Anzahl muss eine ganze Zahl ab 1 sein.";
    } else {
      count = typed;
    }
  }
  let spacing = 0;
  let spacingRefusal: string | null = null;
  if (usesSpacing(settings)) {
    const typed =
      action === "rotate" ? parseNumber(settings.spacing) : parseLength(settings.spacing, units);
    if (typed === null || !(typed > 0)) {
      spacingRefusal =
        action === "rotate"
          ? "Der Winkel muss größer als 0 sein."
          : "Der Abstand muss größer als 0 sein.";
    } else {
      spacing = typed;
    }
  }
  return {
    multiplication:
      countRefusal === null && spacingRefusal === null ? { action, method, count, spacing } : null,
    countRefusal,
    spacingRefusal,
  };
}

/** A row as the kernel takes it: the step of each copy and how many copies. */
export interface Row {
  readonly step: Transformation;
  readonly copies: number;
}

/**
 * The row `multiplication` makes of the transformation `whole` clicked or typed, from the
 * start to the target: with Abstand `count` copies of `whole` as the step; with Verteilen
 * `count` copies of the `count`-th part of it, so the last lies on the target; with Füllen
 * steps of the spacing in the direction of `whole`, as many as fit up to the target (none
 * for a target on the start). A mirroring makes one copy at the axis.
 */
export function rowOf(multiplication: Multiplication, whole: Transformation): Row {
  if (whole.kind === "mirror") {
    return { step: whole, copies: 1 };
  }
  const { method, count, spacing } = multiplication;
  if (method === "spacing") {
    return { step: whole, copies: count };
  }
  if (method === "distribute") {
    return { step: scaled(whole, 1 / count), copies: count };
  }
  const size = magnitude(whole);
  if (size === 0) {
    return { step: whole, copies: 0 };
  }
  // A rest of floating point arithmetic does not cost a copy, e.g. 0.9 / 0.3.
  return { step: scaled(whole, spacing / size), copies: Math.floor(size / spacing + 1e-9) };
}

/** The transformation of each copy of `row`, the first first: the step once, twice, … */
export function rowTransformations(row: Row): readonly Transformation[] {
  return Array.from({ length: row.copies }, (_, index) => scaled(row.step, index + 1));
}

/**
 * The outlines of `entityIds` after each transformation of `row`, for the preview of the
 * row: moved, turned or mirrored; none for „Erhöhen“, which leaves the plan as it is.
 */
export function rowPreview(entityIds: readonly string[], row: Row): readonly PreviewShape[] {
  return rowTransformations(row).flatMap((transformation): PreviewShape[] => {
    switch (transformation.kind) {
      case "move":
        return [
          {
            kind: "outlines",
            entityIds: [...entityIds],
            offset: { x: transformation.offset[0], y: transformation.offset[1] },
          },
        ];
      case "rotate":
        return [
          {
            kind: "outlines",
            entityIds: [...entityIds],
            offset: { x: 0, y: 0 },
            rotation: {
              centre: { x: transformation.centre[0], y: transformation.centre[1] },
              angle: transformation.angle,
            },
          },
        ];
      case "mirror": {
        const [[startX, startY], [endX, endY]] = transformation.axis;
        return [
          {
            kind: "outlines",
            entityIds: [...entityIds],
            offset: { x: 0, y: 0 },
            mirror: { start: { x: startX, y: startY }, end: { x: endX, y: endY } },
          },
        ];
      }
      case "raise":
        return [];
    }
  });
}

/** `transformation` `factor` times over: the offset, angle or height difference; a mirroring as it is. */
function scaled(transformation: Transformation, factor: number): Transformation {
  switch (transformation.kind) {
    case "move":
      return {
        kind: "move",
        offset: [transformation.offset[0] * factor, transformation.offset[1] * factor],
      };
    case "rotate":
      return { ...transformation, angle: transformation.angle * factor };
    case "raise":
      return { kind: "raise", difference: transformation.difference * factor };
    case "mirror":
      return transformation;
  }
}

/** How far `transformation` goes: the length of the offset, the angle, the height difference. */
function magnitude(transformation: Exclude<Transformation, { kind: "mirror" }>): number {
  switch (transformation.kind) {
    case "move":
      return Math.hypot(transformation.offset[0], transformation.offset[1]);
    case "rotate":
      return Math.abs(transformation.angle);
    case "raise":
      return Math.abs(transformation.difference);
  }
}

/**
 * A mode of „Auswahl“ that lays out a row of copies after the dialog „Multiplizieren“: it
 * starts with the components `entityIds` and takes its points like the single command,
 * from the click `from` that opened the Pet Palette as its first point, or from the next
 * click without one (Strg+U).
 */
export type StartRow = (
  multiplication: Multiplication,
  entityIds: readonly string[],
  from: ViewportPointer | null,
) => void;

/**
 * Sends a row through `BackendClient` (the change „Multiplizieren“, one Undo Step for the
 * row): `row.copies` copies of `entityIds` with the step `row.step`; a row without copies
 * sends nothing. The answer goes to `handleChange`, and the copies an accepted row created
 * to `onCopied`, e.g. to select them.
 */
export function useMultiplying({
  handleChange,
  onCopied,
}: {
  handleChange: ChangeHandler;
  onCopied: (entityIds: readonly string[]) => void;
}): (entityIds: readonly string[], row: Row) => Promise<void> {
  const backend = useBackend();
  return async (entityIds, row) => {
    if (row.copies === 0) {
      return;
    }
    const result = await backend.multiplyObjects({
      entityIds: [...entityIds],
      transformation: row.step,
      copies: row.copies,
    });
    if (handleChange(result) === "accepted" && result.status === "ok") {
      onCopied(
        result.data.entries
          .filter((entry) => entry.operation === "created")
          .map((entry) => entry.entityId),
      );
    }
  };
}
