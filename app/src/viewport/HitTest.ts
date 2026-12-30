/*
 * The hit test of the floor plan: what lies under a point, from plain shapes, the point and
 * the scale of the view, and what a rectangle of a drag finds. It knows neither three.js nor
 * the DOM; the viewport hands it the walls and the bodies of its scene and reports what it
 * finds. A new kind of component, e.g. the slab, adds its polygons as bodies; the points and
 * edges of the rings of a slab are hotspots like the ends and reference line of a wall (#309), and
 * so are the points of the Walking Line of a stair, the line itself and its edges (#610).
 */

import {
  AREA_TOLERANCE,
  distance,
  dot,
  onSegment,
  orientation,
  type Point,
} from "../plan/Plane";
import {
  WALL_ENDS,
  alongAndAcross,
  axisPoint,
  facesAcrossAxis,
  pointBeside,
} from "../plan/WallPlan";
import { slopeArrowTip } from "../plan/SlopeArrow";
import { ringPieces, type Piece } from "../plan/Polygon";
import type { StairEdge } from "../plan/StairLayout";
import type {
  ProjectPoint,
  ViewportHotspot,
  ViewportRing,
  ViewportRingPoint,
  ViewportSlab,
  ViewportWall,
} from "./ViewportTypes";

/** A click as close as this to an end point of an axis, in px on the screen, hits it. */
export const HOTSPOT_PIXELS = 6;
/**
 * A click as close as this to the reference line of a wall, in px on the screen, between its
 * ends, hits the line: a narrow strip around the line shown, so that beside it is the body.
 */
export const REFERENCE_LINE_PIXELS = 3;
/**
 * A click beside every display mesh as close as this to a long edge of a wall, in px on the
 * screen, hits its body: the edge drawn belongs to it. The long edge that is the reference
 * line has the strip of {@link REFERENCE_LINE_PIXELS} instead.
 */
export const EDGE_PIXELS = 3;
/**
 * A click as close as this to the shaft of a slope arrow of a slab (#314), in px on the
 * screen, hits the arrow: a strip around the thin line drawn.
 */
export const SLOPE_ARROW_PIXELS = 4;

/**
 * What a click can hit of a component, seen from above: a polygon in the plane z = 0, e.g. an
 * outline of the floor plan's cut, or the triangles of a display mesh.
 */
export type HitBody =
  | {
      readonly kind: "polygon";
      readonly entityId: string;
      /** The closed polygon, `[x, y]` in metres, its corners without repeating the first. */
      readonly points: readonly (readonly [number, number])[];
    }
  | {
      readonly kind: "mesh";
      readonly entityId: string;
      /** Vertex positions as consecutive x, y, z. */
      readonly positions: ArrayLike<number>;
      /** Every three indices into the vertices form one triangle. */
      readonly indices: ArrayLike<number>;
    };

/** A stair in plan with the hotspots a click can hit (#610): its Walking Line and its edges. */
export interface HitStair {
  readonly entityId: string;
  readonly walkingLine: readonly (readonly [number, number])[];
  readonly edges: readonly StairEdge[];
  /**
   * Whether its Walking Line can get a turn: that of a spiral stair (#611), from the Antritt to
   * the centre, cannot, and a click on it hits nothing.
   */
  readonly bends?: boolean;
}

/** The shapes of a scene the hit test looks at. */
export interface HitShapes {
  /** The walls in plan whose hotspots a click can hit: those the view shows. */
  readonly walls: readonly ViewportWall[];
  /**
   * The slabs in plan whose points and edges (#309) and slope arrows (#314) a click can
   * hit: those the view shows.
   */
  readonly slabs?: readonly ViewportSlab[];
  /** The stairs in plan whose Walking Line and edges (#610) a click can hit: those shown. */
  readonly stairs?: readonly HitStair[];
  /** The bodies, in the order of the scene. */
  readonly bodies: readonly HitBody[];
}

/** What lies under a point, see {@link hitTest}. */
export interface Hit {
  /** The component hit first, or none. */
  readonly entityId: string | null;
  readonly hotspots: ViewportHotspot[];
  /** All components under the point, the one hit first in front. */
  readonly entityIds: string[];
}

/**
 * What a click at `point` hits at the scale `pixelsPerMetre`: the topmost component, or none,
 * every hotspot there: end points, reference lines, Walking Lines, the edges of slabs and stairs,
 * the shafts of slope arrows and the bodies,
 * a body under the point or else a long edge beside it, and all components there, see
 * `ViewportOptions.onPick`. Among
 * bodies one above the other the highest comes first, among bodies at the same height (all
 * polygons) the first in the scene.
 */
export function hitTest(shapes: HitShapes, point: ProjectPoint, pixelsPerMetre: number): Hit {
  const under = bodiesAt(shapes.bodies, point);
  const beside = besideEdges(shapes.walls, point, EDGE_PIXELS / pixelsPerMetre);
  const bodies = under.length > 0 ? under : beside;
  const slabs = shapes.slabs ?? [];
  const stairs = shapes.stairs ?? [];
  const hotspots = [
    ...endpoints(shapes.walls, point, HOTSPOT_PIXELS / pixelsPerMetre),
    ...slabVertices(slabs, point, HOTSPOT_PIXELS / pixelsPerMetre),
    ...walkingLinePoints(stairs, point, HOTSPOT_PIXELS / pixelsPerMetre),
    ...referenceLinesAt(shapes.walls, point, REFERENCE_LINE_PIXELS / pixelsPerMetre),
    ...walkingLinesAt(stairs, point, REFERENCE_LINE_PIXELS / pixelsPerMetre),
    ...slabEdges(slabs, point, HOTSPOT_PIXELS / pixelsPerMetre, EDGE_PIXELS / pixelsPerMetre),
    ...stairEdgesAt(stairs, point, EDGE_PIXELS / pixelsPerMetre),
    ...slopeArrowsAt(shapes.slabs ?? [], point, SLOPE_ARROW_PIXELS / pixelsPerMetre),
    ...slopeDividersAt(shapes.slabs ?? [], point, SLOPE_ARROW_PIXELS / pixelsPerMetre),
    ...bodies.map((entityId): ViewportHotspot => ({ kind: "body", entityId })),
  ];
  return {
    entityId: bodies[0] ?? null,
    hotspots,
    entityIds: [
      ...new Set([...under, ...beside, ...hotspots.map((hotspot) => hotspot.entityId)]),
    ],
  };
}

/**
 * Which components the rectangle `corners` of a drag finds, in the order of the scene: those
 * a body of which it touches, seen from above, overlapping it or meeting its edge, and those
 * whose bodies it contains completely, every corner in it or on its edge. See `ViewportDrag`.
 */
export function hitInRectangle(
  bodies: readonly HitBody[],
  corners: readonly [ProjectPoint, ProjectPoint],
): { entityIds: string[]; containedEntityIds: string[] } {
  const [a, b] = corners;
  const box: Box = {
    min: { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y) },
    max: { x: Math.max(a.x, b.x), y: Math.max(a.y, b.y) },
  };
  const idsOf = (some: readonly HitBody[]) => new Set(some.map((body) => body.entityId));
  const touched = idsOf(bodies.filter((body) => meets(body, box)));
  const outside = idsOf(
    bodies.filter((body) => !cornersOf(body).every((corner) => inBox(corner, box))),
  );
  const ids = [...idsOf(bodies)];
  return {
    entityIds: ids.filter((id) => touched.has(id)),
    containedEntityIds: ids.filter((id) => !outside.has(id)),
  };
}

/**
 * The IDs of the components whose body lies under `point`, the topmost first: the highest
 * body first, among bodies at the same height the first in the scene, except that a body of
 * exactly the same shape as one before it, e.g. a copy pasted onto its original, comes before
 * it: what is added last lies on top, and a click on the spot takes the copy.
 */
function bodiesAt(bodies: readonly HitBody[], point: Point): string[] {
  const hits: { height: number; entityId: string; shape: string; index: number }[] = [];
  for (const body of bodies) {
    const height = body.kind === "mesh" ? meshHeightAt(body, point) : polygonHeightAt(body, point);
    if (height !== null) {
      hits.push({ height, entityId: body.entityId, shape: shapeOf(body), index: hits.length });
    }
  }
  // Where the first body of each shape stands among the hits.
  const first = new Map<string, number>();
  for (const hit of hits) {
    if (!first.has(hit.shape)) {
      first.set(hit.shape, hit.index);
    }
  }
  const order = (hit: (typeof hits)[number]) => first.get(hit.shape) ?? hit.index;
  hits.sort((a, b) => b.height - a.height || order(a) - order(b) || b.index - a.index);
  return [...new Set(hits.map((hit) => hit.entityId))];
}

/** What makes two bodies the same shape: their corners, and for a mesh its triangles. */
function shapeOf(body: HitBody): string {
  return body.kind === "polygon"
    ? `p${body.points.join(";")}`
    : `m${Array.from(body.positions).join(",")}|${Array.from(body.indices).join(",")}`;
}

/** 0, the height of the polygon `body`, if `point` lies in it or on its edge; else `null`. */
function polygonHeightAt(body: Extract<HitBody, { kind: "polygon" }>, point: Point): 0 | null {
  const corners = cornersOf(body);
  let inside = false;
  for (let i = 0; i < corners.length; i += 1) {
    const [a, b] = [corners[i], corners[(i + 1) % corners.length]];
    if (onSegment(point, a, b)) {
      return 0;
    }
    // Even-odd: count the edges a ray from `point` to the right crosses.
    if (a.y > point.y !== b.y > point.y) {
      const x = a.x + ((point.y - a.y) / (b.y - a.y)) * (b.x - a.x);
      if (x > point.x) {
        inside = !inside;
      }
    }
  }
  return inside ? 0 : null;
}

/**
 * How high the topmost triangle of the mesh `body` lies over `point`, seen from above, its
 * edges included; `null` if none lies over it. A triangle seen edge-on covers nothing.
 */
function meshHeightAt(body: Extract<HitBody, { kind: "mesh" }>, point: Point): number | null {
  let top: number | null = null;
  for (const [a, b, c] of trianglesOf(body)) {
    const area = orientation(a, b, c);
    if (Math.abs(area) <= AREA_TOLERANCE) {
      continue;
    }
    // The shares of the corners opposite each edge, times the area: none below 0 inside the
    // triangle or on its edge.
    const sign = Math.sign(area);
    const shares = [orientation(b, c, point), orientation(c, a, point), orientation(a, b, point)];
    if (shares.some((share) => share * sign < -AREA_TOLERANCE)) {
      continue;
    }
    const height = (shares[0] * a.z + shares[1] * b.z + shares[2] * c.z) / area;
    top = top === null ? height : Math.max(top, height);
  }
  return top;
}

/** The end points of the axes of `walls` within `radius` of `point`, the nearest first. */
function endpoints(
  walls: readonly ViewportWall[],
  point: Point,
  radius: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const wall of walls) {
    for (const end of WALL_ENDS) {
      const [x, y] = axisPoint(wall.axis, end);
      const away = distance(point, { x, y });
      if (away <= radius) {
        found.push([away, { kind: "endpoint", entityId: wall.entityId, end }]);
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The reference lines of `walls` within `strip` of `point`, strictly between the ends of their
 * axes, the nearest first, each with `point` projected onto it.
 */
function referenceLinesAt(
  walls: readonly ViewportWall[],
  point: Point,
  strip: number,
): ViewportHotspot[] {
  const lines: [number, ViewportHotspot][] = [];
  for (const wall of walls) {
    const { along, across, length } = alongAndAcross(wall, point);
    if (along > 0 && along < length && Math.abs(across) <= strip) {
      const [x, y] = pointBeside(wall, along, 0);
      lines.push([
        Math.abs(across),
        { kind: "referenceLine", entityId: wall.entityId, point: { x, y } },
      ]);
    }
  }
  return lines.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/** The rings of `slab`, the outline first, then its cut-outs in their order. */
function ringsOf(slab: ViewportSlab): [ViewportRing, readonly ViewportRingPoint[]][] {
  return [
    [{ kind: "outline" }, slab.outline],
    ...(slab.cutouts ?? []).map(
      (cutout, index): [ViewportRing, readonly ViewportRingPoint[]] => [
        { kind: "cutout", index },
        cutout,
      ],
    ),
  ];
}

/** The points of the rings of `slabs` within `radius` of `point`, the nearest first. */
function slabVertices(
  slabs: readonly ViewportSlab[],
  point: Point,
  radius: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const slab of slabs) {
    for (const [ring, points] of ringsOf(slab)) {
      for (const [index, { point: [x, y] }] of points.entries()) {
        const away = distance(point, { x, y });
        if (away <= radius) {
          found.push([
            away,
            { kind: "vertex", entityId: slab.entityId, ring, index, point: { x, y } },
          ]);
        }
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The edges of the rings of `slabs` within `strip` of `point`, farther than `radius` from
 * their ends (there are the points), the nearest first, each with `point` projected onto it:
 * onto the line of a straight edge between its ends, onto the circle of an arc within it.
 */
function slabEdges(
  slabs: readonly ViewportSlab[],
  point: Point,
  radius: number,
  strip: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const slab of slabs) {
    for (const [ring, points] of ringsOf(slab)) {
      for (const [edge, piece] of ringPieces(points).entries()) {
        const [from, to] = [piece.from, piece.to].map(([x, y]) => ({ x, y }));
        const on = closestOnPiece(piece, point);
        const away = on === null ? Infinity : distance(point, on);
        if (
          on !== null &&
          away <= strip &&
          distance(on, from) > radius &&
          distance(on, to) > radius
        ) {
          found.push([away, { kind: "edge", entityId: slab.entityId, ring, edge, point: on }]);
        }
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/** The points of the Walking Lines of `stairs` within `radius` of `point`, the nearest first. */
function walkingLinePoints(
  stairs: readonly HitStair[],
  point: Point,
  radius: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const { entityId, walkingLine } of stairs) {
    for (const [index, [x, y]] of walkingLine.entries()) {
      const away = distance(point, { x, y });
      if (away <= radius) {
        found.push([away, { kind: "walkingLinePoint", entityId, index, point: { x, y } }]);
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The pieces of the Walking Lines of `stairs` within `strip` of `point`, strictly between their
 * ends, the nearest first, each with `point` projected onto it.
 */
function walkingLinesAt(
  stairs: readonly HitStair[],
  point: Point,
  strip: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const { entityId, walkingLine, bends = true } of stairs) {
    if (!bends) {
      continue;
    }
    for (const [segment, to] of walkingLine.slice(1).entries()) {
      const [from, end] = [walkingLine[segment], to].map(([x, y]): [number, number] => [x, y]);
      const on = closestOnPiece({ from, to: end, arc: null }, point);
      const away = on === null ? Infinity : distance(point, on);
      if (on !== null && away <= strip) {
        found.push([away, { kind: "walkingLine", entityId, segment, point: on }]);
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The edges of the runs and landings of `stairs` within `strip` of `point`, the nearest first,
 * each with `point` projected onto it.
 */
function stairEdgesAt(
  stairs: readonly HitStair[],
  point: Point,
  strip: number,
): ViewportHotspot[] {
  const found: [number, ViewportHotspot][] = [];
  for (const { entityId, edges } of stairs) {
    for (const { from, to, outwards: [x, y] } of edges) {
      const on = closestOnPiece({ from, to, arc: null }, point);
      const away = on === null ? Infinity : distance(point, on);
      if (on !== null && away <= strip) {
        found.push([away, { kind: "stairEdge", entityId, point: on, outwards: { x, y } }]);
      }
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The point of `piece` closest to `point` if it lies strictly between the ends: the foot on
 * a straight piece, the point of the circle towards `point` on an arc; else `null`.
 */
function closestOnPiece(piece: Piece, point: Point): Point | null {
  const [from, to] = [piece.from, piece.to].map(([x, y]) => ({ x, y }));
  const { arc } = piece;
  if (arc === null) {
    const along = { x: to.x - from.x, y: to.y - from.y };
    const span = dot(along, along);
    const share = span > 0 ? dot({ x: point.x - from.x, y: point.y - from.y }, along) / span : -1;
    return share > 0 && share < 1
      ? { x: from.x + share * along.x, y: from.y + share * along.y }
      : null;
  }
  const [cx, cy] = arc.centre;
  const angle = Math.atan2(point.y - cy, point.x - cx);
  // How far the angle of the point lies along the arc from its start, in its direction.
  const turned =
    ((((angle - arc.startAngle) * Math.sign(arc.sweep)) % (2 * Math.PI)) + 2 * Math.PI) %
    (2 * Math.PI);
  return turned > 0 && turned < Math.abs(arc.sweep)
    ? { x: cx + arc.radius * Math.cos(angle), y: cy + arc.radius * Math.sin(angle) }
    : null;
}

/**
 * The slope arrows of `slabs` whose shaft lies within `strip` of `point`, the nearest first
 * (#314); the head at the tip belongs to the shaft's end.
 */
function slopeArrowsAt(
  slabs: readonly ViewportSlab[],
  point: Point,
  strip: number,
): ViewportHotspot[] {
  const arrows: [number, ViewportHotspot][] = [];
  for (const slab of slabs) {
    (slab.slopes ?? []).forEach(({ start, direction }, index) => {
      const [tipX, tipY] = slopeArrowTip(start, direction);
      const away = segmentDistance(point, { x: start[0], y: start[1] }, { x: tipX, y: tipY });
      if (away <= strip) {
        arrows.push([away, { kind: "slopeArrow", entityId: slab.entityId, index }]);
      }
    });
  }
  return arrows.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/**
 * The slope dividers of `slabs` whose line lies within `strip` of `point`, the nearest first
 * (#315), by the strip of a slope arrow.
 */
function slopeDividersAt(
  slabs: readonly ViewportSlab[],
  point: Point,
  strip: number,
): ViewportHotspot[] {
  const dividers: [number, ViewportHotspot][] = [];
  for (const slab of slabs) {
    (slab.slopeDividers ?? []).forEach(({ from, to }, index) => {
      const away = segmentDistance(point, { x: from[0], y: from[1] }, { x: to[0], y: to[1] });
      if (away <= strip) {
        dividers.push([away, { kind: "slopeDivider", entityId: slab.entityId, index }]);
      }
    });
  }
  return dividers.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
}

/** How far `point` lies from the segment from `a` to `b`. */
function segmentDistance(point: Point, a: Point, b: Point): number {
  const along = { x: b.x - a.x, y: b.y - a.y };
  const squared = dot(along, along);
  const share =
    squared === 0
      ? 0
      : Math.min(1, Math.max(0, dot({ x: point.x - a.x, y: point.y - a.y }, along) / squared));
  return distance(point, { x: a.x + share * along.x, y: a.y + share * along.y });
}

/**
 * The IDs of `walls` with a long edge within `strip` of `point`, outside their body and
 * between the ends of their axis, the nearest first; the side of a long edge that is the
 * reference line is left out. For a click beside every body: the edge drawn belongs to it.
 */
function besideEdges(walls: readonly ViewportWall[], point: Point, strip: number): string[] {
  const found: [number, string][] = [];
  for (const wall of walls) {
    const { along, across, length } = alongAndAcross(wall, point);
    const [right, left] = facesAcrossAxis(wall);
    // How far outside the right and the left long face; the face it lies outside of.
    const [outsideRight, outsideLeft] = [right - across, across - left];
    const outside = Math.max(outsideRight, outsideLeft);
    const face = outsideRight > outsideLeft ? right : left;
    // A face at 0 is the reference line, which has its own strip.
    if (along >= 0 && along <= length && outside <= strip && face !== 0) {
      found.push([outside, wall.entityId]);
    }
  }
  return found.sort(([a], [b]) => a - b).map(([, entityId]) => entityId);
}

/** An upright rectangle in plan from its lower left to its upper right corner. */
interface Box {
  readonly min: Point;
  readonly max: Point;
}

/** Whether `point` lies in `box` or on its edge. */
function inBox(point: Point, box: Box): boolean {
  return (
    point.x >= box.min.x && point.x <= box.max.x && point.y >= box.min.y && point.y <= box.max.y
  );
}

/** Whether `box` overlaps `body` seen from above or meets its edge. */
function meets(body: HitBody, box: Box): boolean {
  if (body.kind === "mesh") {
    // A triangle seen edge-on is a line, which meets the box as well.
    return trianglesOf(body).some((triangle) => convexMeets(triangle, box));
  }
  // An edge in or across the box, or the box within the polygon.
  const corners = cornersOf(body);
  return (
    corners.some((corner, i) => convexMeets([corner, corners[(i + 1) % corners.length]], box)) ||
    polygonHeightAt(body, box.min) !== null
  );
}

/**
 * Whether the convex polygon through `corners` (a segment or a triangle, also one of no area)
 * overlaps `box` or meets its edge: neither an axis of the box nor one across an edge of the
 * polygon separates them.
 */
function convexMeets(corners: readonly Point[], box: Box): boolean {
  const boxCorners = [
    box.min,
    { x: box.max.x, y: box.min.y },
    box.max,
    { x: box.min.x, y: box.max.y },
  ];
  const axes = [
    { x: 1, y: 0 },
    { x: 0, y: 1 },
    ...corners.map((a, i) => {
      const b = corners[(i + 1) % corners.length];
      return { x: a.y - b.y, y: b.x - a.x };
    }),
  ];
  return axes.every((axis) => {
    const [ours, theirs] = [corners, boxCorners].map((points) =>
      points.map((point) => dot(point, axis)),
    );
    return Math.max(...ours) >= Math.min(...theirs) && Math.min(...ours) <= Math.max(...theirs);
  });
}

/** Every corner of `body`, seen from above. */
function cornersOf(body: HitBody): Point[] {
  if (body.kind === "polygon") {
    return body.points.map(([x, y]) => ({ x, y }));
  }
  return Array.from({ length: Math.floor(body.positions.length / 3) }, (_, index) =>
    vertexOf(body, index),
  );
}

/** The triangles of the mesh `body`, each as its three corners. */
function trianglesOf(
  body: Extract<HitBody, { kind: "mesh" }>,
): [Vertex, Vertex, Vertex][] {
  const triangles: [Vertex, Vertex, Vertex][] = [];
  const { indices } = body;
  for (let i = 0; i + 2 < indices.length; i += 3) {
    triangles.push([
      vertexOf(body, indices[i]),
      vertexOf(body, indices[i + 1]),
      vertexOf(body, indices[i + 2]),
    ]);
  }
  return triangles;
}

/** A corner of a mesh: where it lies in plan and how high. */
interface Vertex extends Point {
  readonly z: number;
}

function vertexOf(body: Extract<HitBody, { kind: "mesh" }>, index: number): Vertex {
  const { positions } = body;
  return { x: positions[3 * index], y: positions[3 * index + 1], z: positions[3 * index + 2] };
}
