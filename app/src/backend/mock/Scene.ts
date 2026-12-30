/*
 * The scenes of the mock: the project, the scene of a Storey and the display mesh of a wall
 * as the core sends them, the floor plan as the mock cuts it, and the state of the open
 * project derived for an answer (hidden, locked and wireframe Layers, Line Types and the Pen
 * Set of the floor plan).
 */

import type {
  AllStoreysScene,
  ParameterSetting,
  ProjectState,
  RenovationFilter,
  SceneOpening,
  SceneSlab,
  SceneSurface,
  SceneWall,
  StoreyScene,
} from "../BackendClient";
import type { Point } from "../../plan/Plane";
import { ringPolyline, signedArea } from "../../plan/Polygon";
import { slopeArrowLines } from "../../plan/SlopeArrow";
import { footprint, roundCoordinate } from "../../plan/WallPlan";
import { trianglesOf } from "../../viewport/Triangulation";
import { withAiAccess } from "../MockComponents";
import { colorsByRenovationStatus, type MockAttributeEntry } from "./Attributes";
import type { MockContent, MockMesh, MockMeshes, MockStoreyScene } from "./Meshes";
import type { MockProjectState } from "./MockProject";
import { withLegs } from "./Corner";
import { detachedErrors, openingsOf, withOpenings } from "./Openings";
import { pocketErrors, pocketOf } from "./Pockets";
import {
  narrowDoorHints,
  slideBeyondWallHints,
  openingOutline,
  openingParameters,
  openingsOnLayers,
} from "./OpeningSettings";
import { MOCK_DEFAULT_UNITS } from "./ProjectSettings";
import { slopeWarnings } from "./SlabSlopes";
import { hiddenByRenovationFilter } from "./RenovationFilter";
import { revealSides } from "./Reveal";
import { atPlane } from "./WindowShape";
import { slabContour, slabLayers, slabParameters, slabSurface } from "./SlabParameters";
import { slabLayerMeshes, slabsOnLayers } from "./Slabs";
import { HIDDEN_LINE_TYPE, stairParts, withStairPlans } from "./StairScene";
import { findStair, stairsOnLayers } from "./Stairs";
import { wallParameters, wallsOnLayers } from "./WallParameters";

/** The colours of the floor plan drawn with „Umbau“ (#327), by status, as in the kernel. */
const MOCK_RENOVATION_PLAN_COLORS = [
  { status: "new", color: "#ff0000" },
  { status: "demolish", color: "#ffcc00" },
  { status: "existing", color: "#000000" },
];

/**
 * The state of a valid project named `name` in `folder`, with the one Storey of a new
 * project and nothing on it, for the folders of the mock.
 */
export function mockProject(folder: string, name: string): MockContent {
  return {
    folder,
    name,
    units: { ...MOCK_DEFAULT_UNITS },
    storeys: [{ id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 }],
    diagnostics: [],
    geometryHints: [],
    scenes: [mockStoreyScene("storey-ground")],
    allStoreysScene: { meshes: [], surfaces: [] },
    undo: null,
    undoSteps: [],
    redo: null,
  };
}

/**
 * The scene of all Storeys with the scenes `scenes`, as the core sends it: their meshes one
 * Storey after the other, and the Surfaces they use, each once, in the order of first use.
 * The mock answers every call with it (the core orders the meshes by the project's 3D
 * Objects instead).
 */
export function mockAllStoreysScene(
  scenes: readonly MockStoreyScene[],
): AllStoreysScene & { meshes: MockMesh[] } {
  const surfaces = new Map<string, SceneSurface>();
  for (const surface of scenes.flatMap((scene) => scene.surfaces)) {
    if (!surfaces.has(surface.id)) {
      surfaces.set(surface.id, surface);
    }
  }
  const meshes = scenes.flatMap((scene) => scene.meshes);
  const used = usedSurfaces(meshes);
  return { meshes, surfaces: used.flatMap((id) => surfaces.get(id) ?? []) };
}

/**
 * `mesh` with the Mesh Key (#618) of its geometry as it is now: made of its component, its layer
 * and its content, so that like in the core the same component and geometry have the same key in
 * every scene, whatever its marks say, and another geometry has another one. {@link derivedState}
 * gives every mesh of an answer its key; the changes of the mock need not keep it.
 */
export function withMeshKey<Mesh extends Omit<MockMesh, "meshKey">>(mesh: Mesh): Mesh & { meshKey: string } {
  const { entityId, layerIndex, positions, normals, indices, groups } = mesh;
  return {
    ...mesh,
    meshKey: keyOf([entityId, layerIndex, positions, normals, indices, groups]),
  };
}

/** The key of `parts`: equal parts have the same one, others another one. */
function keyOf(parts: readonly unknown[]): string {
  const content = JSON.stringify(parts);
  // FNV-1a from four starting values: 128 bits as hex, like the key of the core.
  const hashes = [0x811c9dc5, 0x050c5d1f, 0x9e3779b9, 0x7f4a7c15];
  for (let index = 0; index < content.length; index++) {
    const code = content.charCodeAt(index);
    for (let part = 0; part < hashes.length; part++) {
      hashes[part] = Math.imul(hashes[part] ^ code, 0x01000193);
    }
  }
  return hashes.map((hash) => (hash >>> 0).toString(16).padStart(8, "0")).join("");
}

/**
 * `scene` with the Plan Key (#624) of each component it shows, made of its component, the pieces
 * of its floor plan, the Hatch Patterns, pens and Line Types they name and its colour by the
 * Renovation Status, so that like in the core the same key means the same floor plan in every
 * scene. Its Plan-Geometrie-Schlüssel (#662) is made of the form of these pieces alone; `meshes`
 * keeps their polygons under it.
 */
export function withPlanKeys(scene: StoreyScene, meshes: MockMeshes): StoreyScene {
  const components = [
    ...scene.walls,
    ...(scene.slabs ?? []),
    ...openingsOf(scene),
    ...(scene.stairs ?? []),
  ];
  const planKeys = components.map(({ entityId }) => {
    const ownOf = <T extends { entityId: string }>(pieces: readonly T[]) =>
      pieces.filter((piece) => piece.entityId === entityId);
    const cutPolygons = ownOf(scene.cutPolygons);
    const outlines = ownOf(scene.outlines);
    const lines = ownOf(scene.lines);
    const cutouts = ownOf(scene.slabs ?? []).flatMap((slab) => slab.cutouts ?? []).map(ringPolyline);
    const pens = new Set([
      ...cutPolygons.flatMap(({ foregroundPen, backgroundPen }) => [foregroundPen, backgroundPen]),
      ...[...outlines, ...lines].map(({ pen }) => pen),
    ]);
    const geometryKey = keyOf([
      entityId,
      cutPolygons.map(({ points, hatchOrientation }) => [points, hatchOrientation]),
      outlines.map(({ points, kind }) => [points, kind]),
      lines.map(({ points, kind }) => [points, kind]),
      cutouts,
    ]);
    meshes.holdPlan(geometryKey, {
      fills: cutPolygons.map(({ points }) => points),
      outlines: outlines.map(({ points }) => points),
      cutouts,
    });
    return {
      entityId,
      geometryKey,
      planKey: keyOf([
        entityId,
        cutPolygons,
        outlines,
        lines,
        scene.hatchPatterns.filter(({ id }) =>
          cutPolygons.some(({ hatchPatternId }) => hatchPatternId === id),
        ),
        scene.pens.filter(({ number }) => pens.has(number)),
        scene.lineTypes.filter(({ id }) => lines.some(({ lineType }) => lineType === id)),
        scene.renovationColors?.find(({ entityIds }) => entityIds.includes(entityId))?.color ??
          null,
      ]),
    };
  });
  return { ...scene, planKeys };
}

/** The Surfaces `meshes` and their groups name, each once, in the order of first use. */
function usedSurfaces(meshes: readonly MockMesh[]): string[] {
  return [
    ...new Set(
      meshes.flatMap((mesh) =>
        [mesh, ...mesh.groups].flatMap(({ surfaceId }) => surfaceId ?? []),
      ),
    ),
  ];
}

/** The measures of a wall for {@link mockWallMesh}, in metres. */
export interface MockWallMeasures {
  /** Default 0.24, like the wall tool. */
  thickness?: number;
  /** Default 2.80, like the wall tool. */
  height?: number;
  /** Height of the axis, the elevation of its Storey; default 0. */
  elevation?: number;
  /**
   * Where the axis, the reference line, lies, from the left long face; default in the middle,
   * like the wall tool.
   */
  referenceOffset?: number;
  /** Central angle of the arc of the axis in degrees, positive bulging left; default 0. */
  arcAngle?: number;
}

/** A straight wall of a scene of the mock, from `start` to `end`, without connections. */
export interface MockWall {
  entityId: string;
  start: { x: number; y: number };
  end: { x: number; y: number };
  measures?: MockWallMeasures;
}

/**
 * The scene of the Storey `storeyId` with `walls`, as the core sends it: the display mesh
 * (see {@link mockWallMesh}) and the wall data (see {@link mockSceneWall}) of each, and the
 * floor plan as the mock cuts it (see {@link withMockPlan}).
 */
export function mockStoreyScene(
  storeyId: string,
  walls: readonly MockWall[] = [],
): MockStoreyScene {
  return withMockPlan({
    storeyId,
    meshes: walls.map(({ entityId, start, end, measures }) =>
      mockWallMesh(entityId, start, end, measures),
    ),
    surfaces: [],
    ...MOCK_EMPTY_PLAN,
    walls: walls.map(({ entityId, start, end, measures }) =>
      mockSceneWall(entityId, start, end, measures),
    ),
  });
}

/** The data of a straight wall from `start` to `end` without connections, as the core sends it. */
export function mockSceneWall(
  entityId: string,
  start: { x: number; y: number },
  end: { x: number; y: number },
  {
    thickness = 0.24,
    height = 2.8,
    referenceOffset = thickness / 2,
    arcAngle = 0,
  }: MockWallMeasures = {},
): SceneWall {
  return {
    entityId,
    axis: [
      [start.x, start.y],
      [end.x, end.y],
    ],
    arcAngle,
    thickness,
    height,
    referenceOffset,
    connections: { start: [], end: [] },
  };
}

/**
 * The display mesh of a straight wall from `start` to `end` (project coordinates in
 * metres, seen from above), as the geometry engine sends it: a box with its own vertices
 * per face, triangles counter-clockwise seen from outside. For scenes of the mock.
 */
export function mockWallMesh(
  entityId: string,
  start: { x: number; y: number },
  end: { x: number; y: number },
  {
    thickness = 0.24,
    height = 2.8,
    elevation = 0,
    referenceOffset = thickness / 2,
    arcAngle = 0,
  }: MockWallMeasures = {},
): MockMesh {
  // The footprint, counter-clockwise seen from above: the right long face from the start to
  // the end, then the left one back; on an arc both as polylines of the same number of corners.
  const outline = footprint({
    axis: [
      [start.x, start.y],
      [end.x, end.y],
    ],
    arcAngle,
    thickness,
    referenceOffset,
  });
  const pieces = outline.length / 2 - 1;
  const bottom = elevation;
  const top = elevation + height;
  const corner = (point: Point, z: number): [number, number, number] => [point.x, point.y, z];

  const mesh: Omit<MockMesh, "meshKey"> = {
    entityId,
    positions: [],
    normals: [],
    indices: [],
    layerIndex: 0,
    surfaceId: null,
    wireframe: false,
    // Without names of its faces: the whole mesh shows `surfaceId`.
    groups: [],
  };
  const face = (corners: [number, number, number][], normal: [number, number, number]) => {
    const first = mesh.positions.length / 3;
    for (const corner of corners) {
      mesh.positions.push(...corner);
      mesh.normals.push(...normal);
    }
    mesh.indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
  };
  // Top and bottom as one quadrilateral per piece between the long faces, each convex.
  for (let piece = 0; piece < pieces; piece++) {
    const quad = [
      outline[piece],
      outline[piece + 1],
      outline[outline.length - 2 - piece],
      outline[outline.length - 1 - piece],
    ];
    face(
      quad.map((point) => corner(point, top)),
      [0, 0, 1],
    );
    face(
      [quad[0], quad[3], quad[2], quad[1]].map((point) => corner(point, bottom)),
      [0, 0, -1],
    );
  }
  outline.forEach((from, index) => {
    const to = outline[(index + 1) % outline.length];
    const side = Math.hypot(to.x - from.x, to.y - from.y);
    face(
      [corner(from, bottom), corner(to, bottom), corner(to, top), corner(from, top)],
      [(to.y - from.y) / side, -(to.x - from.x) / side, 0],
    );
  });
  return withMeshKey(mesh);
}

/** The floor plan of a scene without any wall. */
export const MOCK_EMPTY_PLAN = {
  cutPolygons: [],
  outlines: [],
  hatchPatterns: [],
  pens: [],
  lines: [],
  lineTypes: [],
} as const satisfies Pick<
  StoreyScene,
  "cutPolygons" | "outlines" | "hatchPatterns" | "pens" | "lines" | "lineTypes"
>;

/** Pen 1 of the Pen Set „Standard“ of a new project. */
const MOCK_CONTOUR_PEN = { number: 1, color: "#000000", width: 0.13 };

/**
 * `scene` with its floor plan as the mock cuts it: every mesh of a wall is cut, without
 * Building Material, so each shows the outline of its plan (see {@link wallOutline}) in pen 1,
 * and there are no cut polygons. Its
 * lines are the outlines as contour, each closed. A slab (#303) lies below the cut plane, as
 * in the core: its outline seen from above (`view`), its arcs split into chords (#304), after
 * the walls; each of its cut-outs is one more line (#307), and its slope arrows (#314) and
 * slope dividers (#315) are lines of it after all the outlines. A window or door the cut
 * plane passes through cuts its wall apart (#332), an arched or round one as wide as its
 * outline at the plane (#439), also one hidden, among `holes` (by default
 * the openings of `scene`); after the slabs each opening of `scene` is the area of
 * its hole across its wall (see {@link openingOutline}), an outline without a line, which a
 * click hits. The cut plane lies 1.10 m above the Storey, so above the floor of a wall less
 * its offset `floorOf` (by default none), like the core (#302). Outline and cut-outs of a slab
 * are drawn with the pen and the Line Type of `contourOf` (#471, by default pen 1 and solid),
 * its slope arrows and slope dividers always solid in pen 1.
 */
export function withMockPlan(
  scene: MockStoreyScene,
  holes: readonly SceneOpening[] = openingsOf(scene),
  floorOf: (wallId: string) => number = () => 0,
  contourOf: (slabId: string) => { pen: number; lineType: string | null } = () => ({
    pen: MOCK_CONTOUR_PEN.number,
    lineType: null,
  }),
): MockStoreyScene {
  const slabs = scene.slabs ?? [];
  const openings = openingsOf(scene);
  // The second leg of a corner window cuts its partner wall and has its area there (#441).
  const allHoles = withLegs(holes, scene.walls);
  // The windows have their own lines in the core (#333), which the mock does not draw.
  const notWalls = new Set([
    ...slabs.map((slab) => slab.entityId),
    ...openings.map((opening) => opening.entityId),
    // The stairs (#609) come with {@link withStairPlans}.
    ...(scene.stairs ?? []).map((stair) => stair.entityId),
  ]);
  const outlines = [
    ...scene.meshes
      .filter((mesh) => !notWalls.has(mesh.entityId))
      .flatMap((mesh) =>
        cutByOpenings(
          wallOutline(
            mesh,
            scene.walls.find(({ entityId }) => entityId === mesh.entityId),
          ),
          allHoles
            .filter(({ hostId, bottom, top }) => {
              const plane = MOCK_CUT_PLANE - floorOf(hostId);
              return hostId === mesh.entityId && bottom <= plane && plane < top;
            })
            // An arched or round window as narrow as it is at the plane (#439).
            .map((opening) => atPlane(opening, MOCK_CUT_PLANE - floorOf(opening.hostId))),
          scene.walls.find(({ entityId }) => entityId === mesh.entityId),
        ).map((points) => ({
          entityId: mesh.entityId,
          points,
          pen: MOCK_CONTOUR_PEN.number,
          kind: "cut" as "cut" | "view",
          lineType: null as string | null,
        })),
      ),
    ...slabs.map((slab) => ({
      entityId: slab.entityId,
      points: ringPolyline(slab.outline),
      kind: "view" as const,
      ...contourOf(slab.entityId),
    })),
  ];
  const openingOutlines = withLegs(openings, scene.walls).flatMap((opening) => {
    const wall = scene.walls.find(({ entityId }) => entityId === opening.hostId);
    const points = wall === undefined ? [] : openingOutline(opening, wall);
    return points.length === 0
      ? []
      : [{ entityId: opening.entityId, points, pen: MOCK_CONTOUR_PEN.number, kind: "cut" as const }];
  });
  return {
    ...structuredClone(scene),
    ...MOCK_EMPTY_PLAN,
    outlines: [
      ...outlines.map(({ entityId, points, pen, kind }) => ({ entityId, points, pen, kind })),
      ...openingOutlines,
    ],
    pens: outlines.length === 0 ? [] : [MOCK_CONTOUR_PEN],
    lines: [
      ...[
        ...outlines,
        ...slabs.flatMap((slab) =>
          (slab.cutouts ?? []).map((cutout) => ({
            entityId: slab.entityId,
            points: ringPolyline(cutout),
            kind: "view" as const,
            ...contourOf(slab.entityId),
          })),
        ),
      ].map(({ entityId, points, pen, kind, lineType }) => ({
        entityId,
        points: [...points, ...points.slice(0, 1)],
        pen,
        kind: kind === "view" ? ("view" as const) : ("contour" as const),
        layer: null,
        lineType,
      })),
      // The slope arrows (#314), shaft and head, then the slope dividers (#315), in pen 1 and
      // the kind of the slab's contour.
      ...slabs.flatMap(({ entityId, slopes, slopeDividers }) =>
        (slopes ?? [])
          .flatMap(({ start, direction }) => slopeArrowLines(start, direction))
          .concat((slopeDividers ?? []).map(({ from, to }) => [from, to]))
          .map((points) => ({
            entityId,
            points,
            pen: MOCK_CONTOUR_PEN.number,
            kind: "view" as const,
            layer: null,
            lineType: null,
          })),
      ),
    ],
  };
}

/** A ring of a slab for {@link mockSlabMesh}: its corners in plan, arcs as chords. */
interface MockRing {
  readonly corners: readonly (readonly [number, number])[];
  /** The number of the edge that begins at each corner; by default counted from 1. */
  readonly edges?: readonly number[];
}

/**
 * `ring` round its area counter-clockwise if `ccw`, else clockwise, as the pieces from each
 * corner to the next one with the number of their edge.
 */
function piecesOf(
  { corners, edges = corners.map((_, index) => index + 1) }: MockRing,
  ccw: boolean,
): { from: readonly [number, number]; to: readonly [number, number]; edge: number }[] {
  const area = signedArea(corners.map(([x, y]) => ({ point: [x, y] as [number, number], bulge: 0 })));
  const forwards = (area >= 0) === ccw;
  const pieces = corners.map((from, index) => ({
    from,
    to: corners[(index + 1) % corners.length],
    edge: edges[index],
  }));
  return forwards
    ? pieces
    : pieces.reverse().map(({ from, to, edge }) => ({ from: to, to: from, edge }));
}

/**
 * The display mesh of a slab with `outline` (its corners in plan, arcs as chords), its top at `top` and
 * `thickness` thick, as the geometry engine sends it for one layer: top and bottom as a fan
 * from the first corner (right for the convex and star-shaped outlines of the tests), with
 * `cutouts` as triangles beside the holes, a rectangle per edge. Its groups name the faces
 * like the core (#478): `top`, `bottom`, `edge-<n>` with the number of each edge of `outline`
 * in `edges`, by default counted from 1, and `cutout-<k>-edge-<n>` of the cut-outs; their
 * Surfaces come with the state (see {@link slabMeshes}). For scenes of the mock (#303).
 */
export function mockSlabMesh(
  entityId: string,
  outline: readonly (readonly [number, number])[],
  top: number,
  thickness: number,
  { edges, cutouts = [] }: { edges?: readonly number[]; cutouts?: readonly MockRing[] } = {},
): MockMesh {
  const bottom = top - thickness;
  const mesh: Omit<MockMesh, "meshKey"> = {
    entityId,
    positions: [],
    normals: [],
    indices: [],
    layerIndex: 0,
    surfaceId: null,
    wireframe: false,
    groups: [],
  };
  const face = (
    name: string,
    corners: [number, number, number][],
    normal: [number, number, number],
    triangles: number[][] = corners.slice(2).map((_, index) => [0, index + 1, index + 2]),
  ) => {
    const first = mesh.positions.length / 3;
    const count = triangles.length * 3;
    const last = mesh.groups[mesh.groups.length - 1];
    if (last?.name === name) {
      last.count += count;
    } else {
      mesh.groups.push({ name, start: mesh.indices.length, count, surfaceId: null });
    }
    for (const corner of corners) {
      mesh.positions.push(...corner);
      mesh.normals.push(...normal);
    }
    mesh.indices.push(...triangles.flat().map((corner) => first + corner));
  };
  const around = piecesOf({ corners: outline, edges }, true);
  const holes = cutouts.map((cutout) => piecesOf(cutout, false));
  const corners = [around, ...holes].flat().map(({ from }) => from);
  const at = (z: number) => corners.map(([x, y]): [number, number, number] => [x, y, z]);
  if (holes.length === 0) {
    face("top", at(top), [0, 0, 1]);
    face("bottom", at(bottom).reverse(), [0, 0, -1]);
  } else {
    // Counter-clockwise seen from above; the corners count on from the outline to the holes.
    const [contour, ...inner] = [around, ...holes].map((ring) => ring.map(({ from }) => from));
    const triangles = trianglesOf(contour, inner);
    face("top", at(top), [0, 0, 1], triangles);
    face(
      "bottom",
      at(bottom),
      [0, 0, -1],
      triangles.map((triangle) => [...triangle].reverse()),
    );
  }
  const sides = (prefix: string, pieces: ReturnType<typeof piecesOf>) => {
    for (const { from, to, edge } of pieces) {
      const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
      face(
        `${prefix}edge-${edge}`,
        [
          [from[0], from[1], bottom],
          [to[0], to[1], bottom],
          [to[0], to[1], top],
          [from[0], from[1], top],
        ],
        // To the right of the piece: out of the outline, into the hole of a cut-out.
        [(to[1] - from[1]) / length, -(to[0] - from[0]) / length, 0],
      );
    }
  };
  sides("", around);
  holes.forEach((hole, index) => sides(`cutout-${index + 1}-`, hole));
  return withMeshKey(mesh);
}

/**
 * The outline of the wall `wall` seen from above: the convex hull of the vertices of `mesh`, which
 * a straight wall is; of an arc wall, which is not convex, the ring between its long faces.
 */
function wallOutline(mesh: MockMesh, wall: SceneWall | undefined): [number, number][] {
  return wall === undefined || (wall.arcAngle ?? 0) === 0
    ? convexHull(mesh.positions)
    : footprint(wall).map(({ x, y }) => [x, y]);
}

/** Height of the cut plane of the floor plan above the Storey in the mock (metres). */
const MOCK_CUT_PLANE = 1.1;

/**
 * The pieces of the outline `points` of the wall `wall` beside the holes of `openings`,
 * those of its openings the cut plane passes through, like the notches of the core: the outline
 * cut at the reveals of each opening (square to its chord through its ends, or splayed and with
 * a rebate, #343, {@link revealSides}), the pieces from the start of the wall to its end.
 * Without an opening the outline itself.
 */
function cutByOpenings(
  points: [number, number][],
  openings: readonly SceneOpening[],
  wall: SceneWall | undefined,
): [number, number][][] {
  let pieces = [points];
  const along = [...openings].sort((a, b) => a.centerDistance - b.centerDistance);
  for (const opening of along) {
    const sides = wall === undefined ? null : revealSides(opening, wall);
    if (sides === null) {
      continue;
    }
    const clipped = (piece: [number, number][], by: ((point: [number, number]) => number)[]) =>
      by.reduce((kept, side) => clippedTo(kept, side), piece);
    pieces = pieces.flatMap((piece) =>
      [clipped(piece, sides.before), clipped(piece, sides.after)].filter(
        (clipped) =>
          clipped.length >= 3 &&
          Math.abs(signedArea(clipped.map((point) => ({ point, bulge: 0 })))) > 1e-12,
      ),
    );
  }
  return pieces;
}

/**
 * The convex polygon `points` where `side` is 0 or more, cut at the line where it is 0 (the
 * step of Sutherland and Hodgman for one line), rounded like the coordinates of the mock.
 */
function clippedTo(
  points: readonly [number, number][],
  side: (point: [number, number]) => number,
): [number, number][] {
  const kept: [number, number][] = [];
  points.forEach((point, index) => {
    const next = points[(index + 1) % points.length];
    const [a, b] = [side(point), side(next)];
    if (a >= 0) {
      kept.push(point);
    }
    if ((a >= 0) !== (b >= 0)) {
      const t = a / (a - b);
      kept.push([
        roundCoordinate(point[0] + (next[0] - point[0]) * t),
        roundCoordinate(point[1] + (next[1] - point[1]) * t),
      ]);
    }
  });
  return kept;
}

/**
 * The convex hull in plan of the points `positions` (consecutive x, y, z), counter-clockwise
 * from the lowest point on the left.
 */
function convexHull(positions: readonly number[]): [number, number][] {
  const points: [number, number][] = [];
  for (let index = 0; index + 2 < positions.length; index += 3) {
    points.push([positions[index], positions[index + 1]]);
  }
  points.sort(([ax, ay], [bx, by]) => ax - bx || ay - by);
  const cross = (o: [number, number], a: [number, number], b: [number, number]) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (sorted: [number, number][]) => {
    const hull: [number, number][] = [];
    for (const point of sorted) {
      while (hull.length >= 2 && cross(hull.at(-2)!, hull.at(-1)!, point) <= 0) {
        hull.pop();
      }
      hull.push(point);
    }
    hull.pop();
    return hull;
  };
  return [...half(points), ...half([...points].reverse())];
}

/** A new project as the core creates it: named after its folder, with one Storey. */
export function newProject(folder: string): MockContent {
  const name = folder.split(/[\\/]/).filter((part) => part !== "").at(-1) ?? folder;
  return mockProject(folder, name);
}

/**
 * `mesh`, the mesh of a wall with the axis `from`, stretched along it to the axis `to`,
 * which lies on the same line: each vertex keeps its distance beside the axis and its z,
 * and its share of the length.
 */
export function stretched(
  mesh: MockMesh,
  from: SceneWall["axis"],
  to: SceneWall["axis"],
): MockMesh {
  const [[startX, startY], [endX, endY]] = from;
  const length = Math.hypot(endX - startX, endY - startY);
  const [ux, uy] = [(endX - startX) / length, (endY - startY) / length];
  const [[newStartX, newStartY], [newEndX, newEndY]] = to;
  const positions = [...mesh.positions];
  for (let index = 0; index < positions.length; index += 3) {
    const [dx, dy] = [positions[index] - startX, positions[index + 1] - startY];
    const along = dx * ux + dy * uy;
    const share = along / length;
    positions[index] = newStartX + share * (newEndX - newStartX) + dx - along * ux;
    positions[index + 1] = newStartY + share * (newEndY - newStartY) + dy - along * uy;
  }
  return { ...mesh, positions };
}

/**
 * The display mesh of `wall` (see {@link mockWallMesh}), with the height and elevation of
 * `mesh`, e.g. the mesh of the wall before a change, or with the new `height`.
 */
export function rebuiltMesh(
  mesh: MockMesh,
  wall: SceneWall,
  height: number | null = null,
): MockMesh {
  const heights = mesh.positions.filter((_, index) => index % 3 === 2);
  const elevation = Math.min(...heights);
  const [[startX, startY], [endX, endY]] = wall.axis;
  return mockWallMesh(
    wall.entityId,
    { x: startX, y: startY },
    { x: endX, y: endY },
    {
      thickness: wall.thickness,
      referenceOffset: wall.referenceOffset,
      arcAngle: wall.arcAngle,
      elevation,
      height: height ?? Math.max(...heights) - elevation,
    },
  );
}

/**
 * `part`, a wall or a mesh of a scene, marked `locked` if its ID is among `locked` (#171);
 * otherwise as it is, open.
 */
function withLock<Part extends { entityId: string; locked?: boolean }>(
  part: Part,
  locked: ReadonlySet<string>,
): Part {
  return locked.has(part.entityId) ? { ...part, locked: true } : part;
}

/**
 * A copy of the project of `state`, the state of the open project, for an answer: with the
 * names of its next Undo Steps `history`, the floor plan of each Storey (see
 * {@link withMockPlan}) drawn with the Pen Set `planPenSets` chose for it, and the scene of
 * all Storeys made from its Storeys' scenes. Walls on a hidden Layer are left out of every
 * scene, like in the core, and so are slabs, windows and doors; the mock keeps them in the
 * state, so that they come back when the Layer is shown again (the hole of a window stays in
 * the plan of its wall). The meshes of walls on a Layer shown as wireframe are wireframe. The
 * diagnostics are those of the project, the warnings of the slopes (see `slopeWarnings`) and
 * those of the openings that no longer touch their walls (see `detachedErrors`, ADR 0018).
 * The state names the Umbau-Filter `renovationFilter`, like the core.
 *
 * Every scene of the mock comes from here, so this is the one place where a mesh gets its Mesh
 * Key and its geometry goes into the mesh store of the mock (#620), so that the answer only names
 * it (#623).
 */
export function derivedState(
  state: MockProjectState,
  planPenSets: ReadonlyMap<string, string>,
  renovationFilter: RenovationFilter,
  history: Pick<ProjectState, "undo" | "undoSteps" | "redo">,
): ProjectState {
  const copy = structuredClone(state.project);
  // Slabs lie on a Layer too (#306): on a hidden one they are left out, on a locked one marked;
  // and so do windows and doors (#332), whose holes stay in their walls.
  const onLayers = (which: (layer: MockAttributeEntry) => boolean) =>
    new Set([
      ...wallsOnLayers(state, which),
      ...slabsOnLayers(state, which),
      ...openingsOnLayers(state, which),
      ...stairsOnLayers(state, which),
    ]);
  // Hidden by a Layer or by the Umbau-Filter of the session (#326).
  const hidden = new Set([
    ...onLayers((layer) => layer.values.visible === false),
    ...hiddenByRenovationFilter(state, renovationFilter),
  ]);
  const wireframe = onLayers((layer) => layer.values.wireframe === true);
  // Walls on a locked Layer stay, marked, like in the core (#171).
  const locked = onLayers((layer) => layer.values.locked === true);
  const shown = copy.scenes.map((scene) => {
    const parts = stairParts(state, scene.storeyId);
    return withSurfaces(state, {
      ...scene,
      meshes: [...scene.meshes, ...windowMeshes(state, withOpenings(scene)), ...parts.meshes]
        .filter((mesh) => !hidden.has(mesh.entityId))
        .flatMap((mesh) => slabMeshes(state, scene.slabs ?? [], mesh))
        .map((mesh) => withLock({ ...mesh, wireframe: wireframe.has(mesh.entityId) }, locked))
        .map((mesh) => withMeshKey(withAiAccess(mesh, state.lockedForAi))),
      walls: scene.walls
        .filter((wall) => !hidden.has(wall.entityId))
        .map((wall) => withAiAccess(withLock(wall, locked), state.lockedForAi)),
      slabs: scene.slabs
        ?.filter((slab) => !hidden.has(slab.entityId))
        .map((slab) => withAiAccess(withLock(slab, locked), state.lockedForAi)),
      // Each window and door where its wall puts it now, with where it reaches beyond it (#331,
      // ADR 0018).
      openings: withOpenings(scene, (opening) => pocketOf(state, opening))
        .openings?.filter((opening) => !hidden.has(opening.entityId))
        .map((opening) => withAiAccess(withLock(opening, locked), state.lockedForAi)),
      // The stairs (#609), which the state keeps beside its scenes; none where there are none.
      ...(parts.stairs.length === 0
        ? {}
        : {
            stairs: parts.stairs
              .filter((stair) => !hidden.has(stair.entityId))
              .map((stair) => withAiAccess(withLock(stair, locked), state.lockedForAi)),
          }),
    });
  });
  return {
    ...copy,
    // The warnings of the slopes of flat roofs (#314) follow from the slabs and the Project
    // Settings, like the kernel validates them anew after every change.
    diagnostics: [...copy.diagnostics, ...slopeWarnings(state), ...detachedErrors(state), ...narrowDoorHints(state), ...slideBeyondWallHints(state), ...pocketErrors(state)],
    scenes: shown
      .map((scene, index) =>
        withMockPlan(
          scene,
          withOpenings(copy.scenes[index]).openings ?? [],
          (wallId) => Number(state.parameters.get(wallId)?.baseOffset ?? 0),
          (slabId) => slabContour(state, slabId),
        ),
      )
      .map((scene) => withStairPlans(state, scene))
      .map((scene) =>
        withPlanKeys(
          withPlanPens(state, planPenSets, withLineTypes(state, state.meshes.named(scene))),
          state.meshes,
        ),
      ),
    allStoreysScene: state.meshes.named<AllStoreysScene>(mockAllStoreysScene(shown)),
    ...history,
    penSets: state.attributes.penSet.map(({ id, values }) => ({
      id,
      name: String(values.name ?? ""),
    })),
    renovationFilter,
  };
}

/**
 * `mesh` as it is, unless it is that of one of `slabs` (#478): then like the core one mesh per
 * layer, each with the Surface of its Building Material and its groups with the one their
 * faces show (see {@link slabSurface}).
 */
function slabMeshes(
  state: MockProjectState,
  slabs: readonly SceneSlab[],
  mesh: MockMesh,
): MockMesh[] {
  const slab = slabs.find(({ entityId }) => entityId === mesh.entityId);
  const values = slab === undefined ? null : slabParameters(state, slab.entityId);
  if (slab === undefined || values === null) {
    return [mesh];
  }
  const layers =
    values.structure === "assembly"
      ? slabLayerMeshes(slab, slabLayers(values, state.attributes))
      : [mesh];
  return layers.map((layer) => ({
    ...mesh,
    ...layer,
    surfaceId: slabSurface(state, slab.entityId, layer.layerIndex),
    groups: layer.groups.map((group) => ({
      ...group,
      surfaceId: slabSurface(state, slab.entityId, layer.layerIndex, group.name),
    })),
  }));
}

/** `scene` with the Surfaces of the project in `state` its meshes use and it does not name yet. */
function withSurfaces(state: MockProjectState, scene: MockStoreyScene): MockStoreyScene {
  const missing = usedSurfaces(scene.meshes).filter(
    (used) => !scene.surfaces.some(({ id }) => id === used),
  );
  const added = missing.flatMap((used) =>
    state.attributes.surface
      .filter(({ id }) => id === used)
      .map(
        ({ id, values }): SceneSurface => ({
          id,
          name: String(values.name ?? ""),
          color: String(values.color ?? ""),
          texture: typeof values.texture === "string" ? values.texture : null,
          textureSize: [Number(values["textureSize.0"] ?? 1), Number(values["textureSize.1"] ?? 1)],
          roughness: Number(values.roughness ?? 0),
          metalness: Number(values.metalness ?? 0),
          transparency: Number(values.transparency ?? 0),
          textureAlpha: values.textureAlpha === true,
          emission:
            typeof values["emission.color"] === "string"
              ? {
                  color: values["emission.color"],
                  strength: Number(values["emission.strength"] ?? 1),
                }
              : null,
        }),
      ),
  );
  return { ...scene, surfaces: [...scene.surfaces, ...added] };
}

/**
 * The body of each window of `scene` with a frame or a sill (#333), as the mock draws it: one
 * mesh with the ID of the window, the box of its rough opening less the installation gap,
 * across its wall and 1 cm beyond either face, since the mock's wall has no hole; without the
 * groups of its parts, which the core names (`frame`, `glass`, `sill-*`). An empty window
 * without sills has none, like in the core.
 */
function windowMeshes(state: MockProjectState, scene: MockStoreyScene): MockMesh[] {
  return openingsOf(scene).flatMap((opening) => {
    const wall = scene.walls.find(({ entityId }) => entityId === opening.hostId);
    const values = openingParameters(state, opening.entityId);
    const [from, to] = opening.ends;
    const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
    if (
      opening.kind !== "window" ||
      wall === undefined ||
      values === null ||
      length === 0 ||
      (values.windowKind === "empty" && values.sillInterior !== true && values.sillExterior !== true)
    ) {
      return [];
    }
    const gap = Number(values.installationGap ?? 0.01);
    const along = (distance: number) => ({
      x: from[0] + ((to[0] - from[0]) / length) * distance,
      y: from[1] + ((to[1] - from[1]) / length) * distance,
    });
    // The floor of the wall: the lowest z of its mesh.
    const heights = (
      scene.meshes.find(({ entityId }) => entityId === wall.entityId)?.positions ?? []
    ).filter((_, index) => index % 3 === 2);
    const elevation = heights.length === 0 ? 0 : Math.min(...heights);
    return [
      mockWallMesh(opening.entityId, along(gap), along(length - gap), {
        thickness: wall.thickness + 0.02,
        height: opening.top - opening.bottom - 2 * gap,
        elevation: elevation + opening.bottom + gap,
        referenceOffset: wall.referenceOffset + 0.01,
      }),
    ];
  });
}

/**
 * `scene` drawn with the Pen Set of its floor plan, like the core (#185): the one
 * `planPenSets` chose for its Storey if `state` has it, else the first; its pens are those of
 * that Pen Set which its outlines and lines use.
 */
function withPlanPens(
  state: MockProjectState,
  planPenSets: ReadonlyMap<string, string>,
  scene: StoreyScene,
): StoreyScene {
  const penSets = state.attributes.penSet;
  const chosen = planPenSets.get(scene.storeyId);
  const penSet = penSets.find((entry) => entry.id === chosen) ?? penSets[0];
  if (penSet === undefined) {
    return { ...scene, pens: [], penSetId: null };
  }
  const pens = Array.isArray(penSet.values.pens) ? penSet.values.pens : [];
  const cell = (pen: ParameterSetting[], key: string) =>
    pen.find((setting) => setting.key === key)?.value;
  // „Umbau“ draws each component in the colour of its Renovation Status (#327), new without
  // one, like the core.
  const byStatus = colorsByRenovationStatus(penSet.values);
  const statusOf = (entityId: string) => {
    const status = (state.parameters.get(entityId) ?? findStair(state, entityId)?.values)
      ?.renovationStatus;
    return status === "demolish" || status === "existing" ? status : "new";
  };
  const entityIds = [
    ...scene.walls,
    ...(scene.slabs ?? []),
    ...openingsOf(scene),
    ...(scene.stairs ?? []),
  ].map((component) => component.entityId);
  const used = new Set([...scene.outlines, ...scene.lines].map(({ pen }) => pen));
  return {
    ...scene,
    penSetId: penSet.id,
    ...(byStatus
      ? {
          renovationColors: MOCK_RENOVATION_PLAN_COLORS.map(({ status, color }) => ({
            status,
            color,
            entityIds: entityIds.filter((entityId) => statusOf(entityId) === status),
          })),
        }
      : {}),
    pens: [...used].sort((a, b) => a - b).flatMap((number) =>
      pens
        .filter((pen) => cell(pen, "number") === number)
        .map((pen) => ({
          number,
          color: String(cell(pen, "color")),
          width: Number(cell(pen, "width")),
        })),
    ),
  };
}

/**
 * `scene` of the open project in `state` with the Line Type of each wall's contour at its
 * contour and view lines and the Line Types its lines use, like the core (#178): a missing
 * one, or one the mock lacks, is solid. The lines of the slabs have theirs already (#471).
 */
function withLineTypes(state: MockProjectState, scene: StoreyScene): StoreyScene {
  const known = new Map(state.attributes.lineType.map((entry) => [entry.id, entry.values]));
  const lines = scene.lines.map((line) => {
    const id = wallParameters(state, line.entityId)?.cutContourLineTypeRef;
    const contour = line.kind === "contour" || line.kind === "view";
    return contour && typeof id === "string" && known.has(id) ? { ...line, lineType: id } : line;
  });
  const used = [...new Set(lines.flatMap((line) => line.lineType ?? []))];
  const lineTypes = used.map((id) => {
    if (id === HIDDEN_LINE_TYPE) {
      return {
        id,
        kind: "dashed" as const,
        dashes: [{ dash: 1, gap: 0.5 }],
        scale: "paper" as const,
      };
    }
    const values = known.get(id) ?? {};
    const rows = Array.isArray(values.dashes) ? values.dashes : [];
    const cell = (row: ParameterSetting[], key: string) =>
      Number(row.find((setting) => setting.key === key)?.value ?? 0);
    return {
      id,
      kind: values.kind === "dashed" ? ("dashed" as const) : ("solid" as const),
      dashes: rows.map((row) => ({ dash: cell(row, "dash"), gap: cell(row, "gap") })),
      scale: values.scale === "model" ? ("model" as const) : ("paper" as const),
    };
  });
  return { ...scene, lines, lineTypes };
}
