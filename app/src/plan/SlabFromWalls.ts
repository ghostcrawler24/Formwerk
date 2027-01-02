/*
 * „Decke aus Wänden“ (#317, Zauberstab) in plan: the area round a point that walls enclose,
 * along their inner faces, their outer faces or their axes, by the same rules as the Project
 * Kernel (`crates/project-kernel/src/slab_from_walls.rs`); change both together. Each wall is
 * its footprint, its faces at an end connected to exactly one end of another wall (L corner)
 * run on to where they meet the faces of the partner; the holes of the union of the footprints
 * are the areas between the walls. The axes make their own areas. The mock of the backend
 * makes the slab or the cut-out of the magic wand with it.
 */

import { PLANE_TOLERANCE } from "./Plane";
import {
  arcOf,
  enclosesPoint,
  enclosure,
  reversed,
  ringPolyline,
  signedArea,
  unionAll,
  type Piece,
  type Vertex,
} from "./Polygon";
import { axisArc, leftAtEnds, pointBeside, roundCoordinate, wallLength, type PlanWall, type WallEnd } from "./WallPlan";

type Corner = readonly [number, number];

/** Which edges of the walls the outline follows: inner faces, outer faces or axes. */
export type WallEdge = "inside" | "outside" | "axis";

/** A wall as the magic wand needs it: its plan, its ID and the wall ends its ends are connected to. */
export interface WandWall extends PlanWall {
  readonly entityId: string;
  readonly connections: {
    readonly start: readonly { readonly wallId: string; readonly end: WallEnd }[];
    readonly end: readonly { readonly wallId: string; readonly end: WallEnd }[];
  };
}

/** The outline of the area, or why there is none, in the kernel's words. */
export type EnclosedArea =
  | { readonly kind: "area"; readonly outline: Vertex[] }
  | { readonly kind: "none"; readonly reason: string };

const add = (a: Corner, b: Corner): Corner => [a[0] + b[0], a[1] + b[1]];
const sub = (a: Corner, b: Corner): Corner => [a[0] - b[0], a[1] - b[1]];
const scale = (a: Corner, factor: number): Corner => [a[0] * factor, a[1] * factor];
const cross = (a: Corner, b: Corner): number => a[0] * b[1] - a[1] * b[0];
const dot = (a: Corner, b: Corner): number => a[0] * b[0] + a[1] * b[1];
const distance = (a: Corner, b: Corner): number => Math.hypot(a[0] - b[0], a[1] - b[1]);

/**
 * The outline of the area round `point` that `walls` (those of one Storey, `storeyId`) enclose
 * along `edge`, like `enclosed_area` of the kernel: counter-clockwise from its corner at the
 * bottom left, rounded to 1e-9 m; or the kernel's reason why there is none.
 */
export function enclosedArea(
  walls: readonly WandWall[],
  storeyId: string,
  point: Corner,
  edge: WallEdge,
): EnclosedArea {
  const [x, y] = point;
  if (!(Number.isFinite(x) && Number.isFinite(y))) {
    return { kind: "none", reason: `the point of the magic wand must be finite, not (${x}, ${y})` };
  }
  const plans = walls.flatMap((wall) => planOf(wall) ?? []);
  const none: EnclosedArea = {
    kind: "none",
    reason: `the walls of ${storeyId} enclose no area round the point (${x}, ${y})`,
  };
  if (edge === "axis") {
    const area = enclosure(
      plans.map((wall) => axisPiece(wall)),
      point,
    );
    return area === null ? none : { kind: "area", outline: fromBottomLeft(area) };
  }
  const footprints = plans.flatMap((wall) => {
    const ring = footprint(wall, plans);
    return ring === null ? [] : [ring];
  });
  if (footprints.some((ring) => enclosesPoint(ring, point))) {
    return { kind: "none", reason: `the point (${x}, ${y}) lies in a wall` };
  }
  const union = unionAll(footprints);
  const smallest = (hole: boolean): Vertex[] | null =>
    union
      .filter((ring) => signedArea(ring) < 0 === hole && enclosesPoint(ring, point))
      .reduce<Vertex[] | null>(
        (least, ring) =>
          least === null || Math.abs(signedArea(ring)) < Math.abs(signedArea(least)) ? ring : least,
        null,
      );
  const hole = smallest(true);
  const area = hole === null ? null : edge === "inside" ? hole : smallest(false);
  return area === null ? none : { kind: "area", outline: fromBottomLeft(area) };
}

/**
 * The footprint of `wall` with its L corners joined to the walls of `walls`, its arcs as chords;
 * `null` for a wall without one.
 */
export function joinedFootprint(
  wall: WandWall,
  walls: ReadonlyMap<string, WandWall>,
): [number, number][] | null {
  const plan = planOf(wall);
  if (plan === null) {
    return null;
  }
  const { start, end } = wall.connections;
  const partners = [...start, ...end].flatMap(({ wallId }) => {
    const partner = walls.get(wallId);
    return partner === undefined ? [] : (planOf(partner) ?? []);
  });
  const ring = footprint(plan, partners);
  return ring === null ? null : ringPolyline(ring);
}

/** The ring `vertices` counter-clockwise from its corner at the bottom left, rounded to 1e-9 m. */
function fromBottomLeft(vertices: readonly Vertex[]): Vertex[] {
  const ring = signedArea(vertices) < 0 ? reversed(vertices) : [...vertices];
  const rounded = ring.map(({ point, bulge }) => ({
    point: [roundCoordinate(point[0]), roundCoordinate(point[1])] as const,
    bulge,
  }));
  let first = 0;
  rounded.forEach(({ point }, index) => {
    const least = rounded[first].point;
    if (point[1] < least[1] || (point[1] === least[1] && point[0] < least[0])) {
      first = index;
    }
  });
  return [...rounded.slice(first), ...rounded.slice(0, first)];
}

/** A wall in plan, as the magic wand sees it. */
interface Plan {
  readonly wall: WandWall;
  /** Signed angle the axis sweeps, positive counter-clockwise (radians); 0 straight. */
  readonly sweep: number;
  /** Distances of the right and the left long face from the axis, towards its left. */
  readonly faces: readonly [number, number];
}

/** A long face continued without end: a line or a circle. */
type Face =
  | { readonly kind: "line"; readonly point: Corner; readonly direction: Corner }
  | { readonly kind: "circle"; readonly centre: Corner; readonly radius: number };

/** The plan of `wall`; `null` for an axis of length zero or an arc face without radius. */
function planOf(wall: WandWall): Plan | null {
  const [start, end] = wall.axis;
  if (distance(start, end) <= PLANE_TOLERANCE) {
    return null;
  }
  const arc = axisArc(wall);
  const faces: [number, number] = [wall.referenceOffset - wall.thickness, wall.referenceOffset];
  if (arc !== null && faces.some((across) => radiusAcross(arc.radius, arc.sweep, across) <= PLANE_TOLERANCE)) {
    return null;
  }
  return { wall, sweep: arc === null ? 0 : arc.sweep, faces };
}

function radiusAcross(radius: number, sweep: number, across: number): number {
  return radius - Math.sign(sweep) * across;
}

function axisPiece({ wall, sweep }: Plan): Piece {
  const [from, to] = wall.axis;
  return { from, to, arc: arcOf(from, to, Math.tan(sweep / 4)) };
}

function leftAt({ wall }: Plan, end: WallEnd): Corner {
  const left = leftAtEnds(wall)[end === "start" ? 0 : 1];
  return [left.x, left.y];
}

function corner(plan: Plan, end: WallEnd, across: number): Corner {
  const { wall } = plan;
  if (plan.sweep === 0) {
    return add(wall.axis[end === "start" ? 0 : 1], scale(leftAt(plan, end), across));
  }
  return pointBeside(wall, wallLength(wall) * (end === "start" ? 0 : 1), across);
}

function face({ wall }: Plan, across: number): Face {
  const arc = axisArc(wall);
  if (arc !== null) {
    return {
      kind: "circle",
      centre: [arc.centre.x, arc.centre.y],
      radius: radiusAcross(arc.radius, arc.sweep, across),
    };
  }
  const [start, end] = wall.axis;
  const left = leftAtEnds(wall)[0];
  return { kind: "line", point: add(start, scale([left.x, left.y], across)), direction: sub(end, start) };
}

/**
 * The corners of the right and the left face of `plan` at `end`: where they meet the faces of
 * the one wall its end is connected to (L corner); else at the end of the axis.
 */
function corners(plan: Plan, end: WallEnd, plans: readonly Plan[]): [Corner, Corner] {
  const plain: [Corner, Corner] = [corner(plan, end, plan.faces[0]), corner(plan, end, plan.faces[1])];
  const partners = plan.wall.connections[end];
  if (partners.length !== 1) {
    return plain;
  }
  const [partner] = partners;
  const other = plans.find(({ wall }) => wall.entityId === partner.wallId);
  if (other === undefined || Math.abs(cross(leftAt(plan, end), leftAt(other, partner.end))) <= PLANE_TOLERANCE) {
    return plain;
  }
  // Running on from one wall into the other keeps left and right; end to end swaps them.
  const same = end !== partner.end;
  const reach = 10 * (plan.wall.thickness + other.wall.thickness);
  const joined = (side: 0 | 1): Corner => {
    const near = plain[side];
    const otherSide = same ? side : 1 - side;
    return meeting(face(plan, plan.faces[side]), face(other, other.faces[otherSide]))
      .filter((point) => distance(point, near) <= reach)
      .reduce<Corner>(
        (best, point) => (best === near || distance(point, near) < distance(best, near) ? point : best),
        near,
      );
  };
  return [joined(0), joined(1)];
}

/**
 * The footprint of `plan` with its L corners joined: on the right face from start to end, across
 * the end, back on the left face, across the start; `null` if an arc face runs the wrong way.
 */
function footprint(plan: Plan, plans: readonly Plan[]): Vertex[] | null {
  const [rightStart, leftStart] = corners(plan, "start", plans);
  const [rightEnd, leftEnd] = corners(plan, "end", plans);
  const right = bulge(plan, rightStart, rightEnd);
  const left = bulge(plan, leftStart, leftEnd);
  if (right === null || left === null) {
    return null;
  }
  return [
    { point: rightStart, bulge: right },
    { point: rightEnd, bulge: 0 },
    { point: leftEnd, bulge: -left + 0 },
    { point: leftStart, bulge: 0 },
  ];
}

/** The bulge of the face of `plan` from `from` to `to`: 0 straight, else that of its arc the way the axis turns. */
function bulge(plan: Plan, from: Corner, to: Corner): number | null {
  const arc = axisArc(plan.wall);
  if (arc === null) {
    return 0;
  }
  const angle = (point: Corner) => Math.atan2(point[1] - arc.centre.y, point[0] - arc.centre.x);
  let sweep = angle(to) - angle(from);
  while (sweep - plan.sweep > Math.PI) {
    sweep -= 2 * Math.PI;
  }
  while (plan.sweep - sweep > Math.PI) {
    sweep += 2 * Math.PI;
  }
  return sweep * plan.sweep > 0 ? Math.tan(sweep / 4) : null;
}

/** Where the faces `a` and `b` meet, like `meeting` of the kernel with `plane.rs`. */
function meeting(a: Face, b: Face): Corner[] {
  if (a.kind === "line" && b.kind === "line") {
    const lengths = Math.hypot(...a.direction) * Math.hypot(...b.direction);
    const denominator = cross(a.direction, b.direction);
    if (Number.isNaN(denominator) || Math.abs(denominator) <= PLANE_TOLERANCE * lengths) {
      return [];
    }
    const share = cross(sub(b.point, a.point), b.direction) / denominator;
    return Number.isFinite(share) ? [add(a.point, scale(a.direction, share))] : [];
  }
  if (a.kind === "circle" && b.kind === "circle") {
    const gap = distance(a.centre, b.centre);
    if (!(gap >= PLANE_TOLERANCE && Number.isFinite(gap))) {
      return [];
    }
    const along = (a.radius * a.radius - b.radius * b.radius + gap * gap) / (2 * gap);
    const heightSquared = a.radius * a.radius - along * along;
    if (Number.isNaN(heightSquared) || heightSquared < -PLANE_TOLERANCE) {
      return [];
    }
    const height = Math.sqrt(Math.max(heightSquared, 0));
    const unit = scale(sub(b.centre, a.centre), 1 / gap);
    const foot = add(a.centre, scale(unit, along));
    const left: Corner = [-unit[1], unit[0]];
    return [add(foot, scale(left, height)), add(foot, scale(left, -height))];
  }
  const [line, circle] = a.kind === "line" ? [a, b as Face & { kind: "circle" }] : [b as Face & { kind: "line" }, a];
  const span = Math.hypot(...line.direction);
  if (!(span > 0 && Number.isFinite(span))) {
    return [];
  }
  const unit = scale(line.direction, 1 / span);
  const toCentre = sub(circle.centre, line.point);
  const foot = dot(toCentre, unit);
  const beside = cross(unit, toCentre);
  const halfChordSquared = circle.radius * circle.radius - beside * beside;
  if (Number.isNaN(halfChordSquared) || halfChordSquared < -PLANE_TOLERANCE) {
    return [];
  }
  const halfChord = Math.sqrt(Math.max(halfChordSquared, 0));
  return [foot - halfChord, foot + halfChord].map((at) => add(line.point, scale(unit, at)));
}
