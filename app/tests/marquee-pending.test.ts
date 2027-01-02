import { expect, test } from "vitest";

import type { SceneStair } from "../src/backend/BackendClient";
import { mockSceneWall } from "../src/backend/MockBackendClient";
import { touchedBy, type TouchableScene } from "../src/workspace/Marquee";

/*
 * Der Markierungsbereich, solange Körper fehlen (#667): Ein Bauteil zählt dann dort, wo seine Daten
 * es hinstellen, auch wenn der Grundriss es nicht ganz zeigt, damit Verschieben und Ausschneiden
 * nichts weglassen.
 */

const WALL = mockSceneWall("wall-001", { x: 0, y: 0 }, { x: 4, y: 0 });

/** The IDs of `scene`, without any body, that the rectangle from (x0, y0) to (x1, y1) touches. */
function touched(
  scene: Partial<TouchableScene>,
  [x0, y0, x1, y1]: readonly [number, number, number, number],
): string[] {
  const area = [
    { x: x0, y: y0 },
    { x: x1, y: y0 },
    { x: x1, y: y1 },
    { x: x0, y: y1 },
  ];
  return [...touchedBy(area, { meshes: [], outlines: [], ...scene }, () => undefined)];
}

test("eine Wand zählt mit ihrem Grundriss, an der Ecke bis zur Außenkante", () => {
  const corner = mockSceneWall("wall-002", { x: 4, y: 0 }, { x: 4, y: 3 });
  const walls = [
    {
      ...WALL,
      connections: { start: [], end: [{ wallId: "wall-002", end: "start" as const }] },
    },
    {
      ...corner,
      connections: { start: [{ wallId: "wall-001", end: "end" as const }], end: [] },
    },
  ];

  expect(touched({ walls }, [1, -1, 2, 1])).toEqual(["wall-001"]);
  expect(touched({ walls }, [1, 1, 2, 2])).toEqual([]);
  // Beyond both axes, in the outer part of the corner.
  expect(touched({ walls }, [4.05, -0.5, 4.5, -0.05]).sort()).toEqual(["wall-001", "wall-002"]);
});

test("eine Decke zählt ohne ihre Aussparungen", () => {
  const ring = (from: number, to: number) =>
    (
      [
        [from, from],
        [to, from],
        [to, to],
        [from, to],
      ] as [number, number][]
    ).map((point) => ({ point, bulge: 0 }));
  const slabs = [
    { entityId: "slab-001", outline: ring(0, 10), cutouts: [ring(4, 6)], thickness: 0.2, top: 0 },
  ];

  expect(touched({ slabs }, [1, 1, 2, 2])).toEqual(["slab-001"]);
  expect(touched({ slabs }, [4.5, 4.5, 5.5, 5.5])).toEqual([]);
  expect(touched({ slabs }, [4.5, 4.5, 6.5, 5.5])).toEqual(["slab-001"]);
  expect(touched({ slabs }, [11, 11, 12, 12])).toEqual([]);
});

test("ein Fenster zählt mit seinem Loch in der Wand", () => {
  const openings = [
    {
      entityId: "window-001",
      hostId: "wall-001",
      kind: "window" as const,
      centerDistance: 1,
      width: 1,
      bottom: 2.2,
      top: 2.6,
      ends: [
        [0.5, 0],
        [1.5, 0],
      ] as [[number, number], [number, number]],
      exteriorSide: "right" as const,
      locked: false,
      aiAccess: "free" as const,
    },
  ];

  expect(touched({ walls: [WALL], openings }, [1.2, -1, 1.3, 1])).toEqual([
    "wall-001",
    "window-001",
  ]);
  expect(touched({ walls: [WALL], openings }, [2, -1, 3, 1])).toEqual(["wall-001"]);
});

test("eine Treppe zählt ganz, auch über der Schnittebene", () => {
  const stairs: SceneStair[] = [
    {
      entityId: "stair-001",
      walkingLine: [
        [0, 0],
        [4, 0],
      ],
      shape: {
        form: "straight",
        spiral: null,
        walkingLineSide: "center",
        width: 1,
        base: 0,
        top: 3,
        landingLength: null,
        rise: { kind: "targetRiser", length: 0.18 },
        riserCount: null,
        going: null,
      },
    },
  ];

  expect(touched({ stairs }, [3, -1, 3.2, 1])).toEqual(["stair-001"]);
  expect(touched({ stairs }, [3, 1, 3.2, 2])).toEqual([]);
});
