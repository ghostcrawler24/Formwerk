/*
 * The corner window (Eckfenster, #440, #441) in the mock: a window with `corner` runs over the
 * L corner at one end of the axis of its wall into the partner wall, which is never stored but
 * computed from the connection there, like the kernel (`component/opening/corner.rs`): exactly
 * one wall end connected to that end (L), no T joint, both walls straight. Both legs measure
 * along their axes from the crossing of the axes: the own leg ends there, the second leg
 * starts there in the partner wall. The scene keeps the second leg in `SceneOpening.corner`;
 * the plan draws and cuts it like an opening of the partner wall (see {@link withLegs}).
 */

import type { SceneCorner, SceneOpening, SceneWall, WallEnd } from "../BackendClient";
import { cornerGeometry } from "../../plan/CornerWindow";

/** The code of the Validation Error „Eckfenster ohne Ecke“, as the kernel gives it. */
export const CORNER_WITHOUT_CONNECTION = "cornerWithoutConnection";

/** The code of the Validation Error „Eckfenster nicht an der Ecke“, as the kernel gives it. */
export const CORNER_WINDOW_NOT_AT_CORNER = "cornerWindowNotAtCorner";

/** The own leg ends at the corner within this many metres, as in the kernel. */
export const AT_CORNER_TOLERANCE = 1e-6;

export { cornerGeometry };

/** What the record of a corner window says of its corner. */
export interface CornerSpec {
  readonly end: WallEnd;
  readonly legWidth: number;
  /** Width of the corner post; `null` for a corner all of glass. */
  readonly post: number | null;
}

/** The corner of `opening` in the scene for `spec`; `undefined` without an L corner. */
export function sceneCorner(
  opening: Pick<SceneOpening, "hostId">,
  walls: readonly SceneWall[],
  spec: CornerSpec,
): SceneCorner | undefined {
  const wall = walls.find(({ entityId }) => entityId === opening.hostId);
  const geometry = wall === undefined ? null : cornerGeometry(wall, walls, spec.end, spec.legWidth);
  return geometry === null
    ? undefined
    : {
        partnerId: geometry.partner.entityId,
        end: spec.end,
        legWidth: spec.legWidth,
        legEnds: geometry.legEnds,
        ...(spec.post === null ? {} : { postWidth: spec.post }),
      };
}

/** `opening` with its corner worked out anew from `walls`; without it if the L corner is gone. */
export function withCorner(opening: SceneOpening, walls: readonly SceneWall[]): SceneOpening {
  const { corner, ...rest } = opening;
  if (corner === undefined || corner === null) {
    return opening;
  }
  const refreshed = sceneCorner(opening, walls, {
    end: corner.end,
    legWidth: corner.legWidth,
    post: corner.postWidth ?? null,
  });
  return refreshed === undefined ? rest : { ...rest, corner: refreshed };
}

/**
 * The second leg of the corner window `opening` read as an opening of the partner wall: its
 * centre and width those of the leg, its place above the floor that of the own leg, its
 * exterior side outside the corner like that of the own leg; `null` for any other opening.
 */
export function legOf(opening: SceneOpening, walls: readonly SceneWall[]): SceneOpening | null {
  const { corner } = opening;
  const wall = walls.find(({ entityId }) => entityId === opening.hostId);
  if (corner === undefined || corner === null || wall === undefined) {
    return null;
  }
  const geometry = cornerGeometry(wall, walls, corner.end, corner.legWidth);
  if (geometry === null) {
    return null;
  }
  const { corner: _, protrudes: __, ...rest } = opening;
  return {
    ...rest,
    hostId: geometry.partner.entityId,
    centerDistance: geometry.legCentre,
    width: corner.legWidth,
    ends: geometry.legEnds,
    exteriorSide: geometry.partnerExterior(opening.exteriorSide ?? "left"),
  };
}

/** `openings` with the second leg of each corner window after it, among the openings of its partner wall. */
export function withLegs(
  openings: readonly SceneOpening[],
  walls: readonly SceneWall[],
): SceneOpening[] {
  return openings.flatMap((opening) => {
    const leg = legOf(opening, walls);
    return leg === null ? [opening] : [opening, leg];
  });
}
