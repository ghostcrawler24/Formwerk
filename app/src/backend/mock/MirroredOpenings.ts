/*
 * What mirroring does to a window or door in the mock, like the kernel
 * (`component/opening/mirror.rs`): once for „Links/rechts spiegeln“ (#342) and for „Spiegeln“ of
 * its wall (#654).
 */

import type { ParameterSetting, ParameterValue, SceneOpening, SceneWall } from "../BackendClient";
import { roundCoordinate, wallLength } from "../../plan/WallPlan";
import { doorKind } from "./Doors";
import type { MockProjectState } from "./MockProject";
import type { MockWindowParameters } from "./Openings";
import { typeValues } from "./OpeningTypes";

/** `left` for `right` and `right` for `left`. */
export function otherSide(side: ParameterValue | null | undefined): "left" | "right" {
  return side === "right" ? "left" : "right";
}

/** The rows of the table `key` of `values`, `[]` if it has none. */
function rowsOf(values: MockWindowParameters, key: string): ParameterSetting[][] {
  const rows = values[key];
  return Array.isArray(rows) ? rows : [];
}

/** The mullions `key` of `values` in a frame `frameWidth` wide, mirrored left to right. */
function mirroredMullions(
  values: MockWindowParameters,
  key: string,
  frameWidth: number,
): ParameterSetting[][] {
  return rowsOf(values, key)
    .map((row) =>
      row
        .filter((cell) => cell.key === "position" || cell.key === "width")
        .map((cell) =>
          cell.key === "position"
            ? { ...cell, value: roundCoordinate(frameWidth - Number(cell.value ?? 0)) }
            : cell,
        ),
    )
    .reverse();
}

/**
 * The settings that mirror the opening with the own and type values `values`, `width` wide, left
 * to right: the hinge side of a door, of a sliding door, which has none, its direction (#442); of
 * a window the frame widths of the left and right side while they are per side, and with a
 * division the mullions, the same distance from the right edge of the frame as from the left
 * (ascending again), and the fields of every row, which swap places and hinge. None for a window
 * without either.
 */
export function mirroringSettings(
  opening: Pick<SceneOpening, "kind" | "width" | "hingeSide">,
  values: MockWindowParameters,
): ParameterSetting[] {
  if (opening.kind === "door") {
    return doorKind(values) === "sliding"
      ? [{ key: "slideTo", value: otherSide(values.slideTo) }]
      : [{ key: "hingeSide", value: otherSide(opening.hingeSide) }];
  }
  const settings: ParameterSetting[] = [];
  if (values["frame.sides"] === "perSide") {
    settings.push(
      { key: "frame.widths.left", value: values["frame.widths.right"] ?? null },
      { key: "frame.widths.right", value: values["frame.widths.left"] ?? null },
    );
  }
  if (values.division === true) {
    // The own leg of a corner window has a gap at the wall only, it runs up to the corner.
    const gaps = values.corner === true ? 1 : 2;
    const frameWidth = opening.width - gaps * Number(values.installationGap ?? 0.01);
    const mullions = mirroredMullions(values, "division.mullions", frameWidth);
    if (mullions.length > 0) {
      settings.push({ key: "division.mullions", value: mullions });
    }
    const perRow = mullions.length + 1;
    const fields = rowsOf(values, "division.fields");
    const mirrored = fields.flatMap((_, start) =>
      start % perRow === 0 ? fields.slice(start, start + perRow).reverse() : [],
    );
    if (mirrored.length > 0) {
      settings.push({
        key: "division.fields",
        value: mirrored.map((field) =>
          field
            .filter((cell) => cell.key === "operation" || cell.key === "hinge")
            .map((cell) =>
              cell.key === "hinge" && cell.value !== null
                ? { ...cell, value: otherSide(cell.value) }
                : cell,
            ),
        ),
      });
    }
  }
  // What is the same on the left and on the right stays as it stands.
  return settings.filter(({ key, value }) => comparable(value) !== comparable(values[key]));
}

/** `value` for comparing: the columns of a table that have a value, in one order. */
function comparable(value: ParameterValue | null | undefined): string {
  return JSON.stringify(
    Array.isArray(value)
      ? value.map((row) =>
          row
            .filter((cell) => cell.key !== "row" && cell.value !== null)
            .map((cell) => [cell.key, cell.value] as const)
            .sort(([a], [b]) => a.localeCompare(b)),
        )
      : (value ?? null),
  );
}

/**
 * The own values `own` of an opening of `kind` without those of `keys` that are the value of its
 * type: mirrored back it reads them from the type again, like in the kernel.
 */
export function withoutRepeatedTypeValues(
  state: MockProjectState,
  kind: SceneOpening["kind"],
  own: MockWindowParameters,
  keys: readonly string[],
): MockWindowParameters {
  const ofType = typeValues(state.attributes, kind, own.typeRef);
  return Object.fromEntries(
    Object.entries(own).filter(
      ([key, value]) =>
        !(keys.includes(key) && key in ofType && comparable(value) === comparable(ofType[key])),
    ),
  );
}

/**
 * The opening `opening` of `state` once its wall `wall` (as it was) is mirrored, with its own
 * values, if it has some: mirrored itself, its centre from the new start of the wall, and the
 * corner of a corner window at the other end, the mullions of its second leg mirrored too.
 */
export function mirroredWithWall(
  state: MockProjectState,
  opening: SceneOpening,
  wall: SceneWall,
): { opening: SceneOpening; own: MockWindowParameters | undefined } {
  const own = state.parameters.get(opening.entityId);
  const values = { ...typeValues(state.attributes, opening.kind, own?.typeRef), ...own };
  const settings = mirroringSettings(opening, values);
  const end = opening.corner?.end === "start" ? "end" : "start";
  if (values.corner === true) {
    settings.push({ key: "corner.end", value: end });
    const legWidth = Number(values["corner.legWidth"] ?? opening.corner?.legWidth ?? 1);
    const frameWidth = legWidth - Number(values.installationGap ?? 0.01);
    const mullions = mirroredMullions(values, "corner.division.mullions", frameWidth);
    if (mullions.length > 0) {
      settings.push({ key: "corner.division.mullions", value: mullions });
    }
  }
  const sides = settings.find(({ key }) => key === "hingeSide");
  return {
    opening: {
      ...opening,
      centerDistance: roundCoordinate(wallLength(wall) - opening.centerDistance),
      ...(sides === undefined ? {} : { hingeSide: otherSide(opening.hingeSide) }),
      ...(opening.corner == null ? {} : { corner: { ...opening.corner, end } }),
    },
    own:
      own === undefined && settings.every(({ key }) => key === "hingeSide")
        ? undefined
        : withoutRepeatedTypeValues(
            state,
            opening.kind,
            { ...own, ...Object.fromEntries(settings.map(({ key, value }) => [key, value])) },
            settings.map(({ key }) => key),
          ),
  };
}
