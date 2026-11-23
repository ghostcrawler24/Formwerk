import type { ProjectState, SceneWall, WallAdjust, WallEndRef } from "../../BackendClient";
import { adjustedWalls } from "../../../plan/WallAdjust";
import { connectionEdits } from "../Connections";
import { changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { withShiftedOpenings } from "../Openings";
import { rebuiltMesh } from "../Scene";

/**
 * „Anpassen“ like the kernel (see `adjustedWalls`): the end of each of the walls `wallIds`
 * nearer to the wall `targetWall` goes onto the line through its reference line and is
 * connected to it as a T, or as a corner on an end of it; a moved end leaves its
 * connections, and a T joint whose end no longer lies on an adjusted wall dissolves. Walls
 * parallel to the target stay as they are, and the notice names them. The kernel's invalid
 * changes are errors with its text. The mock adjusts only walls of the target's Storey.
 * Windows and doors of a wall whose start moves keep their place in plan (see
 * `withShiftedOpenings`); one that no longer touches its wall is the error that blocks the
 * change, one that reaches beyond it is allowed (ADR 0018).
 */
export function adjustWalls({ wallIds, targetWall }: WallAdjust): MockChange {
  return (state) => {
    const { project } = state;
    if (wallIds.length === 0) {
      return invalid("invalid change: adjusting needs at least one wall");
    }
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === targetWall),
    );
    const target = scene?.walls.find((wall) => wall.entityId === targetWall);
    if (scene === undefined || target === undefined) {
      return invalid(`invalid change: ${targetWall} is no wall of the project`);
    }
    if ((target.arcAngle ?? 0) !== 0) {
      return invalid(`invalid change: adjusting to ${targetWall} comes later for arc walls`);
    }
    const walls: SceneWall[] = [];
    for (const id of wallIds) {
      if (id === targetWall) {
        return invalid(`invalid change: ${id} is the target wall and cannot be adjusted to itself`);
      }
      const wall = scene.walls.find((candidate) => candidate.entityId === id);
      if (wall === undefined) {
        return invalid(`invalid change: ${id} is no wall of the project`);
      }
      if ((wall.arcAngle ?? 0) !== 0) {
        return invalid(`invalid change: adjusting ${id} comes later for arc walls`);
      }
      walls.push(wall);
    }

    const { adjusted, parallel } = adjustedWalls(walls, target);
    const edits = connectionEdits(scene.walls);
    for (const { wall, axis } of adjusted) {
      const [[startX, startY], [endX, endY]] = axis;
      edits.walls.get(wall.entityId)!.axis = [
        [startX, startY],
        [endX, endY],
      ];
    }
    for (const { wall, end, moved } of adjusted) {
      if (moved) {
        edits.leave({ wallId: wall.entityId, end });
      }
    }
    for (const { wall } of adjusted) {
      edits.dissolveDetached(wall.entityId);
    }
    for (const { wall, end, joint } of adjusted) {
      const own: WallEndRef = { wallId: wall.entityId, end };
      if (joint?.kind === "corner") {
        edits.connect(own, { wallId: targetWall, end: joint.end });
      } else if (joint?.kind === "tee") {
        edits.tee(own, targetWall);
      }
    }
    edits.tidy();
    const notice =
      parallel.length === 0
        ? null
        : `Parallel zur Ziel-Wand und daher nicht angepasst: ${parallel.join(", ")}.`;

    // Like the kernel: how far each moved start went along its old axis, towards the end.
    const shifted = adjusted
      .filter(({ end, moved }) => moved && end === "start")
      .reduce((of, { wall, axis }) => {
        const [[startX, startY], [endX, endY]] = wall.axis;
        const length = Math.hypot(endX - startX, endY - startY);
        const by =
          ((axis[0][0] - startX) * (endX - startX) + (axis[0][1] - startY) * (endY - startY)) /
          length;
        return withShiftedOpenings(of, wall.entityId, by);
      }, scene);
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((candidate) =>
        candidate !== scene
          ? candidate
          : {
              ...shifted,
              walls: candidate.walls.map((other) => edits.walls.get(other.entityId) ?? other),
              meshes: candidate.meshes.map((mesh) =>
                adjusted.some(({ wall, moved }) => moved && wall.entityId === mesh.entityId)
                  ? rebuiltMesh(mesh, edits.walls.get(mesh.entityId)!)
                  : mesh,
              ),
            },
      ),
    };
    if (JSON.stringify(changed) === JSON.stringify(project)) {
      // Like the core: a change that changes no file is no Undo Step.
      return noChange(notice);
    }
    return changedTo({ ...state, project: changed }, { notice });
  };
}
