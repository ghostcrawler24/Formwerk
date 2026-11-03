import type { SceneSlab, SceneSlope, SlabSlopeEdit, SlopeOperation } from "../../BackendClient";
import { unitDirection } from "../../../plan/SlopeArrow";
import { roundCoordinate } from "../../../plan/WallPlan";
import { blockedBy, changedTo, invalid, type MockChange, type MockOutcome } from "../MockProject";
import { slabSlopeErrors } from "../SlabSlopes";
import { slabsOf } from "../Slabs";

/**
 * „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ (#314) like
 * the core: the operation of `edit` on the slope arrows of its slab, which the mock keeps in
 * the scene data of the slab (`slopes`, left out without one). Coordinates are rounded to
 * 1e-9, a direction scaled to unit length; „Gefälle setzen“ without an index adds the arrow at
 * the end, with one it replaces that arrow. The kernel's invalid changes come in its wording
 * and order; a layer the slab lacks and a second slope block it (see `slopeErrors`). The mesh
 * stays flat: the mock builds no body in slope.
 */
export function editSlabSlope({ slabId, operation }: SlabSlopeEdit): MockChange {
  return (state) => {
    const slab = state.project.scenes
      .flatMap(slabsOf)
      .find((candidate) => candidate.entityId === slabId);
    if (slab === undefined) {
      return invalid(`invalid change: ${slabId} is no slab`);
    }
    const slopes = edited(slabId, slab.slopes ?? [], operation);
    if (!Array.isArray(slopes)) {
      return slopes;
    }
    const errors = slabSlopeErrors(state, slabId, slopes);
    if (errors.length > 0) {
      return blockedBy(errors);
    }
    const changed = (candidate: SceneSlab): SceneSlab => {
      if (candidate.entityId !== slabId) {
        return candidate;
      }
      const { slopes: _before, ...rest } = candidate;
      return slopes.length === 0 ? rest : { ...rest, slopes };
    };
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
 * `slopes`, the arrows of the slab `slabId`, after `operation`, or the kernel's error: an
 * index without an arrow, a direction without length, a negative slope or a number that is
 * not finite, checked in the kernel's order.
 */
function edited(
  slabId: string,
  slopes: readonly SceneSlope[],
  operation: SlopeOperation,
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
