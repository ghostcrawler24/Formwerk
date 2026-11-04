/**
 * The symbols of the snap markers: pure data, line pieces for a kind of snap, without
 * three.js. The viewport draws them around the point of a snap marker (see
 * `PreviewDrawers.ts`).
 */

import { edges, type PlanSegment } from "./PlanGeometry";

/**
 * The corners of a circle around (`x`, `y`) with `radius`, as a polygon of twelve corners
 * for a symbol of a snap marker.
 */
function circleCorners(x: number, y: number, radius: number): [number, number][] {
  return Array.from({ length: 12 }, (_, index): [number, number] => {
    const angle = (index * Math.PI) / 6;
    return [x + radius * Math.cos(angle), y + radius * Math.sin(angle)];
  });
}

/**
 * How a kind of snap (Fangart) looks: its `name`, the hint text of its snap marker and of the
 * snap palette (e.g. „Endpunkt“), and its `symbol`, line pieces around its point, from −1 to
 * 1 for half its size. The one place for both; the drawing aid adds how to find the kind (see
 * `SNAPS` in `DrawingAid.ts`), the viewport draws the symbol (see `PreviewDrawers.ts`). A new
 * kind is a new entry here, and its type {@link SnapKind} follows.
 */
export interface SnapLook {
  readonly name: string;
  readonly symbol: readonly PlanSegment[];
}

/**
 * The look of every kind of snap: a square on a wall end, a triangle on a middle, a circle
 * with a small cross on a centre, a diamond on an intersection, the sign ⊥ on the foot of a
 * perpendicular, a circle resting on a bar on a tangent point, a cross on a reference line,
 * two parallel bars on an edge, an upright cross in a square on the user origin, a bar across
 * a line through the point for a division point, a bar with a short arrow tip for a point at
 * a distance, a small upright cross on a grid crossing, a short bar with a tick on a grid
 * line, an upright cross in an octagon on the crossing of two track lines, a short dash on a
 * track line (whose guide line shows it).
 */
export const SNAP_LOOKS = {
  endpoint: {
    name: "Endpunkt",
    symbol: edges([
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ]),
  },
  midpoint: {
    name: "Mitte",
    symbol: edges([
      [-1, -1],
      [1, -1],
      [0, 1],
    ]),
  },
  center: {
    name: "Zentrum",
    symbol: [
      ...edges(circleCorners(0, 0, 1)),
      [
        [-0.4, 0],
        [0.4, 0],
      ],
      [
        [0, -0.4],
        [0, 0.4],
      ],
    ],
  },
  intersection: {
    name: "Schnittpunkt",
    symbol: edges([
      [0, -1],
      [1, 0],
      [0, 1],
      [-1, 0],
    ]),
  },
  perpendicular: {
    name: "Lot",
    symbol: [
      [
        [-1, -1],
        [1, -1],
      ],
      [
        [0, -1],
        [0, 1],
      ],
    ],
  },
  tangent: {
    name: "Tangente",
    symbol: [
      ...edges(circleCorners(0, 0.5, 0.5)),
      [
        [-1, 0],
        [1, 0],
      ],
    ],
  },
  referenceLine: {
    name: "Auf Bezugslinie",
    symbol: [
      [
        [-1, -1],
        [1, 1],
      ],
      [
        [-1, 1],
        [1, -1],
      ],
    ],
  },
  edge: {
    name: "Kante",
    symbol: [
      [
        [-1, -0.5],
        [1, -0.5],
      ],
      [
        [-1, 0.5],
        [1, 0.5],
      ],
    ],
  },
  userOrigin: {
    name: "Benutzerursprung",
    symbol: [
      ...edges([
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1],
      ]),
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [0, -1],
        [0, 1],
      ],
    ],
  },
  division: {
    name: "Teilung",
    symbol: [
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [0, -1],
        [0, 1],
      ],
      [
        [-0.5, -1],
        [0.5, -1],
      ],
      [
        [-0.5, 1],
        [0.5, 1],
      ],
    ],
  },
  distance: {
    name: "Abstand",
    symbol: [
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [1, -1],
        [1, 1],
      ],
      [
        [1, 0],
        [0.4, 0.5],
      ],
      [
        [1, 0],
        [0.4, -0.5],
      ],
    ],
  },
  guideCrossing: {
    name: "Schnitt zweier Spurlinien",
    symbol: [
      ...edges([
        [-0.5, -1],
        [0.5, -1],
        [1, -0.5],
        [1, 0.5],
        [0.5, 1],
        [-0.5, 1],
        [-1, 0.5],
        [-1, -0.5],
      ]),
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [0, -1],
        [0, 1],
      ],
    ],
  },
  guideLine: {
    name: "Spurlinie",
    symbol: [
      [
        [-0.5, 0],
        [0.5, 0],
      ],
    ],
  },
  gridPoint: {
    name: "Rasterpunkt",
    symbol: [
      [
        [-0.6, 0],
        [0.6, 0],
      ],
      [
        [0, -0.6],
        [0, 0.6],
      ],
    ],
  },
  gridLine: {
    name: "Rasterlinie",
    symbol: [
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [0, -0.5],
        [0, 0.5],
      ],
    ],
  },
  // The snaps of windows and doors along their wall (#340, see `OpeningSnap.ts`).
  openingCentre: {
    name: "Wandmitte",
    symbol: [
      ...edges([
        [-1, -1],
        [1, -1],
        [0, 1],
      ]),
      [
        [0, -1],
        [0, 1],
      ],
    ],
  },
  openingGap: {
    name: "Gleicher Abstand",
    symbol: [
      [
        [-1, 0],
        [1, 0],
      ],
      [
        [-1, -0.6],
        [-1, 0.6],
      ],
      [
        [1, -0.6],
        [1, 0.6],
      ],
    ],
  },
  openingEdge: {
    name: "An Kante",
    symbol: [
      [
        [0, -1],
        [0, 1],
      ],
      [
        [-1, -1],
        [-1, 1],
      ],
    ],
  },
  openingFlush: {
    name: "Flucht",
    symbol: [
      [
        [-1, -0.6],
        [1, -0.6],
      ],
      [
        [-1, 0.6],
        [1, 0.6],
      ],
    ],
  },
} as const satisfies Record<string, SnapLook>;

/** The kind of a snap (Fangart): a key of {@link SNAP_LOOKS}. */
export type SnapKind = keyof typeof SNAP_LOOKS;

/** The symbol of a snap marker of the kind `snap`, as line pieces around its point. */
export function snapSymbol(snap: SnapKind): readonly PlanSegment[] {
  return SNAP_LOOKS[snap].symbol;
}

/**
 * The symbol of the user origin, as line pieces from its point, 1 for the length of an
 * arrow: an arrow along +x and one along +y, each with a head.
 */
export const USER_ORIGIN_SYMBOL: readonly PlanSegment[] = [
  [
    [0, 0],
    [1, 0],
  ],
  [
    [1, 0],
    [0.75, 0.15],
  ],
  [
    [1, 0],
    [0.75, -0.15],
  ],
  [
    [0, 0],
    [0, 1],
  ],
  [
    [0, 1],
    [0.15, 0.75],
  ],
  [
    [0, 1],
    [-0.15, 0.75],
  ],
];
