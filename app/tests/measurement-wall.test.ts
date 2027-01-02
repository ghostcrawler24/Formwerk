import { expect, test } from "vitest";

import { wallToMove, type WallRecord } from "../../tools/performance/wall";

/*
 * Die Wand, die das Mess-Skript verschiebt (#616): per Regel aus den Records gewählt, in jeder
 * Fixture dieselbe, ohne dass eine ID oder ein Pfad im Skript steht.
 */

const STOREYS = [
  { id: "storey-001", name: "1. Obergeschoss" },
  { id: "storey-ground", name: "Erdgeschoss" },
];

const SLAB = {
  id: "slab-001",
  references: { baseStorey: "storey-ground" },
  placement: {
    outline: [{ point: [-0.15, -0.15] }, { point: [10.15, -0.15] }, { point: [10.15, 8.15] }, { point: [-0.15, 8.15] }],
  },
};

/** Eine Wand von `start` nach `end`, mit den Wänden, an die ihre Enden anschließen. */
function wall(
  id: string,
  start: [number, number],
  end: [number, number],
  connections: { start?: [string, string][]; end?: [string, string][] } = {},
  changes: Partial<WallRecord["references"]> = {},
): WallRecord {
  const entries = (list: [string, string][] = []) => list.map(([wallRef, at]) => ({ wallRef, end: at }));
  return {
    id,
    references: {
      baseStorey: "storey-ground",
      connections: { start: entries(connections.start), end: entries(connections.end) },
      ...changes,
    },
    placement: { axis: [[...start, 0], [...end, 0]] },
    parameters: { thickness: 0.15 },
  };
}

/** Das Haus des Generators (#492), ohne Öffnungen. */
const HOUSE = [
  wall("wall-001", [0, 0], [10, 0], { start: [["wall-004", "end"]], end: [["wall-002", "start"]] }),
  wall("wall-002", [10, 0], [10, 8], { start: [["wall-001", "end"]], end: [["wall-003", "start"]] }),
  wall("wall-003", [10, 8], [0, 8], { start: [["wall-002", "end"]], end: [["wall-004", "start"]] }),
  wall("wall-004", [0, 8], [0, 0], { start: [["wall-003", "end"]], end: [["wall-001", "start"]] }),
  wall("wall-005", [6, 0], [6, 8], { start: [["wall-001", "body"]], end: [["wall-003", "body"]] }),
  wall("wall-006", [6, 4], [10, 4], { start: [["wall-005", "body"]], end: [["wall-002", "body"]] }),
];

const chosen = (walls: readonly WallRecord[]) =>
  wallToMove({ storeys: STOREYS, walls, slabs: [SLAB], openings: [] });

test("the first partition between two walls, under a slab", () => {
  expect(chosen(HOUSE)?.id).toBe("wall-005");
  expect(chosen([...HOUSE].reverse())?.id).toBe("wall-005");
});

test("the same wall in a larger project, also where a later one has more partners", () => {
  // Wie beim Generator: erst ein späteres Haus hat die sechste Wand, die an seine Trennwand stößt.
  const small = HOUSE.slice(0, 5);
  const later = [
    wall("wall-012", [2, 0], [2, 8], { start: [["wall-001", "body"]], end: [["wall-003", "body"]] }),
    wall("wall-013", [2, 4], [0, 4], { start: [["wall-012", "body"]], end: [["wall-004", "body"]] }),
    wall("wall-014", [2, 6], [0, 6], { start: [["wall-012", "body"]], end: [["wall-004", "body"]] }),
  ];

  expect(chosen(small)?.id).toBe("wall-005");
  expect(chosen([...small, ...later])?.id).toBe("wall-005");
});

test("moved by 0.1 m at a right angle to its axis, as typed into the fields", () => {
  expect(chosen(HOUSE)).toMatchObject({ distance: "0.1", angle: "0.00" });
});

test("walls of other storeys, without a slab above or curved are not chosen", () => {
  const upper = wall("wall-005", [6, 0], [6, 8], { start: [["wall-001", "body"]], end: [["wall-003", "body"]] }, {
    baseStorey: "storey-001",
  });
  const outside = wall("wall-006", [16, 4], [20, 4], { start: [["wall-005", "body"]], end: [["wall-002", "body"]] });
  const curved = { ...HOUSE[4]!, id: "wall-000", placement: { ...HOUSE[4]!.placement, bulge: 0.5 } };
  const walls = [...HOUSE.slice(0, 4), upper, outside, curved];

  // Dann die erste Wand, hier eine Außenwand.
  expect(chosen(walls)?.id).toBe("wall-001");
  expect(wallToMove({ storeys: STOREYS, walls: HOUSE, slabs: [], openings: [] })).toBeNull();
});

test("it is clicked on its body, clear of its openings, ends, middle and the walls on it", () => {
  const openings = [{ hostRef: "wall-005", centre: 2, width: 1 }];
  const found = wallToMove({ storeys: STOREYS, walls: HOUSE, slabs: [SLAB], openings })!;

  for (const [x, y] of found.points) {
    expect(Math.abs(x - 6)).toBeLessThanOrEqual(0.05 + 1e-9);
    expect(y < 1.5 || y > 2.5).toBe(true);
    // Die Wand, die bei y = 4 anschließt, und die Mitte.
    expect(Math.abs(y - 4)).toBeGreaterThan(0.5);
    expect(y).toBeGreaterThan(0.5);
    expect(y).toBeLessThan(7.5);
  }
  expect(found.points.length).toBeGreaterThan(1);
});
