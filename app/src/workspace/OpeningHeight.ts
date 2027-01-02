import type { ParameterValue, SceneSlab, SceneWall } from "../backend/BackendClient";
import { slabTopAt } from "../plan/SlabTop";
import { pointBeside, roundCoordinate } from "../plan/WallPlan";

/**
 * The reference of the height of an opening (Höhenbezug, `heightReference`) as far as the scene
 * of its Storey tells it, for the tools *Fenster* and *Tür* (#556): the kernel measures the
 * height of the opening from it (`opening/height.rs`), the scene has every opening above the
 * floor of its wall.
 */

/** What {@link referenceAboveFloor} reads of the scene of the Storey of the wall. */
export interface HeightScene {
  readonly slabs?: readonly SceneSlab[] | null;
}

/**
 * How far `reference` lies above the floor of `wall` for an opening with its centre `centre`
 * along it, like the kernel's `bottom_above_floor`: 0 for the floor itself (`wallBase`, also
 * without a value), the elevation of the Storey (`storey`), the project zero (`projectZero`),
 * or the top of the slab below the opening (`slabTop`), without one the floor. `null` where the
 * `elevation` is missing. None of it needs the body of the wall, which may come later (#667).
 */
export function referenceAboveFloor(
  reference: ParameterValue | null,
  wall: SceneWall,
  centre: number,
  scene: HeightScene,
  elevation: number | undefined,
): number | null {
  if (reference === "slabTop") {
    return slabAboveFloor(wall, centre, scene);
  }
  if (reference !== "projectZero" && reference !== "storey") {
    return 0;
  }
  const height = reference === "storey" ? elevation : 0;
  return height === undefined ? null : roundCoordinate(height - wall.floor);
}

/**
 * The top of the slab below the opening above the floor of `wall`, like the kernel's
 * `slab_below`: of the slabs at the centre whose top lies below that of the wall, the one
 * nearest its floor; 0 without one.
 */
function slabAboveFloor(wall: SceneWall, centre: number, scene: HeightScene): number {
  const point = pointBeside(wall, centre, 0);
  const [nearest] = (scene.slabs ?? [])
    .flatMap((slab) => slabTopAt(slab, point) ?? [])
    .map((top) => top - wall.floor)
    .filter((above) => above < wall.height)
    .sort((a, b) => Math.abs(a) - Math.abs(b));
  return roundCoordinate(nearest ?? 0);
}
