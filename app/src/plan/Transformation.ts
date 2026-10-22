/**
 * The transformations of „Transformieren“ in plan, by the rule of the Project Kernel
 * (`Transformation` in `crates/project-kernel/src/transform.rs`): what each kind does to a
 * point, when it leaves everything where it is, how far it goes and what it is applied `n`
 * times over. The rows of „Multiplizieren“ and the mock of the backend both use it; a new kind
 * is one more case in each function here, together with the kernel.
 */

import { roundCoordinate } from "./WallPlan";

/**
 * A transformation in plan, as `Transformation` of `BackendClient` has it: „Verschieben“ by
 * `offset` ([dx, dy] in metres), „Drehen“ about `centre` by `angle` degrees
 * counter-clockwise, „Erhöhen“ by `difference` metres up and „Spiegeln“ at the line through
 * the two points of `axis`.
 */
export type PlanTransformation =
  | { kind: "move"; offset: [number, number] }
  | { kind: "rotate"; centre: [number, number]; angle: number }
  | { kind: "raise"; difference: number }
  | { kind: "mirror"; axis: [[number, number], [number, number]] };

/** A transformation that changes the plan: every one but „Erhöhen“. */
export type PlanMapping = Exclude<PlanTransformation, { kind: "raise" }>;

/** Whether `transformation` leaves every point where it is, like a rotation by 0°. */
export function isIdentity(transformation: PlanMapping): boolean {
  switch (transformation.kind) {
    case "mirror":
      return false;
    case "move":
      return transformation.offset[0] === 0 && transformation.offset[1] === 0;
    case "rotate":
      return ((transformation.angle % 360) + 360) % 360 === 0;
  }
}

/**
 * Where `transformation` takes the point (`x`, `y`) in plan, rounded to 1e-9 m like the
 * kernel (see {@link roundCoordinate}).
 */
export function transformedPoint(
  transformation: PlanMapping,
  x: number,
  y: number,
): [number, number] {
  switch (transformation.kind) {
    case "move":
      return [
        roundCoordinate(x + transformation.offset[0]),
        roundCoordinate(y + transformation.offset[1]),
      ];
    case "mirror": {
      const [[fromX, fromY], [toX, toY]] = transformation.axis;
      const [directionX, directionY] = [toX - fromX, toY - fromY];
      const along =
        ((x - fromX) * directionX + (y - fromY) * directionY) /
        (directionX * directionX + directionY * directionY);
      return [
        roundCoordinate(2 * (fromX + along * directionX) - x),
        roundCoordinate(2 * (fromY + along * directionY) - y),
      ];
    }
    case "rotate": {
      const [centreX, centreY] = transformation.centre;
      const radians = (transformation.angle * Math.PI) / 180;
      const [dx, dy] = [x - centreX, y - centreY];
      return [
        roundCoordinate(centreX + dx * Math.cos(radians) - dy * Math.sin(radians)),
        roundCoordinate(centreY + dx * Math.sin(radians) + dy * Math.cos(radians)),
      ];
    }
  }
}

/**
 * How the messages of „Transformieren“ name `transformation`, like the kernel's (`gerund`, e.g.
 * „rotating“), and the name of its Undo Step (`step`, e.g. „Drehen“).
 */
export function transformWording(transformation: PlanTransformation): {
  gerund: string;
  step: string;
} {
  switch (transformation.kind) {
    case "mirror":
      return { gerund: "mirroring", step: "Spiegeln" };
    case "move":
      return { gerund: "moving", step: "Verschieben" };
    case "raise":
      return { gerund: "raising", step: "Erhöhen" };
    case "rotate":
      return { gerund: "rotating", step: "Drehen" };
  }
}

/**
 * `transformation` `factor` times over, like the kernel for copy `factor` of a row: the
 * offset, the angle or the height difference that many times, also a part of it, e.g. the
 * step of „Verteilen“; a mirroring stays as it is.
 */
export function timesOver(transformation: PlanTransformation, factor: number): PlanTransformation {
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

/**
 * How far `transformation` goes: the length of the offset, the angle (its amount), the
 * height difference (its amount).
 */
export function magnitude(transformation: Exclude<PlanTransformation, { kind: "mirror" }>): number {
  switch (transformation.kind) {
    case "move":
      return Math.hypot(transformation.offset[0], transformation.offset[1]);
    case "rotate":
      return Math.abs(transformation.angle);
    case "raise":
      return Math.abs(transformation.difference);
  }
}
