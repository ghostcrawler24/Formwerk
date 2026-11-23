import type { ProjectDiagnostic, SceneOpening } from "../BackendClient";
import { roundCoordinate } from "../../plan/WallPlan";
import { slidingKind } from "./Doors";
import type { MockProjectState } from "./MockProject";
import { openingParameters } from "./OpeningSettings";
import { openingRecordPath, openingsOf, type MockWindowParameters } from "./Openings";
import { MOCK_POCKET_CLEARANCE } from "./ProjectSettings";

/**
 * The wall pocket (Wandtasche, #443) of a sliding door that runs into its wall, like the kernel
 * (`door/pocket.rs`): a cavity in the middle of the wall beside the opening, on the side the
 * leaf runs to, as long as the leaf (the opening and the overlap) and as thick as the leaf and
 * the clearance of the Project Settings on either side, as high as the opening.
 */

/** The code of the Validation Error „Wandtasche überschneidet eine Öffnung“ (#443). */
export const POCKET_OVERLAP = "pocketOverlap";

/** The code of the Validation Error „Wand zu dünn für die Wandtasche“ (#443). */
export const WALL_TOO_THIN_FOR_POCKET = "wallTooThinForPocket";

/** The leaf of a pocket door as its pocket needs it: the side it runs to and its overlap. */
export interface MockPocketLeaf {
  /** Whether it runs to the end of the axis of the wall (`slideTo` `right`). */
  toEnd: boolean;
  overlap: number;
}

/** The leaf of the door with the values `values`, if it is a pocket door. */
export function pocketLeaf(values: MockWindowParameters | null | undefined): MockPocketLeaf | undefined {
  return values != null && slidingKind(values) === "pocket"
    ? { toEnd: values.slideTo === "right", overlap: Number(values.overlap ?? 0) }
    : undefined;
}

/**
 * From and to where the pocket of `opening` with its leaf `leaf` lies along its wall (metres
 * from the start of the axis), rounded like the kernel.
 */
export function pocketAlong(
  opening: Pick<SceneOpening, "centerDistance" | "width">,
  leaf: MockPocketLeaf,
): [number, number] {
  const length = opening.width + leaf.overlap;
  const edge = leaf.toEnd
    ? opening.centerDistance + opening.width / 2
    : opening.centerDistance - opening.width / 2 - length;
  return [roundCoordinate(edge), roundCoordinate(edge + length)];
}

/** Where the pocket of `opening` of `state` lies along its wall; `undefined` for none. */
export function pocketOf(state: MockProjectState, opening: SceneOpening): [number, number] | undefined {
  const leaf = opening.kind === "door" ? pocketLeaf(openingParameters(state, opening.entityId)) : undefined;
  return leaf === undefined ? undefined : pocketAlong(opening, leaf);
}

/**
 * The centre and the width of the opening of „In Wand einpassen“ for a pocket door with the
 * leaf `leaf` in a wall `length` long, like the kernel: opening and pocket shifted into the wall
 * together, or the opening narrowed so that both fill it; `undefined` for a wall shorter than
 * the overlap, whose opening is fitted alone.
 */
export function fittedWithPocket(
  opening: Pick<SceneOpening, "centerDistance" | "width">,
  leaf: MockPocketLeaf,
  length: number,
): [number, number] | undefined {
  const together = 2 * opening.width + leaf.overlap;
  let width = opening.width;
  let start = 0;
  if (together >= length) {
    width = (length - leaf.overlap) / 2;
    if (width <= 0) {
      return undefined;
    }
  } else {
    const [from, to] = pocketAlong(opening, leaf);
    const first = Math.min(from, opening.centerDistance - opening.width / 2);
    const last = Math.max(to, opening.centerDistance + opening.width / 2);
    start = Math.min(Math.max(first, 0), length - (last - first));
  }
  const centre = leaf.toEnd ? start + width / 2 : start + width + leaf.overlap + width / 2;
  return [centre, width];
}

/**
 * The kernel's Validation Errors of the pockets of every pocket door of `state`, as it
 * validates the project anew after every change: `wallTooThinForPocket` for a wall not thicker
 * than the pocket, and `pocketOverlap` for each other opening of the wall the pocket overlaps,
 * and for each pocket of another door with a smaller ID it overlaps.
 */
export function pocketErrors(state: MockProjectState): ProjectDiagnostic[] {
  const overlap = (a: [number, number], b: [number, number]) =>
    a[0] < b[1] - 1e-9 && b[0] < a[1] - 1e-9;
  const clearance = Number(state.projectInfo.pocketClearance ?? MOCK_POCKET_CLEARANCE);
  return state.project.scenes.flatMap((scene) => {
    const openings = openingsOf(scene);
    return openings.flatMap((opening) => {
      const pocket = pocketOf(state, opening);
      const wall = scene.walls.find(({ entityId }) => entityId === opening.hostId);
      if (pocket === undefined || wall === undefined) {
        return [];
      }
      const error = (code: string, message: string): ProjectDiagnostic => ({
        severity: "error",
        entityId: opening.entityId,
        recordPath: openingRecordPath(opening),
        message,
        code,
      });
      const errors: ProjectDiagnostic[] = [];
      const leaf = Number(openingParameters(state, opening.entityId)?.["leaf.thickness"] ?? 0);
      const needed = roundCoordinate(leaf + 2 * clearance);
      const thickness = roundCoordinate(wall.thickness);
      if (thickness <= needed + 1e-9) {
        errors.push(
          error(
            WALL_TOO_THIN_FOR_POCKET,
            `door ${opening.entityId} needs a pocket ${needed} m thick in its wall ${wall.entityId}, which is only ${thickness} m thick`,
          ),
        );
      }
      const up: [number, number] = [opening.bottom, opening.top];
      for (const other of openings) {
        if (other.hostId !== opening.hostId || other.entityId === opening.entityId) {
          continue;
        }
        const along: [number, number] = [
          other.centerDistance - other.width / 2,
          other.centerDistance + other.width / 2,
        ];
        const otherUp: [number, number] = [other.bottom, other.top];
        const otherPocket = other.entityId < opening.entityId ? pocketOf(state, other) : undefined;
        if (overlap(pocket, along) && overlap(up, otherUp)) {
          errors.push(
            error(
              POCKET_OVERLAP,
              `the pocket of door ${opening.entityId} overlaps ${other.kind} opening ${other.entityId}`,
            ),
          );
        } else if (otherPocket !== undefined && overlap(pocket, otherPocket) && overlap(up, otherUp)) {
          errors.push(
            error(
              POCKET_OVERLAP,
              `the pocket of door ${opening.entityId} overlaps the pocket of door ${other.entityId}`,
            ),
          );
        }
      }
      return errors;
    });
  });
}
