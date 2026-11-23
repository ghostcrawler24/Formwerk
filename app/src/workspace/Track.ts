import type { SceneWall } from "../backend/BackendClient";
import { alongAndAcross, axisArc, facesAcrossAxis } from "../plan/WallPlan";
import type { ProjectPoint, SnapKind } from "../viewport";

/*
 * The track (Spur) of the temporary guide lines (Temporäre Hilfslinien, M3.2): a small, pure
 * state beside the drawing aid. It takes the pointer moves with their time and what they snap
 * to, keeps a snap point (Fangpunkt) the pointer rests on for {@link DWELL_MILLISECONDS}
 * (at most {@link KEPT_POINTS}, the oldest goes), and the last straight wall the pointer went
 * over. The drawing aid draws the track lines (Spurlinien) from it (see `drawingAid`).
 * UI state only: never stored, no undo step.
 */

/** How long, in ms, the pointer must rest on a snap point for it to be kept. */
export const DWELL_MILLISECONDS = 500;
/** How many points the track keeps at most; a new one pushes out the oldest. */
export const KEPT_POINTS = 2;

/** A kept point (gemerkter Punkt): the snap point and its kind, e.g. „Endpunkt“. */
export interface KeptPoint {
  readonly point: ProjectPoint;
  readonly snap: SnapKind;
}

/** What the drawing aid draws track lines from. */
export interface Track {
  /** The kept points, oldest first. */
  readonly points: readonly KeptPoint[];
  /** The ID of the last straight wall the pointer went over, `null` for none. */
  readonly wall: string | null;
}

/** The track with the point the pointer rests on, since when (ms), if it rests on one. */
export interface TrackState extends Track {
  readonly resting: {
    readonly point: KeptPoint;
    readonly since: number;
  } | null;
}

/** The track with nothing kept. */
export const EMPTY_TRACK: TrackState = {
  points: [],
  wall: null,
  resting: null,
};

/**
 * Kinds of snap that are lines, not points: resting on them keeps nothing. The user origin
 * draws its track lines anyway.
 */
const NOT_KEPT: ReadonlySet<SnapKind> = new Set<SnapKind>([
  "referenceLine",
  "edge",
  "guideLine",
  "gridLine",
  "userOrigin",
]);

/**
 * The track after a pointer move at `time` (ms): `snap` is the snap point under the pointer
 * (`null` beside every one, or with the snap off or Alt), `wall` the straight wall it lies
 * over (`undefined` to keep the last one). Resting on the same point keeps its time; a new
 * point starts it anew. Unchanged, the same object.
 */
export function trackMoved(
  track: TrackState,
  { snap, wall, time }: { snap: KeptPoint | null; wall: string | undefined; time: number },
): TrackState {
  const kept = snap !== null && !NOT_KEPT.has(snap.snap) ? snap : null;
  const same =
    kept !== null && track.resting !== null && samePoint(track.resting.point.point, kept.point);
  const resting = kept === null ? null : same ? track.resting : { point: kept, since: time };
  const nextWall = wall ?? track.wall;
  if (resting === track.resting && nextWall === track.wall) {
    return track;
  }
  return { ...track, resting, wall: nextWall };
}

/**
 * The track once the pointer has left the view, e.g. for the Pet Palette over it (#451): it
 * rests on no point any longer, the kept points stay. Unchanged, the same object.
 */
export function trackLeft(track: TrackState): TrackState {
  return track.resting === null ? track : { ...track, resting: null };
}

/**
 * The track at `time` (ms): once the pointer has rested on its point for
 * {@link DWELL_MILLISECONDS}, that point is kept, unless it is already; the oldest goes
 * beyond {@link KEPT_POINTS}.
 */
export function trackElapsed(track: TrackState, time: number): TrackState {
  const { resting } = track;
  if (resting === null || time - resting.since < DWELL_MILLISECONDS) {
    return track;
  }
  if (track.points.some(({ point }) => samePoint(point, resting.point.point))) {
    return track;
  }
  return {
    ...track,
    points: [...track.points, resting.point].slice(-KEPT_POINTS),
  };
}

/** When, in ms, the point the pointer rests on is kept; `null` for none. */
export function keptAt(track: TrackState): number | null {
  return track.resting === null ? null : track.resting.since + DWELL_MILLISECONDS;
}

function samePoint(a: ProjectPoint, b: ProjectPoint): boolean {
  return a.x === b.x && a.y === b.y;
}

/**
 * The straight wall of `walls` the pointer at `point` lies over: within its body or within
 * `radius` of it, strictly between its ends; the nearest to its reference line, the first
 * on a tie. `undefined` for none; arc walls give no track lines and do not count, unless
 * `withArcs`, e.g. to name an arc wall that cannot be the target of „Anpassen“.
 */
export function wallUnder(
  point: ProjectPoint,
  radius: number,
  walls: readonly SceneWall[],
  withArcs = false,
): string | undefined {
  let nearest: { wall: SceneWall; distance: number } | null = null;
  for (const wall of walls) {
    if (!withArcs && axisArc(wall) !== null) {
      continue;
    }
    const { along, across, length } = alongAndAcross(wall, point);
    const [right, left] = facesAcrossAxis(wall);
    if (!(along > 0 && along < length) || across < right - radius || across > left + radius) {
      continue;
    }
    const distance = Math.abs(across);
    if (nearest === null || distance < nearest.distance) {
      nearest = { wall, distance };
    }
  }
  return nearest?.wall.entityId;
}
