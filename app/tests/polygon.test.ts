import { expect, test } from "vitest";

import { difference, perimeter, union, type Vertex } from "../src/plan/Polygon";

// Polygonrechnung mit Bögen (#308): dieselbe Tabelle der Sonderfälle wie am Kernel
// (`crates/project-kernel/tests/polygon.rs`), damit Mock und Vorschau genau so rechnen.

/** tan(π/8): the bulge of a quarter circle. */
const QUARTER = 0.41421356237309503;
/** tan(π/6), 1/√3: the bulge of a third of a circle. */
const THIRD = 0.5773502691896258;
/** √3/2: where two circles of radius 1, their centres 1 apart, cross above and below. */
const HALF_ROOT_3 = 0.8660254037844386;

const vertex = (x: number, y: number, bulge: number): Vertex => ({ point: [x, y], bulge });

const straight = (points: [number, number][]): Vertex[] => points.map(([x, y]) => vertex(x, y, 0));

const square = (x: number, y: number, size: number): Vertex[] =>
  straight([
    [x, y],
    [x + size, y],
    [x + size, y + size],
    [x, y + size],
  ]);

const circle = (x: number, y: number, radius: number): Vertex[] => [
  vertex(x - radius, y, 1),
  vertex(x + radius, y, 1),
];

/** `ring` from its lowest corner, of those the leftmost. */
function fromLowest(ring: readonly Vertex[]): Vertex[] {
  let lowest = 0;
  ring.forEach(({ point }, index) => {
    const best = ring[lowest].point;
    if (point[1] < best[1] - 1e-9 || (Math.abs(point[1] - best[1]) <= 1e-9 && point[0] < best[0])) {
      lowest = index;
    }
  });
  return [...ring.slice(lowest), ...ring.slice(0, lowest)];
}

/** The rings `rings`, each from its lowest corner, ordered by it, rounded to 1e-9. */
function comparable(rings: readonly Vertex[][]): [number, number, number][][] {
  const round = (value: number) => Math.round(value * 1e9) / 1e9 + 0;
  return rings
    .map(fromLowest)
    .sort((a, b) => a[0].point[0] - b[0].point[0] || a[0].point[1] - b[0].point[1])
    .map((ring) => ring.map(({ point, bulge }) => [round(point[0]), round(point[1]), round(bulge)]));
}

const LUNE_BOTTOM = 1 - HALF_ROOT_3;
const LUNE_TOP = 1 + HALF_ROOT_3;
const HALF_DISC = [vertex(2, 0, 1), vertex(2, 2, 0)];
const ERKER = [vertex(0, 0, 0), vertex(2, 0, 1), vertex(2, 2, 0), vertex(0, 2, 0)];

const CASES: [string, "union" | "difference", Vertex[], Vertex[], Vertex[][]][] = [
  [
    "berührende Kanten, gerade",
    "union",
    square(0, 0, 2),
    straight([
      [2, 1],
      [3, 1],
      [3, 3],
      [2, 3],
    ]),
    [
      straight([
        [0, 0],
        [2, 0],
        [2, 1],
        [3, 1],
        [3, 3],
        [2, 3],
        [2, 2],
        [0, 2],
      ]),
    ],
  ],
  [
    "berührende Kanten, gerade",
    "difference",
    square(0, 0, 2),
    straight([
      [2, 1],
      [3, 1],
      [3, 3],
      [2, 3],
    ]),
    [square(0, 0, 2)],
  ],
  ["Kreis berührt eine Kante von außen", "union", square(0, 0, 2), circle(1, 3, 1), [square(0, 0, 2), circle(1, 3, 1)]],
  ["Kreis berührt eine Kante von außen", "difference", square(0, 0, 2), circle(1, 3, 1), [square(0, 0, 2)]],
  ["Kreis berührt eine Kante von innen", "union", square(0, 0, 4), circle(2, 1, 1), [square(0, 0, 4)]],
  [
    "Kreis berührt eine Kante von innen: der Rest berührt sich selbst",
    "difference",
    square(0, 0, 4),
    circle(2, 1, 1),
    [
      [
        vertex(0, 0, 0),
        vertex(2, 0, -QUARTER),
        vertex(1, 1, -1),
        vertex(3, 1, -QUARTER),
        vertex(2, 0, 0),
        vertex(4, 0, 0),
        vertex(4, 4, 0),
        vertex(0, 4, 0),
      ],
    ],
  ],
  ["tangentiale Bögen", "union", circle(0, 0, 1), circle(0, 2, 1), [circle(0, 0, 1), circle(0, 2, 1)]],
  ["tangentiale Bögen", "difference", circle(0, 0, 1), circle(0, 2, 1), [circle(0, 0, 1)]],
  ["gemeinsamer Punkt, gerade", "union", square(0, 0, 1), square(1, 1, 1), [square(0, 0, 1), square(1, 1, 1)]],
  ["gemeinsamer Punkt zweier Kreise", "union", circle(1, 1, 1), circle(3, 1, 1), [circle(1, 1, 1), circle(3, 1, 1)]],
  ["gemeinsamer Punkt zweier Kreise", "difference", circle(1, 1, 1), circle(3, 1, 1), [circle(1, 1, 1)]],
  ["Bogen durch zwei Eckpunkte", "union", square(0, 0, 2), circle(2, 1, 1), [ERKER]],
  [
    "Bogen durch zwei Eckpunkte",
    "difference",
    square(0, 0, 2),
    circle(2, 1, 1),
    [[vertex(0, 0, 0), vertex(2, 0, -1), vertex(2, 2, 0), vertex(0, 2, 0)]],
  ],
  [
    "Kreis über einer Kante",
    "union",
    square(0, 0, 2),
    circle(1, 2, 0.5),
    [[vertex(0, 0, 0), vertex(2, 0, 0), vertex(2, 2, 0), vertex(1.5, 2, 1), vertex(0.5, 2, 0), vertex(0, 2, 0)]],
  ],
  [
    "Kreis über einer Kante",
    "difference",
    square(0, 0, 2),
    circle(1, 2, 0.5),
    [[vertex(0, 0, 0), vertex(2, 0, 0), vertex(2, 2, 0), vertex(1.5, 2, -1), vertex(0.5, 2, 0), vertex(0, 2, 0)]],
  ],
  ["deckungsgleiche Kante, gerade an einem Halbkreis", "union", square(0, 0, 2), HALF_DISC, [ERKER]],
  ["deckungsgleiche Kante, gerade an einem Halbkreis", "difference", square(0, 0, 2), HALF_DISC, [square(0, 0, 2)]],
  ["deckungsgleicher Bogen", "union", circle(1, 1, 1), [vertex(0, 1, 1), vertex(2, 1, 0)], [circle(1, 1, 1)]],
  [
    "deckungsgleicher Bogen",
    "difference",
    circle(1, 1, 1),
    [vertex(0, 1, 1), vertex(2, 1, 0)],
    [[vertex(0, 1, 0), vertex(2, 1, 1)]],
  ],
  [
    "deckungsgleiche Kreise mit anderen Punkten",
    "union",
    circle(1, 1, 1),
    [vertex(1, 0, 1), vertex(1, 2, 1)],
    [circle(1, 1, 1)],
  ],
  ["deckungsgleiche Kreise mit anderen Punkten", "difference", circle(1, 1, 1), [vertex(1, 0, 1), vertex(1, 2, 1)], []],
  [
    "überlappende Kreise",
    "union",
    circle(1, 1, 1),
    circle(2, 1, 1),
    [[vertex(1.5, LUNE_BOTTOM, THIRD), vertex(3, 1, THIRD), vertex(1.5, LUNE_TOP, THIRD), vertex(0, 1, THIRD)]],
  ],
  [
    "überlappende Kreise",
    "difference",
    circle(1, 1, 1),
    circle(2, 1, 1),
    [[vertex(1.5, LUNE_BOTTOM, -THIRD), vertex(1.5, LUNE_TOP, THIRD), vertex(0, 1, THIRD)]],
  ],
];

test.each(CASES)("%s: %s cuts arcs exactly like the kernel", (_, operation, a, b, expected) => {
  const rings = operation === "union" ? union(a, b) : difference(a, b);
  expect(comparable(rings)).toEqual(comparable(expected));
});

test("the perimeter of a ring counts its straight pieces by their length and its arcs along the arc, like the kernel's (#318)", () => {
  expect(perimeter(square(0, 0, 2))).toBeCloseTo(8, 12);
  expect(perimeter(circle(0, 0, 1))).toBeCloseTo(2 * Math.PI, 12);
  // A half circle of radius 1 on the right side of a 2 × 2 square instead of its edge.
  expect(
    perimeter([vertex(0, 0, 0), vertex(2, 0, 1), vertex(2, 2, 0), vertex(0, 2, 0)]),
  ).toBeCloseTo(6 + Math.PI, 12);
});
