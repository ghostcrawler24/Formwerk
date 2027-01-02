import { memo, useCallback } from "react";

import type {
  CommentThread,
  ProjectState,
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
  StoreyScene,
} from "../backend/BackendClient";
import { middleOf } from "../plan/WalkingLine";
import { useAnswerEffect, useLoad, useProject } from "../project/ProjectContext";
import { COMMENT_THREADS } from "../project/questions";
import { useKeptState } from "../project/useKeptState";
import type { ProjectPoint, ViewportCamera } from "../viewport";
import { planSceneOf } from "./StoreyScenes";
import "./CommentBubbles.css";

/**
 * The speech bubbles of the open Comment Threads in the floor plan of the Storey `storeyId` (#388): one
 * at the middle of the first component of a thread that the project still has, if that
 * stands on this Storey; a resolved thread has none. `camera` is what the plan shows, so the
 * bubbles follow every zoom and move; a change of the comments loads the threads anew and the
 * bubble follows its component to the new scene. A click goes to `onShow` with the ID of the thread.
 * The layer lets every click through but the bubbles'.
 */
export const CommentBubbles = memo(function CommentBubbles({
  storeyId,
  savedViewId = null,
  camera,
  onShow,
}: {
  storeyId: string;
  /** The Saved View the plan shows, whose scene is one of its own (#599); `null` without one. */
  savedViewId?: string | null;
  /** What the plan shows now; `null` before it has reported. */
  camera: ViewportCamera | null;
  onShow: (threadId: string) => void;
}) {
  const load = useLoad();
  const [threads, setThreads] = useKeptState<readonly CommentThread[]>([]);
  useAnswerEffect(["comments"], (failed) => {
    let current = true;
    void load(COMMENT_THREADS).then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setThreads(result.data);
      } else {
        failed();
      }
    });
    return () => {
      current = false;
    };
  }, [load]);

  // Only where they stand, so that no other component moves them.
  const bubbles = useProject(
    useCallback(
      (project: ProjectState) =>
        bubblesOf(threads, project.scenes, planSceneOf(project, storeyId, savedViewId)),
      [threads, storeyId, savedViewId],
    ),
  );
  if (camera === null) {
    return null;
  }
  return (
    <div className="comment-bubbles">
      {bubbles.map(({ threadId, point }) => (
        <button
          key={threadId}
          type="button"
          className="comment-bubble"
          aria-label={`Kommentar ${threadId}`}
          title={`Kommentar ${threadId}`}
          style={
            {
              "--bubble-x": `${(point.x - camera.centre.x) * camera.pixelsPerMetre}px`,
              "--bubble-y": `${-(point.y - camera.centre.y) * camera.pixelsPerMetre}px`,
            } as React.CSSProperties
          }
          onClick={() => onShow(threadId)}
        >
          <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
            <path
              d="M3 3h12a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H8l-3.5 3v-3H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"
              fill="currentColor"
              stroke="none"
            />
          </svg>
        </button>
      ))}
    </div>
  );
});

/**
 * The bubbles on the plan `here`: of each open thread the first component in `objectRefs` that it
 * or any of `scenes` has, if it is the one of `here`, at its middle.
 */
function bubblesOf(
  threads: readonly CommentThread[],
  scenes: readonly StoreyScene[],
  here: StoreyScene,
): readonly { threadId: string; point: ProjectPoint }[] {
  return threads.flatMap((thread) => {
    if (thread.resolved) {
      return [];
    }
    const first = thread.objectRefs.find((id) =>
      [here, ...scenes].some((scene) => placeOf(scene, id) !== null),
    );
    const point = first === undefined ? null : placeOf(here, first);
    return point === null ? [] : [{ threadId: thread.id, point }];
  });
}

/** What {@link placeOf} needs of a scene: its walls, windows and doors, slabs and stairs. */
export interface PlacingScene {
  readonly walls: readonly SceneWall[];
  readonly openings?: readonly SceneOpening[] | null;
  readonly slabs?: readonly SceneSlab[] | null;
  readonly stairs?: readonly SceneStair[] | null;
}

/**
 * Where the component `entityId` stands in `scene`, in project coordinates: the middle of
 * the ends of a window or door, of the axis of a wall, the centre of the area of a slab, halfway
 * along the Walking Line of a stair; `null` for another component or one the scene lacks.
 */
export function placeOf(scene: PlacingScene, entityId: string): ProjectPoint | null {
  const opening = scene.openings?.find((candidate) => candidate.entityId === entityId);
  const ends =
    opening?.ends ?? scene.walls.find((candidate) => candidate.entityId === entityId)?.axis;
  if (ends !== undefined) {
    return { x: (ends[0][0] + ends[1][0]) / 2, y: (ends[0][1] + ends[1][1]) / 2 };
  }
  const slab = scene.slabs?.find((candidate) => candidate.entityId === entityId);
  if (slab !== undefined) {
    return centroidOf(slab);
  }
  const stair = scene.stairs?.find((candidate) => candidate.entityId === entityId);
  return stair === undefined ? null : middleOf(stair.walkingLine);
}

/**
 * The centre of the area of the outline of `slab`, ignoring the bulges of its arcs; the mean
 * of its points for an outline without area.
 */
function centroidOf(slab: SceneSlab): ProjectPoint | null {
  const points = slab.outline.map((corner) => corner.point);
  if (points.length === 0) {
    return null;
  }
  let area = 0;
  let x = 0;
  let y = 0;
  points.forEach(([x0, y0], index) => {
    const [x1, y1] = points[(index + 1) % points.length];
    const cross = x0 * y1 - x1 * y0;
    area += cross;
    x += (x0 + x1) * cross;
    y += (y0 + y1) * cross;
  });
  if (Math.abs(area) < 1e-9) {
    return {
      x: points.reduce((sum, [px]) => sum + px, 0) / points.length,
      y: points.reduce((sum, [, py]) => sum + py, 0) / points.length,
    };
  }
  return { x: x / (3 * area), y: y / (3 * area) };
}
