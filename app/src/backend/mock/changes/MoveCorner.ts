import type { CornerMove, ProjectState, SceneWall, WallEnd, WallEndRef } from "../../BackendClient";
import { PLANE_TOLERANCE } from "../../../plan/Plane";
import { WALL_ENDS, axisPoint, endIndex } from "../../../plan/WallPlan";
import { sameEnd, unmetConnections } from "../Connections";
import { blockedBy, changedTo, invalid, noChange, type MockChange } from "../MockProject";
import { rebuiltMesh } from "../Scene";

/**
 * Moves the end of a wall of the scenes to the target, like the kernel without rounding:
 * the axis and the mesh (built anew, see `mockWallMesh`, with the height and elevation of
 * the old one) follow. The wall ends connected to it, directly or through others, go along
 * and stay connected, except those of the walls `staying` (see {@link leaveStaying}), and
 * there the moved ends are connected to `connections`, in both walls. An end that stays and
 * connects to nothing new changes nothing and is no Undo Step. Length zero and an end of
 * `connections` that does not lie at the target are blocked with the kernel's texts; an ID
 * that is no wall of the scenes is the kernel's error.
 */
export function moveCorner({
  corner,
  target,
  connections = [],
  staying = [],
}: CornerMove): MockChange {
  return (state) => {
    const { project } = state;
    const walls = project.scenes.flatMap((scene) => scene.walls);
    const wall = walls.find((candidate) => candidate.entityId === corner.wallId);
    if (wall === undefined) {
      return invalid(`invalid change: ${corner.wallId} is no wall of the project`);
    }
    const moving: WallEndRef[] = [corner];
    for (let next = 0; next < moving.length; next++) {
      const { wallId, end } = moving[next];
      const partners = walls.find((other) => other.entityId === wallId)?.connections[end] ?? [];
      moving.push(
        ...partners.filter(
          (partner) => !moving.some(sameEnd(partner)) && !staying.includes(partner.wallId),
        ),
      );
    }
    // The ends of the partners that stay, connected to a moved end (#208).
    const left = moving.flatMap((end) =>
      (walls.find((other) => other.entityId === end.wallId)?.connections[end.end] ?? [])
        .filter((partner) => !moving.some(sameEnd(partner)))
        .map((partner) => ({ moving: end, staying: partner })),
    );
    const joined = connections.filter((end) => !moving.some(sameEnd(end)));
    // An end that stays and connects to nothing new changes nothing, like in the kernel.
    const [oldX, oldY] = axisPoint(wall.axis, corner.end);
    const stays = oldX === target[0] && oldY === target[1];
    if (stays && joined.length === 0) {
      return noChange();
    }

    const after = (other: SceneWall): SceneWall =>
      leaveStaying(shifted(other), left, walls, stays ? null : target);
    const shifted = (other: SceneWall): SceneWall => {
      const at = (end: WallEnd): WallEndRef => ({ wallId: other.entityId, end });
      const axis: SceneWall["axis"] = [...other.axis];
      const added = (end: WallEnd): WallEndRef[] => {
        const own = other.connections[end];
        const partners = moving.some(sameEnd(at(end)))
          ? joined
          : joined.some(sameEnd(at(end)))
            ? moving
            : [];
        return partners.filter((partner) => !own.some(sameEnd(partner)));
      };
      for (const end of WALL_ENDS) {
        if (moving.some(sameEnd(at(end)))) {
          axis[endIndex(end)] = target;
        }
      }
      return {
        ...other,
        axis,
        connections: {
          start: [...other.connections.start, ...added("start")],
          end: [...other.connections.end, ...added("end")],
        },
      };
    };
    const zeroLength = walls
      .map(after)
      .find(({ axis }) => axis[0][0] === axis[1][0] && axis[0][1] === axis[1][1]);
    if (zeroLength !== undefined) {
      return blockedBy([
        {
          severity: "error",
          entityId: zeroLength.entityId,
          recordPath: `objects/${zeroLength.entityId}/object.json`,
          message: `wall ${zeroLength.entityId} placement.axis must have a length greater than zero in plan`,
        },
      ]);
    }
    const unmet = unmetConnections(walls.map(after));
    if (unmet.length > 0) {
      return blockedBy(unmet);
    }

    const moved: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) => ({
        ...scene,
        walls: scene.walls.map(after),
        meshes: scene.meshes.map((mesh) => {
          const other = scene.walls.find((candidate) => candidate.entityId === mesh.entityId);
          if (other === undefined || !moving.some((end) => end.wallId === other.entityId)) {
            return mesh;
          }
          return rebuiltMesh(mesh, after(other));
        }),
      })),
    };
    return changedTo({ ...state, project: moved });
  };
}

/**
 * `wall` after „Ecke verschieben“ to `target` (`null` if the corner stays in place, which
 * changes nothing) with the partner ends `left` staying in place, like the kernel (#208):
 * each connection of a moved end to an end that stays dissolves in both walls; where the
 * end that stays lies on the moved straight wall strictly between its new ends, it is
 * connected to its body as T instead. Arc walls, whose circle the kernel keeps when they
 * are lengthened on it, always dissolve here.
 */
function leaveStaying(
  wall: SceneWall,
  left: readonly { readonly moving: WallEndRef; readonly staying: WallEndRef }[],
  walls: readonly SceneWall[],
  target: [number, number] | null,
): SceneWall {
  const own = left.filter(
    ({ moving, staying }) => moving.wallId === wall.entityId || staying.wallId === wall.entityId,
  );
  if (target === null || own.length === 0) {
    return wall;
  }
  const connections = { ...wall.connections };
  const onBodyKey = (end: WallEnd) => (end === "start" ? "startOnBody" : "endOnBody");
  for (const { moving, staying } of own) {
    const movingWall = walls.find((other) => other.entityId === moving.wallId);
    const stayingWall = walls.find((other) => other.entityId === staying.wallId);
    if (movingWall === undefined || stayingWall === undefined) {
      continue;
    }
    const axis: SceneWall["axis"] = [...movingWall.axis];
    axis[endIndex(moving.end)] = target;
    const [[x0, y0], [x1, y1]] = axis;
    const [x, y] = axisPoint(stayingWall.axis, staying.end);
    const length = Math.hypot(x1 - x0, y1 - y0);
    const along = ((x - x0) * (x1 - x0) + (y - y0) * (y1 - y0)) / length;
    const across = ((x1 - x0) * (y - y0) - (y1 - y0) * (x - x0)) / length;
    const tee =
      movingWall.arcAngle === 0 &&
      length > 0 &&
      Math.abs(across) <= PLANE_TOLERANCE &&
      along > PLANE_TOLERANCE &&
      length - along > PLANE_TOLERANCE;
    if (moving.wallId === wall.entityId) {
      connections[moving.end] = connections[moving.end].filter((end) => !sameEnd(staying)(end));
      if (tee) {
        connections.body = [...(connections.body ?? []), staying];
      }
    }
    if (staying.wallId === wall.entityId) {
      connections[staying.end] = connections[staying.end].filter((end) => !sameEnd(moving)(end));
      if (tee) {
        const key = onBodyKey(staying.end);
        connections[key] = [...(connections[key] ?? []), moving.wallId];
      }
    }
  }
  return { ...wall, connections };
}
