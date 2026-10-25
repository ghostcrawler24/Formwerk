/**
 * The symbols of the snap markers: pure data, line pieces for a kind of snap, without
 * three.js. The viewport draws them around the point of a snap marker (see
 * `PreviewDrawers.ts`).
 */

import { edges, type PlanSegment } from "./PlanGeometry";
import type { SnapKind } from "./ViewportTypes";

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
 * The symbol of a snap marker of the kind `snap`, as line pieces around its point, from −1
 * to 1 for half its size: a square on a wall end, a triangle on a middle, a circle with a
 * small cross on a centre, a diamond on an intersection, the sign ⊥ on the foot of a
 * perpendicular, a circle resting on a bar on a tangent point, a cross on a reference line,
 * two parallel bars on an edge, an upright
 * cross in a square on the user origin, a bar across a line through the point for a division
 * point, a bar with a short arrow tip for a point at a distance, a small upright cross on a
 * grid crossing, a short bar with a tick on a grid line, an upright cross in an octagon on
 * the crossing of two track lines, a short dash on a track line (whose guide line shows it).
 */
export function snapSymbol(snap: SnapKind): PlanSegment[] {
  switch (snap) {
    case "endpoint":
      return edges([
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1],
      ]);
    case "midpoint":
      return edges([
        [-1, -1],
        [1, -1],
        [0, 1],
      ]);
    case "center":
      return [
        ...edges(circleCorners(0, 0, 1)),
        [
          [-0.4, 0],
          [0.4, 0],
        ],
        [
          [0, -0.4],
          [0, 0.4],
        ],
      ];
    case "intersection":
      return edges([
        [0, -1],
        [1, 0],
        [0, 1],
        [-1, 0],
      ]);
    case "perpendicular":
      return [
        [
          [-1, -1],
          [1, -1],
        ],
        [
          [0, -1],
          [0, 1],
        ],
      ];
    case "tangent":
      return [
        ...edges(circleCorners(0, 0.5, 0.5)),
        [
          [-1, 0],
          [1, 0],
        ],
      ];
    case "referenceLine":
      return [
        [
          [-1, -1],
          [1, 1],
        ],
        [
          [-1, 1],
          [1, -1],
        ],
      ];
    case "edge":
      return [
        [
          [-1, -0.5],
          [1, -0.5],
        ],
        [
          [-1, 0.5],
          [1, 0.5],
        ],
      ];
    case "userOrigin":
      return [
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
      ];
    case "division":
      return [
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
      ];
    case "distance":
      return [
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
      ];
    case "guideCrossing":
      return [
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
      ];
    case "guideLine":
      return [
        [
          [-0.5, 0],
          [0.5, 0],
        ],
      ];
    case "gridPoint":
      return [
        [
          [-0.6, 0],
          [0.6, 0],
        ],
        [
          [0, -0.6],
          [0, 0.6],
        ],
      ];
    case "gridLine":
      return [
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [0, -0.5],
          [0, 0.5],
        ],
      ];
  }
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
