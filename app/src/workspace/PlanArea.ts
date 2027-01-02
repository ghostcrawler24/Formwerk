import type {
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
} from "../backend/BackendClient";
import { ringPolyline } from "../plan/Polygon";
import { joinedFootprint } from "../plan/SlabFromWalls";
import { stairLayout, stairOutlines } from "../plan/StairLayout";
import { StairLayoutError } from "../plan/StairLayoutError";
import { facesAcrossAxis, footprint, pointBeside, wallLength } from "../plan/WallPlan";
import type { ProjectPoint } from "../viewport";

/**
 * Where a component lies in plan by its data alone: for what needs to know it before its body is
 * built (#667). The sills of a window, which reach beyond its hole, are not in its data.
 */

/** The data of the components a scene has. */
export interface PlannedScene {
  readonly walls?: readonly SceneWall[];
  readonly slabs?: readonly SceneSlab[] | null;
  readonly openings?: readonly SceneOpening[] | null;
  readonly stairs?: readonly SceneStair[] | null;
}

/** A closed area in plan of the component `entityId`, which may have several, with its holes. */
export interface PlanArea {
  readonly entityId: string;
  readonly points: readonly ProjectPoint[];
  readonly holes: readonly (readonly ProjectPoint[])[];
}

/** The areas of the components of `scene` that `wanted` takes. */
export function planAreasOf(
  { walls = [], slabs, openings, stairs }: PlannedScene,
  wanted: (entityId: string) => boolean,
): PlanArea[] {
  const isWanted = ({ entityId }: { entityId: string }) => wanted(entityId);
  const byId = new Map(walls.map((wall) => [wall.entityId, wall]));
  return [
    ...walls.filter(isWanted).map((wall) => ({
      entityId: wall.entityId,
      points: joinedFootprint(wall, byId)?.map(pointOf) ?? footprint(wall),
      holes: [],
    })),
    ...(slabs ?? []).filter(isWanted).map(({ entityId, outline, cutouts }) => ({
      entityId,
      points: ringPolyline(outline).map(pointOf),
      holes: (cutouts ?? []).map((cutout) => ringPolyline(cutout).map(pointOf)),
    })),
    ...(openings ?? []).filter(isWanted).flatMap(({ entityId, hostId, centerDistance, width }) => {
      const wall = byId.get(hostId);
      return wall === undefined
        ? []
        : [{ entityId, points: openingArea(wall, centerDistance, width), holes: [] }];
    }),
    ...(stairs ?? []).filter(isWanted).flatMap(({ entityId, walkingLine, shape }) => {
      const layout = stairLayout({ ...shape, walkingLine });
      return layout instanceof StairLayoutError
        ? []
        : stairOutlines(layout).map((points) => ({
            entityId,
            points: points.map(pointOf),
            holes: [],
          }));
    }),
  ];
}

/**
 * The opening `width` wide with its centre `centre` along `wall`, in plan: the rectangle of its
 * chord across the wall, from its right face to its left one.
 */
export function openingArea(wall: SceneWall, centre: number, width: number): ProjectPoint[] {
  const [right, left] = facesAcrossAxis(wall);
  const from = Math.max(0, centre - width / 2);
  const to = Math.min(wallLength(wall), centre + width / 2);
  const point = (along: number, across: number) => pointOf(pointBeside(wall, along, across));
  return [point(from, right), point(to, right), point(to, left), point(from, left)];
}

const pointOf = ([x, y]: readonly [number, number]): ProjectPoint => ({ x, y });
