import type { ProjectState, SceneWall, WallEnd, WallEndRef } from "../../BackendClient";
import { PLANE_TOLERANCE, distance as between } from "../../../plan/Plane";
import { axisArc } from "../../../plan/WallPlan";
import { offsetAxes } from "../../../plan/WallOffset";
import { endPoint } from "../Connections";
import { changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { rebuiltMesh } from "../Scene";

/**
 * Offsets the wall `wallId` like the kernel („Versetzen“): both axis points go `distance`
 * across to its left (radially on an arc, which keeps its arc angle), rounded to 1e-9 m.
 * At each end the straight neighbours follow to where their line crosses the new one (the
 * first places the end; on an arc only a radial neighbour, through the new end) and stay
 * connected; every other connection whose ends no longer meet dissolves, and so does
 * every T joint on the body of the offset wall. Unlike the kernel, the T joints of its own
 * ends stay. With the kernel's texts for the invalid changes; a distance of 0 is no Undo
 * Step.
 */
export function offsetWall(wallId: string, distance: number): MockChange {
  return (state) => {
    const { project } = state;
    if (!Number.isFinite(distance)) {
      return invalid(
        `invalid change: offsetting ${wallId} needs a finite distance, not ${distance}`,
      );
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return invalid(`invalid change: ${wallId} is no wall of the project`);
    }
    if (distance === 0) {
      return noChange();
    }
    const arc = axisArc(wall);
    if (arc !== null && arc.radius - Math.sign(arc.sweep) * distance <= PLANE_TOLERANCE) {
      return invalid(
        `invalid change: offsetting the arc wall ${wallId} by ${distance} m reaches the centre of its arc`,
      );
    }

    // The new axes of the walls that change, the offset wall last.
    const moved = new Map(
      [...offsetAxes(wall, distance, walls)].map(
        ([id, [[startX, startY], [endX, endY]]]): [string, SceneWall["axis"]] => [
          id,
          [
            [startX, startY],
            [endX, endY],
          ],
        ],
      ),
    );

    const pointOf = ({ wallId: id, end }: WallEndRef) => {
      const found = walls.find((candidate) => candidate.entityId === id);
      return found === undefined ? undefined : endPoint(moved.get(id) ?? found.axis, end);
    };
    const meet = (own: WallEndRef, partner: WallEndRef) => {
      const [a, b] = [pointOf(own), pointOf(partner)];
      return a === undefined || b === undefined || between(a, b) <= PLANE_TOLERANCE;
    };
    const changedWall = (other: SceneWall): SceneWall => {
      const ends = (end: WallEnd) =>
        other.connections[end].filter((partner) => meet({ wallId: other.entityId, end }, partner));
      const { body, startOnBody, endOnBody } = other.connections;
      const notOffset = (ids: string[]) => ids.filter((id) => id !== wallId);
      return {
        ...other,
        axis: moved.get(other.entityId) ?? other.axis,
        connections: {
          start: ends("start"),
          end: ends("end"),
          ...(startOnBody === undefined ? {} : { startOnBody: notOffset(startOnBody) }),
          ...(endOnBody === undefined ? {} : { endOnBody: notOffset(endOnBody) }),
          ...(body === undefined || other.entityId === wallId ? {} : { body }),
        },
      };
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => {
        const changedWalls = scene.walls.map(changedWall);
        return {
          ...scene,
          walls: changedWalls,
          meshes: scene.meshes.map((mesh) => {
            const offset = changedWalls.find(({ entityId }) => entityId === mesh.entityId);
            return offset === undefined || !moved.has(mesh.entityId)
              ? mesh
              : rebuiltMesh(mesh, offset);
          }),
        };
      }),
    };
    return changedTo({ ...state, project: changed });
  };
}
