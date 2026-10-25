/*
 * The connections of the walls of a scene in the mock, kept like the kernel keeps them: in
 * both walls, at the ends and as T joints on the body.
 */

import type { ProjectDiagnostic, SceneWall, WallEnd, WallEndRef } from "../BackendClient";
import { PLANE_TOLERANCE, distance, type Point } from "../../plan/Plane";
import { WALL_ENDS, axisLength, axisPoint, endIndex, roundCoordinate } from "../../plan/WallPlan";

/** Whether the wall end `b` is `a`: of the same wall, the same end. For `some` and `filter`. */
export function sameEnd(a: WallEndRef): (b: WallEndRef) => boolean {
  return (b) => a.wallId === b.wallId && a.end === b.end;
}

/** The point of the end `end` of `axis`. */
export function endPoint(axis: SceneWall["axis"], end: WallEnd): Point {
  const [x, y] = axisPoint(axis, end);
  return { x, y };
}

/**
 * The kernel's Validation Errors for the connections of `walls` whose ends do not meet in
 * plan (within {@link PLANE_TOLERANCE}), like the kernel once per connection, named by the
 * wall whose end comes first by ID and end, in the order of `walls`.
 */
export function unmetConnections(walls: readonly SceneWall[]): ProjectDiagnostic[] {
  const comesFirst = (a: WallEndRef, b: WallEndRef) =>
    a.wallId < b.wallId || (a.wallId === b.wallId && endIndex(a.end) < endIndex(b.end));
  const errors: ProjectDiagnostic[] = [];
  for (const wall of walls) {
    for (const end of WALL_ENDS) {
      const own: WallEndRef = { wallId: wall.entityId, end };
      for (const partner of wall.connections[end].filter((other) => comesFirst(own, other))) {
        const other = walls.find((candidate) => candidate.entityId === partner.wallId);
        if (other === undefined) {
          continue;
        }
        const apart = distance(endPoint(wall.axis, end), endPoint(other.axis, partner.end));
        if (roundCoordinate(apart) > PLANE_TOLERANCE) {
          errors.push({
            severity: "error",
            entityId: wall.entityId,
            recordPath: `objects/${wall.entityId}/object.json`,
            message: `wall ${wall.entityId} is connected at its ${end} to the ${partner.end} of wall ${partner.wallId}, but they do not meet in plan`,
          });
        }
      }
    }
  }
  return errors;
}

/** `wall` without its connections to the wall ends `dissolved` picks. */
export function withoutConnections(
  wall: SceneWall,
  dissolved: (partner: WallEndRef) => boolean,
): SceneWall {
  return {
    ...wall,
    connections: {
      start: wall.connections.start.filter((partner) => !dissolved(partner)),
      end: wall.connections.end.filter((partner) => !dissolved(partner)),
    },
  };
}

/**
 * The walls `walls` of a scene for one change, by ID, each with its own copy of its
 * connections, and the edits of those connections, in both walls like `RecordEdits` of the
 * kernel. `tidy` leaves out the lists without entries afterwards, like the core.
 */
export function connectionEdits(walls: readonly SceneWall[]) {
  const edited = new Map(
    walls.map((wall): [string, SceneWall] => [
      wall.entityId,
      { ...wall, connections: structuredClone(wall.connections) },
    ]),
  );
  const connectionsOf = (id: string) => edited.get(id)!.connections;
  const onBodyKey = (end: WallEnd) => (end === "start" ? "startOnBody" : "endOnBody");
  const onBody = (own: WallEndRef) => (connectionsOf(own.wallId)[onBodyKey(own.end)] ??= []);
  const bodyOf = (id: string) => (connectionsOf(id).body ??= []);
  /** Connects the wall ends `a` and `b`, in both walls. */
  const connect = (a: WallEndRef, b: WallEndRef) => {
    for (const [own, partner] of [
      [a, b],
      [b, a],
    ]) {
      const at = connectionsOf(own.wallId)[own.end];
      if (!at.some(sameEnd(partner))) {
        at.push(partner);
      }
    }
  };
  /** Connects the wall end `butting` to the body of `through` (T), in both walls. */
  const tee = (butting: WallEndRef, through: string) => {
    if (!onBody(butting).includes(through)) {
      onBody(butting).push(through);
    }
    if (!bodyOf(through).some(sameEnd(butting))) {
      bodyOf(through).push(butting);
    }
  };
  /** Dissolves the T joint of the wall end `butting` and the body of `through`. */
  const untee = (butting: WallEndRef, through: string) => {
    connectionsOf(through).body = bodyOf(through).filter((end) => !sameEnd(butting)(end));
    connectionsOf(butting.wallId)[onBodyKey(butting.end)] = onBody(butting).filter(
      (other) => other !== through,
    );
  };
  /** The wall end `own` leaves every wall it was connected to, e.g. because it moves. */
  const leave = (own: WallEndRef) => {
    for (const partner of connectionsOf(own.wallId)[own.end]) {
      const at = connectionsOf(partner.wallId);
      at[partner.end] = at[partner.end].filter((other) => !sameEnd(own)(other));
    }
    connectionsOf(own.wallId)[own.end] = [];
    for (const through of [...onBody(own)]) {
      untee(own, through);
    }
  };
  /** Where the end `butting` lies along the axis `axis`, from its start. */
  const alongOf = (butting: WallEndRef, axis: SceneWall["axis"]) => {
    const [x, y] = axisPoint(edited.get(butting.wallId)!.axis, butting.end);
    const [[startX, startY], [endX, endY]] = axis;
    return ((x - startX) * (endX - startX) + (y - startY) * (endY - startY)) / axisLength(axis);
  };
  /** Dissolves the T joints on the body of `id` whose end no longer lies strictly on it. */
  const dissolveDetached = (id: string) => {
    const { axis } = edited.get(id)!;
    for (const butting of [...bodyOf(id)]) {
      const along = alongOf(butting, axis);
      if (!(along > PLANE_TOLERANCE && along < axisLength(axis) - PLANE_TOLERANCE)) {
        untee(butting, id);
      }
    }
  };
  const tidy = () => {
    for (const wall of edited.values()) {
      for (const key of ["startOnBody", "endOnBody", "body"] as const) {
        if (wall.connections[key]?.length === 0) {
          delete wall.connections[key];
        }
      }
    }
  };
  return {
    walls: edited,
    connectionsOf,
    onBody,
    bodyOf,
    connect,
    tee,
    untee,
    leave,
    alongOf,
    dissolveDetached,
    tidy,
  };
}
