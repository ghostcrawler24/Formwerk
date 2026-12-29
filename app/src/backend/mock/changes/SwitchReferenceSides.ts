import type { ProjectState, SceneWall, WallEnd, WallEndRef } from "../../BackendClient";
import { PLANE_TOLERANCE, distance } from "../../../plan/Plane";
import { endPoint } from "../Connections";
import { changedTo, invalid, type MockChange } from "../MockProject";
import {
  NEXT_SIDE,
  mockLayers,
  mockReferenceOffset,
  wallParameters,
  withReferenceOffset,
  withSettings,
} from "../WallParameters";

/**
 * Switches the walls `wallIds` to their next Reference Side, with the kernel's texts for
 * no ID and an unknown one. The axis jumps across to the new reference line, rounded like
 * the kernel; the display mesh, the body, stays as it is. A connection whose ends no
 * longer meet dissolves, in both walls.
 */
export function switchReferenceSides(wallIds: string[]): MockChange {
  return (state) => {
    const { project } = state;
    if (wallIds.length === 0) {
      return invalid("invalid change: switching the Reference Side needs at least one wall");
    }
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const unknown = wallIds.find((id) => !walls.some((wall) => wall.entityId === id));
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no 3D Object of the project`);
    }

    const parameters = new Map(state.parameters);
    const switched = new Map<string, SceneWall>();
    for (const wall of walls.filter(({ entityId }) => wallIds.includes(entityId))) {
      const values = wallParameters(state, wall.entityId) ?? {};
      const next = withSettings(values, [
        { key: "referenceSide", value: NEXT_SIDE[String(values.referenceSide)] ?? "left" },
      ]);
      parameters.set(wall.entityId, next);
      const offset = mockReferenceOffset(next, mockLayers(next, wall.thickness, state.attributes)) ?? 0;
      switched.set(wall.entityId, {
        ...withReferenceOffset(wall, offset),
        referenceOffset: offset,
      });
    }
    const after = (wall: SceneWall) => switched.get(wall.entityId) ?? wall;
    // Where an end of a connection lies after the change.
    const pointOf = ({ wallId, end }: WallEndRef) => {
      const wall = walls.find((candidate) => candidate.entityId === wallId);
      return wall === undefined ? undefined : endPoint(after(wall).axis, end);
    };
    const meet = (own: WallEndRef, partner: WallEndRef) => {
      const [a, b] = [pointOf(own), pointOf(partner)];
      return a === undefined || b === undefined || distance(a, b) <= PLANE_TOLERANCE;
    };
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map((wall) => {
          const ends = (end: WallEnd) =>
            wall.connections[end].filter((partner) =>
              meet({ wallId: wall.entityId, end }, partner),
            );
          return { ...after(wall), connections: { start: ends("start"), end: ends("end") } };
        }),
      })),
    };
    return changedTo({ ...state, project: changed, parameters });
  };
}
