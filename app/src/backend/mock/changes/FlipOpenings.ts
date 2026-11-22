import type { OpeningFlip, ParameterSetting, ParameterValue } from "../../BackendClient";
import { roundCoordinate } from "../../../plan/WallPlan";
import { invalid, noChange, changedTo, type MockChange, type MockProjectState } from "../MockProject";
import { doorKind } from "../Doors";
import { changeOpenings, findOpening, openingParameters } from "../OpeningSettings";

/** `left` for `right` and `right` for `left`. */
function otherSide(side: ParameterValue | null | undefined): string {
  return side === "right" ? "left" : "right";
}

/** The rows of the table `key` of a window, `[]` if it has none. */
function rowsOf(values: Record<string, ParameterValue | null | undefined>, key: string) {
  const rows = values[key];
  return Array.isArray(rows) ? (rows as ParameterSetting[][]) : [];
}

/** The number of the cell `column` of `row`, 0 if it has none. */
function numberOf(row: ParameterSetting[], column: string): number {
  const value = row.find((cell) => cell.key === column)?.value;
  return typeof value === "number" ? value : 0;
}

/**
 * The settings that mirror the window `entityId` left to right like the core: the frame widths
 * of the left and right side swap while they are per side; with a division the mullions stand
 * the same distance from the right edge of the frame as from the left (ascending again), and
 * the fields of every row swap places and hinge. None for a window without either.
 */
function mirroringSettings(state: MockProjectState, entityId: string): ParameterSetting[] {
  const values = openingParameters(state, entityId) ?? {};
  const settings: ParameterSetting[] = [];
  if (values["frame.sides"] === "perSide") {
    settings.push(
      { key: "frame.widths.left", value: values["frame.widths.right"] ?? null },
      { key: "frame.widths.right", value: values["frame.widths.left"] ?? null },
    );
  }
  if (values.division === true) {
    const frameWidth = Number(values.frameWidth);
    const mullions = rowsOf(values, "division.mullions");
    settings.push({
      key: "division.mullions",
      value: mullions
        .map((row) => [
          { key: "position", value: roundCoordinate(frameWidth - numberOf(row, "position")) },
          { key: "width", value: numberOf(row, "width") },
        ])
        .reverse(),
    });
    const perRow = mullions.length + 1;
    const fields = rowsOf(values, "division.fields");
    const mirrored: ParameterSetting[][] = [];
    for (let start = 0; start < fields.length; start += perRow) {
      mirrored.push(
        ...fields
          .slice(start, start + perRow)
          .reverse()
          .map((field) => {
            const hinge = field.find((cell) => cell.key === "hinge")?.value;
            return [
              { key: "operation", value: field.find((cell) => cell.key === "operation")?.value ?? null },
              { key: "hinge", value: hinge === undefined || hinge === null ? null : otherSide(hinge) },
            ];
          }),
      );
    }
    if (fields.length > 0) {
      settings.push({ key: "division.fields", value: mirrored });
    }
  }
  return settings;
}

/**
 * „Links/rechts spiegeln“ and „Aufschlag wechseln“ (#342) like the core: a door swaps its
 * hinge side or its swing side, a window mirrors its division with the hinge of every field;
 * it is „Einstellungen ändern“ of each opening, under a title of its own. No ID, an ID that is
 * no window or door and the swing of a window are the kernel's errors; a window with nothing to
 * mirror is no change. A change the settings do not allow (a locked Layer) blocks as there.
 */
export function flipOpenings({ entityIds, flip }: OpeningFlip): MockChange {
  return (state, numbers) => {
    if (entityIds.length === 0) {
      return invalid("invalid change: at least one opening must be flipped");
    }
    let current = state;
    let changed = false;
    for (const entityId of entityIds) {
      const found = findOpening(state, entityId);
      if (found === null) {
        return invalid(`invalid change: ${entityId} is no window or door of the project`);
      }
      if (found.opening.kind === "window" && flip === "swing") {
        return invalid(`invalid change: ${entityId} is a window, which has no swing to change`);
      }
    }
    for (const entityId of entityIds) {
      const { opening } = findOpening(current, entityId)!;
      const settings: ParameterSetting[] =
        opening.kind === "window"
          ? mirroringSettings(current, entityId)
          : flip === "hinge"
            ? doorKind(openingParameters(current, entityId)) === "sliding"
              ? // A sliding door has no hinge: mirroring swaps its direction (#442).
                [{ key: "slideTo", value: otherSide(openingParameters(current, entityId)?.slideTo) }]
              : [{ key: "hingeSide", value: otherSide(opening.hingeSide) }]
            : [{ key: "swingSide", value: otherSide(opening.swingSide) }];
      if (settings.length === 0) {
        continue;
      }
      const outcome = changeOpenings([entityId], settings)(current, numbers);
      if (outcome.status === "changed") {
        current = outcome.state;
        changed = true;
      } else if (outcome.status !== "unchanged") {
        return outcome;
      }
    }
    return changed ? changedTo(current) : noChange();
  };
}
