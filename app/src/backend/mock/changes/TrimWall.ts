import type {
  ProjectState,
  SceneWall,
  StoreyScene,
  WallEndRef,
  WallTrim,
} from "../../BackendClient";
import { PLANE_TOLERANCE, distance } from "../../../plan/Plane";
import { WALL_ENDS, endIndex } from "../../../plan/WallPlan";
import { trimmedPart, type TrimCut } from "../../../plan/WallTrim";
import { connectionEdits, endPoint, sameEnd } from "../Connections";
import { changedTo, invalid, nextWall, type MockChange } from "../MockProject";
import { withOpeningsInParts, withShiftedOpenings } from "../Openings";
import { rebuiltMesh } from "../Scene";
import { withOffsetsOf } from "../WallParameters";

/**
 * „Stutzen“ like the kernel (see `trimmedPart`): the part of the wall `wallId` around
 * `point` is cut off up to the crossing walls of its scene. A trimmed end leaves its
 * connections; a middle piece leaves a second wall with the next ID, which takes over the
 * connections of the old end and the T joints on the body beyond it. A new end is
 * connected to the crossing wall as a T, or as a corner on an end of it; a T joint whose end
 * no longer lies on the trimmed wall dissolves. The kernel's invalid changes are errors
 * with its text. Windows and doors keep their place in plan: at a trimmed start their centre
 * shrinks with it, beyond a middle piece they go into the second wall (see
 * `withShiftedOpenings`, `withOpeningsInParts`); one that no longer touches its wall blocks the
 * change, one that reaches beyond it is allowed (ADR 0018).
 */
export function trimWall({ wallId, point }: WallTrim): MockChange {
  return (state, numbers) => {
    const { project } = state;
    const scene = project.scenes.find((candidate) =>
      candidate.walls.some((wall) => wall.entityId === wallId),
    );
    const wall = scene?.walls.find((candidate) => candidate.entityId === wallId);
    if (scene === undefined || wall === undefined) {
      return invalid(`invalid change: ${wallId} is no wall of the project`);
    }
    const part = trimmedPart(wall, point, scene.walls);
    if (part === "arc") {
      return invalid(`invalid change: trimming ${wallId} comes later for arc walls`);
    }
    if (part === "outside") {
      return invalid(
        `invalid change: the point (${point[0]}, ${point[1]}) does not lie beside the axis of ${wallId} between its ends`,
      );
    }
    if (part === "uncrossed") {
      return invalid(
        `invalid change: no other wall of its storey crosses the reference line of ${wallId}, so there is nothing to trim`,
      );
    }

    const {
      walls,
      connectionsOf,
      onBody,
      bodyOf,
      connect,
      untee,
      leave,
      alongOf,
      dissolveDetached,
      tidy,
    } = connectionEdits(scene.walls);
    const connectAt = (own: WallEndRef, cut: TrimCut) => {
      const at = { x: cut.point[0], y: cut.point[1] };
      for (const id of cut.wallIds) {
        const other = walls.get(id)!;
        const corner = WALL_ENDS.find(
          (end) => distance(endPoint(other.axis, end), at) <= PLANE_TOLERANCE,
        );
        if (corner !== undefined) {
          connect(own, { wallId: id, end: corner });
        } else {
          onBody(own).push(id);
          bodyOf(id).push(own);
        }
      }
    };

    let added: SceneWall | null = null;
    let wallNumber: number | null = null;
    let openingsOfScene = (of: StoreyScene): StoreyScene => of;
    const trimmed = walls.get(wallId)!;
    if (part.from !== null && part.to !== null) {
      const next = nextWall(project, numbers.wall);
      wallNumber = next.wallNumber;
      const newId = next.wallId;
      const oldEnd: WallEndRef = { wallId, end: "end" };
      const newEnd: WallEndRef = { wallId: newId, end: "end" };
      walls.set(newId, {
        ...wall,
        entityId: newId,
        axis: [part.to.point, wall.axis[1]],
        connections: { start: [], end: [] },
      });
      trimmed.axis = [wall.axis[0], part.from.point];
      // The old end hands its connections over to the end of the new wall.
      for (const partner of trimmed.connections.end) {
        const at = connectionsOf(partner.wallId);
        at[partner.end] = at[partner.end].map((other) => (sameEnd(oldEnd)(other) ? newEnd : other));
      }
      connectionsOf(newId).end = trimmed.connections.end;
      trimmed.connections.end = [];
      for (const through of onBody(oldEnd)) {
        connectionsOf(through).body = bodyOf(through).map((end) =>
          sameEnd(oldEnd)(end) ? newEnd : end,
        );
        onBody(newEnd).push(through);
      }
      onBody(oldEnd).length = 0;
      // The T joints on the body beyond the middle piece go over to the new wall.
      for (const butting of [...bodyOf(wallId)]) {
        if (alongOf(butting, wall.axis) > part.to.along + PLANE_TOLERANCE) {
          untee(butting, wallId);
          onBody(butting).push(newId);
          bodyOf(newId).push(butting);
        }
      }
      dissolveDetached(wallId);
      dissolveDetached(newId);
      connectAt(oldEnd, part.from);
      connectAt({ wallId: newId, end: "start" }, part.to);
      added = walls.get(newId)!;
      const beyond = part.to.along;
      openingsOfScene = (of) => withOpeningsInParts(of, wallId, [[beyond, newId]]);
    } else {
      const own: WallEndRef = { wallId, end: part.to === null ? "end" : "start" };
      const cut = (part.from ?? part.to)!;
      const axis: SceneWall["axis"] = [wall.axis[0], wall.axis[1]];
      axis[endIndex(own.end)] = cut.point;
      trimmed.axis = axis;
      leave(own);
      dissolveDetached(wallId);
      connectAt(own, cut);
      if (own.end === "start") {
        openingsOfScene = (of) => withShiftedOpenings(of, wallId, cut.along);
      }
    }
    tidy();

    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((candidate) => {
        if (candidate !== scene) {
          return candidate;
        }
        const mesh = candidate.meshes.find((other) => other.entityId === wallId);
        return {
          ...openingsOfScene(candidate),
          walls: [
            ...candidate.walls.map((other) => walls.get(other.entityId) ?? other),
            ...(added === null ? [] : [added]),
          ],
          meshes: [
            ...candidate.meshes.map((other) =>
              other.entityId === wallId ? rebuiltMesh(other, trimmed) : other,
            ),
            ...(mesh === undefined || added === null ? [] : [rebuiltMesh(mesh, added)]),
          ],
        };
      }),
    };
    return changedTo(
      {
        ...state,
        project: changed,
        parameters:
          added === null
            ? state.parameters
            : withOffsetsOf(state.parameters, [[added.entityId, wallId]]),
      },
      { numbers: wallNumber === null ? {} : { wall: wallNumber } },
    );
  };
}
