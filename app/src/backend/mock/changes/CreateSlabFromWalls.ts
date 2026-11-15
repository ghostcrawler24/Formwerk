import type { SlabFromWalls } from "../../BackendClient";
import { enclosedArea } from "../../../plan/SlabFromWalls";
import { invalid, type MockChange } from "../MockProject";
import { createSlab } from "./CreateSlab";
import { createSlabCutout } from "./CreateSlabCutout";

/**
 * „Decke aus Wänden“ (#317, Zauberstab) like the kernel (`slab_from_walls.rs`): the area round
 * the point that the walls of the Storey of the scene enclose (see {@link enclosedArea}) becomes
 * a new slab as „Decke anlegen“ makes it, or with `slabId` a cut-out of that slab as „Aussparung
 * anlegen“ makes it. A point in a wall or in no enclosed area is an error with the kernel's text.
 */
export function createSlabFromWalls(wand: SlabFromWalls): MockChange {
  return (state, numbers) => {
    const walls = state.project.scenes.find((scene) => scene.storeyId === wand.baseStorey)?.walls ?? [];
    const area = enclosedArea(walls, wand.baseStorey, wand.point, wand.edge);
    if (area.kind === "none") {
      return invalid(`invalid change: ${area.reason}`);
    }
    const ring = area.outline.map(({ point, bulge }) => ({
      point: [point[0], point[1]] as [number, number],
      bulge,
    }));
    return wand.slabId == null
      ? createSlab({ baseStorey: wand.baseStorey, outline: ring, parameters: wand.parameters })(
          state,
          numbers,
        )
      : createSlabCutout({ slabId: wand.slabId, ring })(state, numbers);
  };
}
