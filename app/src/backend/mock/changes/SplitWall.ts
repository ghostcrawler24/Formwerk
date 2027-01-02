import type { ProjectState, SceneWall, WallEnd, WallEndRef, WallSplit } from "../../BackendClient";
import { axisLength, onLineOfAxis } from "../../../plan/WallPlan";
import { sameEnd, unmetConnections } from "../Connections";
import { blockedBy, changedTo, invalid, nextWall, type MockChange } from "../MockProject";
import { withOpeningsInParts } from "../Openings";
import { rebuiltMesh } from "../Scene";
import { withOffsetsOf } from "../WallParameters";

/**
 * Splits a wall of the scenes like the kernel, without rounding: the wall keeps its ID up to
 * the target, its windows and doors from `distance` on go into the new wall (see
 * `withOpeningsInParts`, an opening that no longer touches its part blocks the change), the new wall
 * (the next wall ID, never given out again) runs from there to the old end with its
 * thickness and reference side, after the walls of its scene, with a mesh of the height and
 * elevation of the old one (see `mockWallMesh`). Both are connected at the target and to
 * `connections`; the connections of the old end go over to the new wall, in the partners
 * as well. An ID that is no wall of the scenes, a distance not between the ends and a
 * target on the line of the axis are the kernel's errors; an end of `connections` that does
 * not lie at the target is blocked with its text.
 */
export function splitWall({ wallId, distance, target, connections = [] }: WallSplit): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return invalid(`invalid change: ${wallId} is no wall of the project`);
    }
    const length = axisLength(wall.axis);
    if (!(distance > 0 && distance < length)) {
      return invalid(
        `invalid change: the split point of ${wallId} must lie between the ends of its axis, more than 0 and less than ${length} from its start, not ${distance}`,
      );
    }
    if (onLineOfAxis(wall.axis, target)) {
      return invalid(
        `invalid change: the target (${target[0]}, ${target[1]}) lies on the line of the axis of ${wallId}, so splitting it makes no new corner`,
      );
    }

    const { wallNumber, wallId: newId } = nextWall(project, numbers.wall);
    const oldEnd: WallEndRef = { wallId, end: "end" };
    const newStart: WallEndRef = { wallId: newId, end: "start" };
    const newEnd: WallEndRef = { wallId: newId, end: "end" };
    const first: SceneWall = {
      ...wall,
      axis: [wall.axis[0], target],
      connections: { start: wall.connections.start, end: [newStart, ...connections] },
    };
    const second: SceneWall = {
      ...wall,
      entityId: newId,
      axis: [target, wall.axis[1]],
      connections: { start: [oldEnd, ...connections], end: wall.connections.end },
    };
    const after = (other: SceneWall): SceneWall => {
      if (other.entityId === wallId) {
        return first;
      }
      const at = (end: WallEnd): WallEndRef[] => [
        ...other.connections[end].map((partner) => (sameEnd(oldEnd)(partner) ? newEnd : partner)),
        ...(connections.some(sameEnd({ wallId: other.entityId, end })) ? [oldEnd, newStart] : []),
      ];
      return { ...other, connections: { start: at("start"), end: at("end") } };
    };
    const unmet = unmetConnections([...walls.map(after), second]);
    if (unmet.length > 0) {
      return blockedBy(unmet);
    }

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
        const here = scene.walls.some((candidate) => candidate.entityId === wallId);
        return {
          ...withOpeningsInParts(scene, wallId, [[distance, newId]]),
          walls: [...scene.walls.map(after), ...(here ? [second] : [])],
          meshes: [
            ...scene.meshes.map((other) =>
              other.entityId === wallId ? rebuiltMesh(other, first) : other,
            ),
            ...(mesh === undefined ? [] : [rebuiltMesh(mesh, second)]),
          ],
        };
      }),
    };
    return changedTo(
      {
        ...state,
        project: changed,
        parameters: withOffsetsOf(state.parameters, [[newId, wallId]]),
      },
      { numbers: { wall: wallNumber } },
    );
  };
}
