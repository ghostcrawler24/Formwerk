/*
 * The lines of windows and doors in the floor plan of the mock (#589), in detail or simplified,
 * as the core draws them (`crates/geometry`): in detail the frame and the glass of a window and
 * the jambs of a door, simplified the outline of the opening with one line for the glass; the
 * opened leaves of a door with their swing arcs in both, of a sliding door its closed leaf and
 * the way it runs. The mock draws a window undivided and without its sills, each leg of a
 * corner window for itself, an arched or round one as wide as it is at the cut plane, and of a
 * sliding door neither the dashed leaf nor its pocket.
 */

import type { SceneOpening, SceneWall, StoreyScene } from "../BackendClient";
import { facesAcrossAxis } from "../../plan/WallPlan";
import { slideTravel, slidingKind } from "./Doors";
import type { MockPlanDisplay } from "./ModelViewOptions";
import type { MockWindowParameters } from "./Openings";
import { atPlane } from "./WindowShape";

type SceneLine = StoreyScene["lines"][number];
type Points = [number, number][];
type Range = readonly [number, number];
type OpeningLine = Pick<SceneLine, "kind" | "points">;

/** Largest distance of a chord from the swing arc (metres), as in the core. */
const CHORD_TOLERANCE = 0.001;

/** The length of a dash and of a gap of a dashed swing arc (metres), as in the core. */
const ARC_DASH: Range = [0.05, 0.05];

/** How far the leaf of a sliding door stands from the face of its wall (metres), as in the core. */
const STANDOFF = 0.06;

/** The length and the half width of the head of the arrow of a sliding door (metres). */
const ARROW_HEAD: Range = [0.12, 0.05];

/**
 * The lines of `opening` with the parameters `values` in `wall`, cut at `plane` metres above
 * the floor of the wall, drawn as `display` says; none for an opening above the plane.
 */
export function openingLines(
  opening: SceneOpening,
  values: MockWindowParameters,
  wall: SceneWall,
  plane: number,
  display: MockPlanDisplay,
): OpeningLine[] {
  if (plane < opening.bottom) {
    return [];
  }
  const cut = plane < opening.top;
  const placed = cut ? atPlane(opening, plane) : opening;
  const [from, to] = placed.ends;
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  if (length === 0) {
    return [];
  }
  const direction = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  const at = (along: number, across: number): [number, number] => [
    from[0] + direction[0] * along - direction[1] * across,
    from[1] + direction[1] * along + direction[0] * across,
  ];
  const kind = cut ? ("contour" as const) : ("view" as const);
  const box = ([a0, a1]: Range, [c0, c1]: Range): Points =>
    [at(a0, c0), at(a1, c0), at(a1, c1), at(a0, c1), at(a0, c0)];
  const frame = frameAcross(opening, values, wall);
  const leaves = opening.kind === "door" ? leafLines(values, length, frame, wall, cut, at) : [];
  if (display === "simplified") {
    const outline: OpeningLine = { kind: "view", points: openingRing(placed, wall, length, at) };
    const middle = (frame[0] + frame[1]) / 2;
    const glass: OpeningLine[] =
      opening.kind === "window" && values.windowKind !== "empty"
        ? [{ kind, points: [at(0, middle), at(length, middle)] }]
        : [];
    return [outline, ...glass, ...leaves];
  }
  const gap = Number(values.installationGap ?? 0);
  if (opening.kind === "door") {
    // A sliding door has no frame.
    const width = Number(values["doorFrame.width"] ?? 0);
    const jambs: Range[] = [
      [gap, gap + width],
      [length - gap - width, length - gap],
    ];
    return [
      ...(slidingKind(values) === null
        ? jambs.map((along) => ({ kind, points: box(along, frame) }))
        : []),
      ...leaves,
    ];
  }
  if (values.windowKind === "empty") {
    return [];
  }
  const side = (key: string) => Number(values[`frame.widths.${key}`] ?? values["frame.width"] ?? 0);
  // Seen from outside on the left face the end of the wall lies to the left.
  const [start, end] = opening.exteriorSide === "right" ? ["left", "right"] : ["right", "left"];
  const inside: Range = [gap + side(start), length - gap - side(end)];
  const half = Number(values["glazing.thickness"] ?? 0) / 2;
  const middle = (frame[0] + frame[1]) / 2;
  // What the plane passes above is seen, what it passes below is not there.
  const seen = (low: number, high: number): "contour" | "view" | null =>
    opening.bottom + high <= plane ? "view" : opening.bottom + low <= plane ? "contour" : null;
  const height = opening.top - opening.bottom;
  const up: Range = [gap + side("bottom"), height - gap - side("top")];
  const parts: [Range, Range, "contour" | "view" | null][] = [
    [[gap, inside[0]], frame, seen(gap, height - gap)],
    [[inside[1], length - gap], frame, seen(gap, height - gap)],
    [inside, frame, seen(gap, up[0])],
    [inside, frame, seen(up[1], height - gap)],
    [inside, [middle - half, middle + half], seen(...up)],
  ];
  return parts.flatMap(([along, across, seenAs]) =>
    seenAs === null ? [] : [{ kind: seenAs, points: box(along, across) }],
  );
}

/**
 * The right and the left face of the frame of `opening` across the axis of `wall`, by its
 * installation position like the kernel (`inset_faces`); the faces of the wall for a wraparound
 * door frame, one plane for an empty window. The walls of the mock have no core.
 */
function frameAcross(opening: SceneOpening, values: MockWindowParameters, wall: SceneWall): Range {
  const [right, left] = facesAcrossAxis(wall);
  if (opening.kind === "door" && values["doorFrame.kind"] === "wraparound") {
    return [right, left];
  }
  const depth =
    opening.kind === "door"
      ? Number(values["doorFrame.depth"] ?? 0)
      : values.windowKind === "empty"
        ? 0
        : Number(values["frame.depth"] ?? 0);
  // Towards the interior across the axis; a door counts its left face as the exterior one.
  const inwards = opening.exteriorSide === "right" ? 1 : -1;
  const [exterior, interior] = inwards === -1 ? [left, right] : [right, left];
  const offset = Number(values.insetOffset ?? 0);
  const outer =
    values.insetReference === "exterior" || values.insetReference === "core"
      ? exterior + inwards * offset
      : values.insetReference === "interior"
        ? interior - inwards * (offset + depth)
        : (exterior + interior) / 2 + inwards * (offset - depth / 2);
  const inner = outer + inwards * depth;
  return [Math.min(outer, inner), Math.max(outer, inner)];
}

/**
 * The closed outline of `opening` between the faces of `wall`, from the right face to the left
 * one along either reveal: splayed from the middle of the wall and narrower by the rebate, like
 * the hole in the plan of the wall (`revealSides`).
 */
function openingRing(
  opening: SceneOpening,
  wall: SceneWall,
  length: number,
  at: (along: number, across: number) => [number, number],
): Points {
  const [right, left] = facesAcrossAxis(wall);
  const middle = (right + left) / 2;
  const outward = opening.exteriorSide === "right" ? -1 : 1;
  const tangent = (angle = 0) => Math.tan((angle * Math.PI) / 180);
  const [exterior, interior] = [
    tangent(opening.reveal?.exteriorAngle),
    tangent(opening.reveal?.interiorAngle),
  ];
  const straight = exterior === 0 && interior === 0;
  const inset = (across: number) => {
    const depth = (across - middle) * outward;
    return (opening.reveal?.rebateDepth ?? 0) - Math.abs(depth) * (depth > 0 ? exterior : interior);
  };
  const acrosses = straight ? [right, left] : [right, middle, left];
  const ring = [
    ...acrosses.map((across) => at(inset(across), across)),
    ...[...acrosses].reverse().map((across) => at(length - inset(across), across)),
  ];
  return [...ring, ring[0]];
}

/**
 * The leaves of a door with the parameters `values` in its opening `length` long: each opened
 * by its angle as a line from its hinge with its swing arc, the active one first, while the
 * plane cuts the door; of a sliding door the closed leaf and the arrow along the way it runs.
 */
function leafLines(
  values: MockWindowParameters,
  length: number,
  frame: Range,
  wall: SceneWall,
  cut: boolean,
  at: (along: number, across: number) => [number, number],
): OpeningLine[] {
  const swingsLeft = values.swingSide !== "right";
  const sliding = slidingKind(values);
  if (sliding !== null) {
    const thickness = Number(values["leaf.thickness"] ?? 0);
    const overlap = Number(values.overlap ?? 0);
    const [right, left] = facesAcrossAxis(wall);
    const way = values.slideTo === "right" ? 1 : -1;
    const low =
      sliding === "pocket"
        ? (right + left - thickness) / 2
        : swingsLeft
          ? left + STANDOFF
          : right - STANDOFF - thickness;
    // Into the wall it closes against the far edge of the opening (#443).
    const [a0, a1] = [
      sliding === "pocket" && way === 1 ? 0 : -overlap,
      sliding === "pocket" && way === -1 ? length : length + overlap,
    ];
    const high = low + thickness;
    const leaf: OpeningLine = {
      kind: cut ? "contour" : "view",
      points: [at(a0, low), at(a1, low), at(a1, high), at(a0, high), at(a0, low)],
    };
    if (!cut) {
      return [leaf];
    }
    const middle = low + thickness / 2;
    const start = (a0 + a1) / 2;
    const tip = start + way * slideTravel(length, overlap);
    const [head, half] = ARROW_HEAD;
    return [
      leaf,
      { kind: "symbol", points: [at(start, middle), at(tip, middle)] },
      {
        kind: "symbol",
        points: [
          at(tip - way * head, middle + half),
          at(tip, middle),
          at(tip - way * head, middle - half),
        ],
      },
    ];
  }
  if (!cut) {
    return [];
  }
  const border = Number(values.installationGap ?? 0) + Number(values["doorFrame.width"] ?? 0);
  const between = length - 2 * border;
  const active =
    values.doorKind === "double" ? between * Number(values.activeLeafShare ?? 0.5) : between;
  // The hinge of the active leaf at its jamb, that of the standing one at the other jamb.
  const hinges = [
    { hinge: border, closing: 1 },
    { hinge: length - border, closing: -1 },
  ];
  if (values.hingeSide === "right") {
    hinges.reverse();
  }
  const [face, opened] = swingsLeft ? [frame[1], 1] : [frame[0], -1];
  const angle = (Number(values["swingSymbol.angle"] ?? 90) * Math.PI) / 180;
  return [active, between - active].flatMap((radius, index): OpeningLine[] => {
    if (radius < 1e-6) {
      return [];
    }
    const { hinge, closing } = hinges[index];
    const point = (turned: number) =>
      at(
        hinge + closing * radius * Math.cos(turned),
        face + opened * radius * Math.sin(turned),
      );
    const step = 2 * Math.acos(Math.max(1 - CHORD_TOLERANCE / radius, -1));
    const arc = arcPieces(values["swingSymbol.arc"], angle, radius).map(([start, end]) => {
      const count = Math.max(Math.ceil((start - end) / step), 1);
      return {
        kind: "symbol" as const,
        points: Array.from({ length: count + 1 }, (_, chord) =>
          point(start + ((end - start) * chord) / count),
        ),
      };
    });
    return [{ kind: "symbol", points: [at(hinge, face), point(angle)] }, ...arc];
  });
}

/** The pieces of a swing arc drawn as `arc` says, from and to an angle, from the opened leaf on. */
function arcPieces(arc: MockWindowParameters[string], angle: number, radius: number): Range[] {
  if (arc === "none") {
    return [];
  }
  if (arc !== "dashed") {
    return [[angle, 0]];
  }
  const [dash, gap] = ARC_DASH.map((length) => length / radius);
  const pieces: Range[] = [];
  for (let from = angle; from > 1e-12; from -= dash + gap) {
    pieces.push([from, Math.max(from - dash, 0)]);
  }
  return pieces;
}
