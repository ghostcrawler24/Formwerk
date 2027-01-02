import type { ProjectState, SceneWall, WallEndRef } from "../../BackendClient";
import { lineCuts, wallParts } from "../../../plan/LineCuts";
import { sameEnd } from "../Connections";
import { changedTo, invalid, nextWall, type MockChange } from "../MockProject";
import { withOpeningsInParts } from "../Openings";
import { rebuiltMesh } from "../Scene";
import { withOffsetsOf } from "../WallParameters";

/**
 * „Teilen“ like the kernel (`split_objects.rs`): each of the walls `entityIds` that the
 * infinite line `line` crosses strictly between the ends of its reference line falls apart
 * at each crossing (see `lineCuts`); the wall keeps its ID up to the first cut, each
 * further part is a new wall with its measures and its share of the arc angle, the parts
 * are connected, and the connections of the old end go over to the last part, in the
 * partners as well; its windows and doors go into the part their centre lies in (see
 * `withOpeningsInParts`), one that no longer touches its part blocks the change. A wall the line does not
 * cross stays. No ID, an unknown one, a line of
 * two same points and a line that crosses none are the kernel's errors.
 */
export function splitObjects(
  entityIds: string[],
  line: [[number, number], [number, number]],
): MockChange {
  return (state, numbers) => {
    const { project } = state;
    if (entityIds.length === 0) {
      return invalid("invalid change: splitting needs at least one wall");
    }
    const [[fromX, fromY], [toX, toY]] = line;
    if (fromX === toX && fromY === toY) {
      return invalid(
        `invalid change: the line through (${fromX}, ${fromY}) and (${toX}, ${toY}) needs two different points`,
      );
    }
    const wallOf = (of: ProjectState, id: string) =>
      of.scenes.flatMap((scene) => scene.walls).find((wall) => wall.entityId === id);
    const unknown = entityIds.find((id) => wallOf(project, id) === undefined);
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no wall of the project`);
    }

    let wallNumber = numbers.wall;
    let changed = project;
    let { parameters } = state;
    for (const wallId of new Set(entityIds)) {
      const wall = wallOf(changed, wallId);
      const cuts = wall === undefined ? [] : lineCuts(wall, line[0], line[1]);
      if (wall === undefined || cuts.length === 0) {
        continue;
      }
      const ids = [wallId];
      for (const _cut of cuts) {
        const next = nextWall(changed, wallNumber);
        wallNumber = next.wallNumber;
        ids.push(next.wallId);
      }
      parameters = withOffsetsOf(
        parameters,
        ids.slice(1).map((id) => [id, wallId] as const),
      );
      const oldEnd: WallEndRef = { wallId, end: "end" };
      const last: WallEndRef = { wallId: ids[cuts.length], end: "end" };
      const parts = wallParts(wall, cuts).map(
        ({ axis: [start, end], arcAngle }, index): SceneWall => ({
          ...wall,
          entityId: ids[index],
          axis: [
            [start[0], start[1]],
            [end[0], end[1]],
          ],
          ...(arcAngle === undefined ? {} : { arcAngle }),
          connections: {
            start: index === 0 ? wall.connections.start : [{ wallId: ids[index - 1], end: "end" }],
            end:
              index === cuts.length
                ? wall.connections.end
                : [{ wallId: ids[index + 1], end: "start" }],
          },
        }),
      );
      const handedOver = (partners: readonly WallEndRef[]) =>
        partners.map((partner) => (sameEnd(oldEnd)(partner) ? last : partner));
      const after = (other: SceneWall): SceneWall =>
        other.entityId === wallId
          ? parts[0]
          : {
              ...other,
              connections: {
                ...other.connections,
                start: handedOver(other.connections.start),
                end: handedOver(other.connections.end),
              },
            };
      const starts = cuts.map((along, index) => [along, ids[index + 1]] as const);
      changed = {
        ...changed,
        scenes: changed.scenes.map((scene) => {
          const mesh = scene.meshes.find((candidate) => candidate.entityId === wallId);
          const here = scene.walls.some((candidate) => candidate.entityId === wallId);
          return {
            ...withOpeningsInParts(scene, wallId, starts),
            walls: [...scene.walls.map(after), ...(here ? parts.slice(1) : [])],
            meshes: [
              ...scene.meshes.map((other) =>
                other.entityId === wallId ? rebuiltMesh(other, parts[0]) : other,
              ),
              ...(mesh === undefined ? [] : parts.slice(1).map((part) => rebuiltMesh(mesh, part))),
            ],
          };
        }),
      };
    }
    if (changed === project) {
      return invalid(
        `invalid change: the line through (${fromX}, ${fromY}) and (${toX}, ${toY}) crosses none of the walls ${entityIds.join(", ")} between the ends of its reference line`,
      );
    }
    return changedTo(
      { ...state, project: changed, parameters },
      { numbers: { wall: wallNumber } },
    );
  };
}
