import type { ProjectState, SceneWall, WallEndRef } from "../../BackendClient";
import { WALL_ENDS, endIndex, lineCrossing, roundedPoint } from "../../../plan/WallPlan";
import { nearerEnd } from "../../../plan/WallAdjust";
import { changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { stretched } from "../Scene";

/**
 * Joins the walls `wallIds` of the scenes like the kernel: each moves the end of its axis
 * nearer to the intersection of both axes there (rounded to 1e-9 m), its mesh stretches
 * along, a moved end leaves the walls it was connected to, and both are connected there.
 * With the kernel's texts for the invalid changes; the mock has no openings, so every
 * join is accepted. One that changes nothing is no Undo Step.
 */
export function joinCorners(wallIds: string[]): MockChange {
  return (state) => {
    const { project } = state;
    if (wallIds.length !== 2) {
      return invalid(
        `invalid change: joining corners needs exactly two walls, not ${wallIds.length}`,
      );
    }
    const [firstId, secondId] = wallIds;
    if (firstId === secondId) {
      return invalid(
        `invalid change: joining corners needs two different walls, not ${firstId} twice`,
      );
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const pair = wallIds.map((id) => walls.find((wall) => wall.entityId === id));
    const unknown = wallIds.find((_, index) => pair[index] === undefined);
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no wall of the project`);
    }
    const [first, second] = pair as [SceneWall, SceneWall];
    const corner = roundedPoint(lineCrossing(first.axis, second.axis));
    if (corner === null) {
      return invalid(
        `invalid change: the axes of ${firstId} and ${secondId} are parallel and have no corner`,
      );
    }

    const joined = [first, second].map((wall) => {
      const end = nearerEnd(wall.axis, corner);
      const index = endIndex(end);
      const axis: SceneWall["axis"] = [wall.axis[0], wall.axis[1]];
      axis[index] = corner;
      const [x, y] = wall.axis[index];
      const moved = corner[0] !== x || corner[1] !== y;
      return { wall, own: { wallId: wall.entityId, end }, axis, moved };
    });
    const isMovedEnd = (ref: WallEndRef) =>
      joined.some(({ own, moved }) => moved && own.wallId === ref.wallId && own.end === ref.end);
    const changedWall = (wall: SceneWall): SceneWall => {
      const connections = { start: [...wall.connections.start], end: [...wall.connections.end] };
      // A moved end leaves the wall ends it was connected to, in both walls.
      for (const end of WALL_ENDS) {
        const own = { wallId: wall.entityId, end };
        connections[end] = connections[end].filter(
          (partner) => !isMovedEnd(own) && !isMovedEnd(partner),
        );
      }
      const join = joined.find(({ own }) => own.wallId === wall.entityId);
      if (join === undefined) {
        return { ...wall, connections };
      }
      const partner = (join === joined[0] ? joined[1] : joined[0]).own;
      const at = connections[join.own.end];
      if (!at.some((other) => other.wallId === partner.wallId && other.end === partner.end)) {
        at.push(partner);
      }
      return { ...wall, axis: join.axis, connections };
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(changedWall),
        meshes: scene.meshes.map((mesh) => {
          const join = joined.find((other) => other.wall.entityId === mesh.entityId);
          return join === undefined ? mesh : stretched(mesh, join.wall.axis, join.axis);
        }),
      })),
    };
    if (JSON.stringify(changed) === JSON.stringify(project)) {
      // Like the core: a change that changes no file is no Undo Step.
      return noChange();
    }
    return changedTo({ ...state, project: changed });
  };
}
