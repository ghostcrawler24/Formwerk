import type {
  SceneSlab,
  SceneSlope,
  SceneSlopeDivider,
  SlabSlopeEdit,
  SlopeOperation,
} from "../../BackendClient";
import { unitDirection } from "../../../plan/SlopeArrow";
import { roundCoordinate } from "../../../plan/WallPlan";
import { blockedBy, changedTo, invalid, type MockChange, type MockOutcome } from "../MockProject";
import { slabSlopeErrors } from "../SlabSlopes";
import { slabsOf } from "../Slabs";

/** The operations on the slope dividers of a slab (#315). */
type DividerOperation = Extract<
  SlopeOperation,
  { kind: "setDivider" | "moveDivider" | "turnDivider" | "deleteDivider" }
>;

/**
 * „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ (#314) like
 * the core: the operation of `edit` on the slope arrows of its slab, which the mock keeps in
 * the scene data of the slab (`slopes`, left out without one). Coordinates are rounded to
 * 1e-9, a direction scaled to unit length; „Gefälle setzen“ without an index adds the arrow at
 * the end, with one it replaces that arrow. „Teilungslinie setzen“, „Teilungslinie
 * verschieben“, „Teilungslinie drehen“ and „Teilungslinie löschen“ (#315) do the same to the
 * slope dividers (`slopeDividers`). The kernel's invalid changes come in its wording and order; what the
 * kernel's validation reports blocks it (see `slopeErrors`). The mesh stays flat: the mock
 * builds no body in slope.
 */
export function editSlabSlope({ slabId, operation }: SlabSlopeEdit): MockChange {
  return (state) => {
    const slab = state.project.scenes
      .flatMap(slabsOf)
      .find((candidate) => candidate.entityId === slabId);
    if (slab === undefined) {
      return invalid(`invalid change: ${slabId} is no slab`);
    }
    const after = editedSlab(slab, operation);
    if (!("entityId" in after)) {
      return after;
    }
    const errors = slabSlopeErrors(state, after);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const changed = (candidate: SceneSlab): SceneSlab =>
      candidate.entityId === slabId ? after : candidate;
    const project = {
      ...state.project,
      scenes: state.project.scenes.map((scene) =>
        scene.slabs == null ? scene : { ...scene, slabs: scene.slabs.map(changed) },
      ),
    };
    return changedTo({ ...state, project });
  };
}

/**
 * `slab` after `operation` on its arrows or on its slope dividers, each list left out once it
 * is empty, or the kernel's error.
 */
function editedSlab(slab: SceneSlab, operation: SlopeOperation): SceneSlab | MockOutcome {
  const { slopes: _slopes, slopeDividers: _dividers, ...rest } = slab;
  const slopes = slab.slopes ?? [];
  const dividers = slab.slopeDividers ?? [];
  const kind = operation.kind;
  const edited =
    kind === "setDivider" ||
    kind === "moveDivider" ||
    kind === "turnDivider" ||
    kind === "deleteDivider"
      ? { slopes, dividers: editedDividers(slab.entityId, dividers, operation) }
      : { slopes: editedSlopes(slab.entityId, slopes, operation), dividers };
  if (!Array.isArray(edited.slopes)) {
    return edited.slopes;
  }
  if (!Array.isArray(edited.dividers)) {
    return edited.dividers;
  }
  return {
    ...rest,
    ...(edited.slopes.length === 0 ? {} : { slopes: edited.slopes }),
    ...(edited.dividers.length === 0 ? {} : { slopeDividers: edited.dividers }),
  };
}

/**
 * `dividers`, the slope dividers of the slab `slabId`, after `operation` (#315), or the
 * kernel's error: an index without a slope divider, one without length or a number that is
 * not finite, checked in the kernel's order.
 */
function editedDividers(
  slabId: string,
  dividers: readonly SceneSlopeDivider[],
  operation: DividerOperation,
): SceneSlopeDivider[] | MockOutcome {
  const missing = (index: number): MockOutcome | null =>
    index >= 0 && index < dividers.length
      ? null
      : invalid(`invalid change: ${slabId} has no slope divider ${index + 1}`);
  const notFinite = (values: readonly number[]): MockOutcome | null =>
    values.every(Number.isFinite)
      ? null
      : invalid("invalid change: the slope divider must have finite numbers");
  const after = [...dividers];
  switch (operation.kind) {
    case "setDivider": {
      const { from, to } = operation;
      const unfinite = notFinite([...from, ...to]);
      if (unfinite !== null) {
        return unfinite;
      }
      if (!(Math.hypot(to[0] - from[0], to[1] - from[1]) > 1e-9)) {
        return invalid("invalid change: the slope divider must have some length");
      }
      const gone = operation.index === null ? null : missing(operation.index);
      if (gone !== null) {
        return gone;
      }
      const divider: SceneSlopeDivider = { from: rounded(from), to: rounded(to) };
      if (operation.index === null) {
        after.push(divider);
      } else {
        after[operation.index] = divider;
      }
      return after;
    }
    case "moveDivider": {
      const refused = notFinite(operation.offset) ?? missing(operation.index);
      if (refused !== null) {
        return refused;
      }
      const [dx, dy] = operation.offset;
      const { from, to } = after[operation.index];
      after[operation.index] = {
        from: rounded([from[0] + dx, from[1] + dy]),
        to: rounded([to[0] + dx, to[1] + dy]),
      };
      return after;
    }
    case "turnDivider": {
      const { centre, to } = operation;
      const refused = notFinite([...centre, ...to]) ?? missing(operation.index);
      if (refused !== null) {
        return refused;
      }
      const divider = after[operation.index];
      const near = ([x, y]: readonly [number, number]) =>
        Math.hypot(x - centre[0], y - centre[1]) <= 1e-9;
      // The end that goes to `to`: the other one than that at the centre.
      const moved = near(divider.from) ? "to" : near(divider.to) ? "from" : null;
      if (moved === null) {
        return invalid("invalid change: the slope divider turns about one of its ends");
      }
      if (!(Math.hypot(to[0] - centre[0], to[1] - centre[1]) > 1e-9)) {
        return invalid("invalid change: the slope divider must have some length");
      }
      after[operation.index] = { ...divider, [moved]: rounded(to) };
      return after;
    }
    case "deleteDivider": {
      const refused = missing(operation.index);
      if (refused !== null) {
        return refused;
      }
      after.splice(operation.index, 1);
      return after;
    }
  }
}

/**
 * `slopes`, the arrows of the slab `slabId`, after `operation`, or the kernel's error: an
 * index without an arrow, a direction without length, a negative slope or a number that is
 * not finite, checked in the kernel's order.
 */
function editedSlopes(
  slabId: string,
  slopes: readonly SceneSlope[],
  operation: Exclude<SlopeOperation, DividerOperation>,
): SceneSlope[] | MockOutcome {
  const missing = (index: number): MockOutcome | null =>
    index >= 0 && index < slopes.length
      ? null
      : invalid(`invalid change: ${slabId} has no slope ${index + 1}`);
  const notFinite = (values: readonly number[]): MockOutcome | null =>
    values.every(Number.isFinite)
      ? null
      : invalid("invalid change: the slope must have finite numbers");
  const noLength = invalid("invalid change: the slope must have a direction of some length");
  const after = [...slopes];
  switch (operation.kind) {
    case "set": {
      const { start, direction, slope, layer } = operation.slope;
      const unfinite = notFinite([...start, slope]);
      if (unfinite !== null) {
        return unfinite;
      }
      const unit = unitDirection(direction);
      if (unit === null) {
        return noLength;
      }
      if (slope < 0) {
        return invalid("invalid change: the slope must not be negative");
      }
      const gone = operation.index === null ? null : missing(operation.index);
      if (gone !== null) {
        return gone;
      }
      const arrow: SceneSlope = {
        start: rounded(start),
        direction: rounded(unit),
        slope,
        ...(layer === null ? {} : { layer }),
      };
      if (operation.index === null) {
        after.push(arrow);
      } else {
        after[operation.index] = arrow;
      }
      return after;
    }
    case "move": {
      const refused = notFinite(operation.offset) ?? missing(operation.index);
      if (refused !== null) {
        return refused;
      }
      const arrow = after[operation.index];
      const [dx, dy] = operation.offset;
      after[operation.index] = {
        ...arrow,
        start: rounded([arrow.start[0] + dx, arrow.start[1] + dy]),
      };
      return after;
    }
    case "turn": {
      const unit = unitDirection(operation.direction);
      if (unit === null) {
        return noLength;
      }
      const gone = missing(operation.index);
      if (gone !== null) {
        return gone;
      }
      after[operation.index] = { ...after[operation.index], direction: rounded(unit) };
      return after;
    }
    case "delete": {
      const refused = missing(operation.index);
      if (refused !== null) {
        return refused;
      }
      after.splice(operation.index, 1);
      return after;
    }
  }
}

/** `[x, y]` rounded to 1e-9, like the kernel writes a point. */
function rounded([x, y]: readonly [number, number]): [number, number] {
  return [roundCoordinate(x), roundCoordinate(y)];
}
