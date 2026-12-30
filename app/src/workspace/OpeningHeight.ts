import type {
  ParameterValue,
  SceneMesh,
  SceneSlab,
  SceneWall,
} from "../backend/BackendClient";
import { slabTopAt } from "../plan/SlabTop";
import { pointBeside, roundCoordinate } from "../plan/WallPlan";
import { meshCoordinate, type GeometryOf } from "./MeshNumbers";

/**
 * The reference of the height of an opening (Höhenbezug, `heightReference`) as far as the scene
 * of its Storey tells it, for the tools *Fenster* and *Tür* (#556): the kernel measures the
 * height of the opening from it (`opening/height.rs`), the scene has every opening above the
 * floor of its wall.
 */

/** What {@link referenceAboveFloor} reads of the scene of the Storey of the wall. */
export interface HeightScene {
  readonly meshes: readonly SceneMesh[];
  readonly slabs?: readonly SceneSlab[] | null;
}

/** Heights closer than this count as equal, in metres; a mesh has them less exactly. */
const TOLERANCE = 1e-4;

/**
 * How far `reference` lies above the floor of `wall` for an opening with its centre `centre`
 * along it, like the kernel's `bottom_above_floor`: 0 for the floor itself (`wallBase`, also
 * without a value), the elevation of the Storey (`storey`), the project zero (`projectZero`),
 * or the top of the slab below the opening (`slabTop`), without one the floor. `null` where the
 * scene does not tell: the floor of the wall (see {@link floorOf}) or a missing `elevation`.
 * `geometryOf` gives the geometry of the meshes of `scene`.
 */
export function referenceAboveFloor(
  reference: ParameterValue | null,
  wall: SceneWall,
  centre: number,
  scene: HeightScene,
  elevation: number | undefined,
  geometryOf: GeometryOf,
): number | null {
  if (reference !== "slabTop" && reference !== "projectZero" && reference !== "storey") {
    return 0;
  }
  if (reference === "slabTop") {
    return slabAboveFloor(wall, centre, scene, geometryOf);
  }
  const floor = floorOf(wall, scene.meshes, geometryOf);
  const height = reference === "storey" ? elevation : 0;
  return floor === null || height === undefined ? null : roundCoordinate(height - floor);
}

/**
 * The top of the slab below the opening above the floor of `wall`, like the kernel's
 * `slab_below`: of the slabs at the centre whose top lies below that of the wall, the one
 * nearest its floor; 0 without one, `null` where the scene does not tell.
 */
function slabAboveFloor(
  wall: SceneWall,
  centre: number,
  scene: HeightScene,
  geometryOf: GeometryOf,
): number | null {
  const point = pointBeside(wall, centre, 0);
  const tops = (scene.slabs ?? []).flatMap((slab) => slabTopAt(slab, point) ?? []);
  if (tops.length === 0) {
    return 0;
  }
  const floor = floorOf(wall, scene.meshes, geometryOf);
  if (floor === null) {
    return null;
  }
  const [nearest] = tops
    .map((top) => top - floor)
    .filter((above) => above < wall.height)
    .sort((a, b) => Math.abs(a) - Math.abs(b));
  return roundCoordinate(nearest ?? 0);
}

/**
 * The z of the floor of `wall`, the bottom of its meshes; `null` without them, or where they are
 * not as high as the wall: then a slab cuts it at the bottom or at the top.
 */
function floorOf(
  wall: SceneWall,
  meshes: readonly SceneMesh[],
  geometryOf: GeometryOf,
): number | null {
  let bottom = Infinity;
  let top = -Infinity;
  for (const { entityId, meshKey } of meshes) {
    if (entityId !== wall.entityId) {
      continue;
    }
    const positions = geometryOf(meshKey)?.positions ?? [];
    for (let index = 2; index < positions.length; index += 3) {
      bottom = Math.min(bottom, positions[index]);
      top = Math.max(top, positions[index]);
    }
  }
  // As a decimal, so that openings which touch do not overlap by the error of the mesh.
  return Math.abs(top - bottom - wall.height) < TOLERANCE ? meshCoordinate(bottom) : null;
}
