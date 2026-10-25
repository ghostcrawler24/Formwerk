import type { ProjectState, SceneWall, WallCurve, WallEnd } from "../../BackendClient";
import { PLANE_TOLERANCE } from "../../../plan/Plane";
import {
  alongAndAcross,
  arcAngleThrough,
  axisLength,
  axisPoint,
  onLineOfAxis,
} from "../../../plan/WallPlan";
import { sameEnd } from "../Connections";
import { changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { rebuiltMesh } from "../Scene";

/**
 * „Kante krümmen“ like the kernel: the wall gets the arc angle of the arc through the ends
 * of its axis and `through`, rounded to 1e-9°, 0 for a point on the chord between the
 * ends; its axis and the connections at its ends stay, a T joint on its body whose end no
 * longer lies on the reference line dissolves in both walls, and its mesh is built anew.
 * The same arc again is no Undo Step. An unknown ID and a point on the line of the axis
 * outside the wall are an error with the kernel's text.
 */
export function curveWall({ wallId, through }: WallCurve): MockChange {
  return (state) => {
    const { project } = state;
    const wall = project.scenes
      .flatMap((scene) => scene.walls)
      .find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return invalid(`invalid change: ${wallId} is no wall of the project`);
    }
    const [[startX, startY], [endX, endY]] = wall.axis;
    const length = axisLength(wall.axis);
    const along =
      ((through[0] - startX) * (endX - startX) + (through[1] - startY) * (endY - startY)) / length;
    let arcAngle = 0;
    if (!onLineOfAxis(wall.axis, through)) {
      arcAngle = Math.round(arcAngleThrough(wall.axis, through) * 1e9) / 1e9 + 0;
    } else if (!(along > PLANE_TOLERANCE && along < length - PLANE_TOLERANCE)) {
      return invalid(
        `invalid change: no arc of ${wallId} runs through (${through[0]}, ${through[1]}): it lies on the line of its axis, but not between its ends`,
      );
    }
    if (arcAngle === wall.arcAngle) {
      return noChange();
    }

    const walls = project.scenes.flatMap((scene) => scene.walls);
    const detached = (wall.connections.body ?? []).filter(({ wallId: butting, end }) => {
      const other = walls.find((candidate) => candidate.entityId === butting);
      if (other === undefined) {
        return false;
      }
      const [x, y] = axisPoint(other.axis, end);
      const { along, across, length } = alongAndAcross({ axis: wall.axis, arcAngle }, { x, y });
      return !(
        Math.abs(across) <= PLANE_TOLERANCE &&
        along > PLANE_TOLERANCE &&
        along < length - PLANE_TOLERANCE
      );
    });
    const curved: SceneWall = {
      ...wall,
      arcAngle,
      connections: {
        ...wall.connections,
        body: (wall.connections.body ?? []).filter((tee) => !detached.includes(tee)),
      },
    };
    const after = (other: SceneWall): SceneWall => {
      if (other.entityId === wallId) {
        return curved;
      }
      const loosened = (end: WallEnd) => {
        const throughs =
          end === "start" ? other.connections.startOnBody : other.connections.endOnBody;
        const loose = detached.some(sameEnd({ wallId: other.entityId, end }));
        return throughs?.filter((through) => through !== wallId || !loose);
      };
      return detached.some((tee) => tee.wallId === other.entityId)
        ? {
            ...other,
            connections: {
              ...other.connections,
              startOnBody: loosened("start"),
              endOnBody: loosened("end"),
            },
          }
        : other;
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(after),
        meshes: scene.meshes.map((mesh) =>
          mesh.entityId === wallId ? rebuiltMesh(mesh, curved) : mesh,
        ),
      })),
    };
    return changedTo({ ...state, project: changed });
  };
}
