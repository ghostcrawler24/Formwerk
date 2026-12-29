import { expect, test, vi } from "vitest";

import type { SceneWall } from "../src/backend/BackendClient";
import { mockSceneWall } from "../src/backend/MockBackendClient";
import { distance, distanceFromLine } from "../src/plan/Plane";
import { axisArc, lineCrossing, roundCoordinate } from "../src/plan/WallPlan";
import { SNAPS, type SnapContext } from "../src/workspace/DrawingAid";
import { DEFAULT_INPUT_AIDS } from "../src/workspace/InputAids";

// Zählt die Paare, die der Fang schneidet.
vi.mock("../src/plan/WallPlan", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../src/plan/WallPlan")>();
  return { ...actual, lineCrossing: vi.fn(actual.lineCrossing) };
});

type Point = { x: number; y: number };

/** Zufallszahlen in [0, 1) aus der festen Folge zu `seed`. */
function randomSequence(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 48_271) % 2_147_483_647;
    return state / 2_147_483_647;
  };
}

/** `count` Wände in einem Quadrat von 40 m, jede fünfte ein Bogen, ein Teil achsparallel. */
function randomWalls(random: () => number, count: number): SceneWall[] {
  const coordinate = () => Math.round(random() * 400) / 10 - 20;
  return Array.from({ length: count }, (_, index) => {
    const start = { x: coordinate(), y: coordinate() };
    const end = { x: coordinate(), y: coordinate() };
    const aligned = random();
    if (aligned < 0.2) {
      end.y = start.y;
    } else if (aligned < 0.4) {
      end.x = start.x;
    }
    return mockSceneWall(`wall-${index}`, start, end, {
      arcAngle: index % 5 === 0 ? Math.round(random() * 500) - 250 : 0,
    });
  });
}

/** Der Vergleich aller Paare: der nächste Schnittpunkt im Fangkreis, bei Gleichstand der erste. */
function nearestOfAllPairs(
  walls: readonly SceneWall[],
  { point, radius, line }: SnapContext["target"],
): Point | null {
  const straight = walls.filter((wall) => axisArc(wall) === null);
  let nearest: { point: Point; distance: number } | null = null;
  for (let first = 0; first < straight.length; first++) {
    for (let second = first + 1; second < straight.length; second++) {
      const crossing = lineCrossing(straight[first].axis, straight[second].axis);
      if (crossing === null) {
        continue;
      }
      const at = { x: crossing[0], y: crossing[1] };
      const away = distance(at, point);
      if (line !== null && distanceFromLine(line, at) > 1e-6) {
        continue;
      }
      if (away <= radius && (nearest === null || away < nearest.distance)) {
        nearest = { point: at, distance: away };
      }
    }
  }
  return nearest === null
    ? null
    : { x: roundCoordinate(nearest.point.x), y: roundCoordinate(nearest.point.y) };
}

function snapped(walls: readonly SceneWall[], target: SnapContext["target"]): Point | null {
  const found = SNAPS.intersection.find({
    target,
    walls,
    origin: undefined,
    aids: DEFAULT_INPUT_AIDS,
    pixelsPerMetre: undefined,
    units: undefined,
    edges: false,
    trackLines: [],
  });
  return found === null ? null : found.point;
}

test("mit vielen Wänden findet der Fang dieselben Punkte wie der Vergleich aller Paare", () => {
  const random = randomSequence(504);
  let found = 0;
  for (let round = 0; round < 20; round++) {
    const walls = randomWalls(random, 60);
    const crossings = walls.flatMap((wall, first) =>
      walls.slice(first + 1).flatMap((other) => {
        if (axisArc(wall) !== null || axisArc(other) !== null) {
          return [];
        }
        const at = lineCrossing(wall.axis, other.axis);
        return at === null ? [] : [{ x: at[0], y: at[1] }];
      }),
    );
    for (let probe = 0; probe < 30; probe++) {
      // Nahe an einem Schnittpunkt (auch auf der Verlängerung) oder irgendwo.
      const near = crossings[Math.floor(random() * crossings.length)];
      const radius = 0.05 + random();
      const point =
        probe % 3 === 0
          ? { x: random() * 40 - 20, y: random() * 40 - 20 }
          : { x: near.x + (random() - 0.5) * radius, y: near.y + (random() - 0.5) * radius };
      // Jeder fünfte Fangkreis geht genau durch den Schnittpunkt (Rand).
      const onRim = probe % 5 === 1;
      // Jeder siebte nur auf einer Richtung durch den Zeiger (Shift).
      const length = distance(point, near);
      const line =
        probe % 7 === 2
          ? {
              origin: point,
              direction: { x: (near.x - point.x) / length, y: (near.y - point.y) / length },
            }
          : null;
      const target = { point, radius: onRim ? length : radius, line };
      const expected = nearestOfAllPairs(walls, target);
      expect(snapped(walls, target), `Runde ${round}, Probe ${probe}`).toEqual(expected);
      found += expected === null ? 0 : 1;
    }
  }
  expect(found).toBeGreaterThan(200);
});

test("ein Schnittpunkt genau auf dem Fangkreis zählt, auch wenn eine Achse ihn nur berührt", () => {
  const walls = [
    mockSceneWall("wall-001", { x: 1, y: 0 }, { x: 3, y: 0 }),
    mockSceneWall("wall-002", { x: 0.5, y: 1 }, { x: 0.5, y: 3 }),
  ];

  expect(snapped(walls, { point: { x: 0, y: 0 }, radius: 0.5, line: null })).toEqual({
    x: 0.5,
    y: 0,
  });
});

test("Wände, deren Achse den Fangkreis nicht trifft, werden nicht geschnitten", () => {
  // Zwei Wände kreuzen sich verlängert in (0, 0), 100 weitere liegen weit davon.
  const near = [
    mockSceneWall("near-1", { x: 2, y: 0 }, { x: 4, y: 0 }),
    mockSceneWall("near-2", { x: 0, y: 2 }, { x: 0, y: 4 }),
  ];
  const far = Array.from({ length: 100 }, (_, index) =>
    mockSceneWall(`far-${index}`, { x: 10, y: 10 + index }, { x: 14, y: 10 + index }),
  );
  vi.mocked(lineCrossing).mockClear();

  const found = snapped([...far, ...near], { point: { x: 0.05, y: 0 }, radius: 0.1, line: null });

  expect(found).toEqual({ x: 0, y: 0 });
  expect(lineCrossing).toHaveBeenCalledTimes(1);
});
