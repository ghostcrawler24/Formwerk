import { useEffect, useMemo, useState } from "react";

import type { SceneMesh, SceneWall } from "../backend/BackendClient";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportDrag, ViewportPointer } from "../viewport";
import { drawingAid, snapRadiusAt } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { useUnits } from "./Units";

/** How the tool „Markierungsbereich“ draws: a rectangle („Rechteck“) or a polygon. */
export type MarqueeShape = "rectangle" | "polygon";

/**
 * Where a Markierungsbereich holds („Geltung“): only for the Storey of its floor plan
 * (`"single"`, „einfach“) or for every Storey (`"allStoreys"`, „alle Geschosse“), which
 * only the 3D view tells apart: it shows the components of every Storey that touch it.
 */
export type MarqueeScope = "single" | "allStoreys";

/** The shapes in the order the infobox offers them, with their names. */
export const MARQUEE_SHAPES: readonly { readonly value: MarqueeShape; readonly label: string }[] =
  [
    { value: "rectangle", label: "Rechteck" },
    { value: "polygon", label: "Polygon" },
  ];

/** The scopes in the order the infobox offers them, with their names. */
export const MARQUEE_SCOPES: readonly { readonly value: MarqueeScope; readonly label: string }[] =
  [
    { value: "single", label: "einfach" },
    { value: "allStoreys", label: "alle Geschosse" },
  ];

/** The fields of the tool „Markierungsbereich“ in the infobox, kept for the session. */
export interface MarqueeSettings {
  readonly shape: MarqueeShape;
  readonly scope: MarqueeScope;
}

/** The fields the tool starts with: a rectangle, „einfach“. */
export const DEFAULT_MARQUEE_SETTINGS: MarqueeSettings = { shape: "rectangle", scope: "single" };

/**
 * A Markierungsbereich (Marquee) of a floor plan: the area through `points`, three or more,
 * back to the first, and where it holds. It is no part of the project.
 */
export interface Marquee {
  readonly points: readonly ProjectPoint[];
  readonly scope: MarqueeScope;
}

/** What the tool „Markierungsbereich“ gives the tools of the plan (see {@link useMarqueeTool}). */
export interface MarqueeTool {
  /** The area being drawn, dashed, and the snap marker at the pointer. */
  readonly preview: readonly PreviewShape[];
  readonly hint: string | null;
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** A double click: closes a polygon of three points or more. */
  readonly onDoubleClick: () => void;
  /** A drag of the viewport: a rectangle from corner to corner. */
  readonly drag: (drag: ViewportDrag) => void;
  /** Drops the area being drawn. Whether one was begun. */
  readonly cancel: () => boolean;
}

/**
 * The tool „Markierungsbereich“ while `active`: draws the area of a Markierungsbereich in the
 * shape `shape`, through the drawing aid, so its points snap like those of a wall (see
 * {@link drawingAid}). A rectangle from two clicks on opposite corners, or a drag from corner
 * to corner; a polygon from a click per point, closed with a click on its first point
 * (within the snap radius, from the third point on), a double click or Enter, with Backspace
 * taking back the last point. The finished area goes to `onDrawn`, the points in order
 * around it. It calls no backend and is no Undo Step.
 */
export function useMarqueeTool({
  active,
  shape,
  walls,
  aids,
  onDrawn,
}: {
  active: boolean;
  shape: MarqueeShape;
  /** The walls of the Storey, whose points the clicks snap to. */
  walls: readonly SceneWall[];
  aids: InputAids;
  onDrawn: (points: readonly ProjectPoint[]) => void;
}): MarqueeTool {
  const units = useUnits();
  // The points set, the first corner of a rectangle, and the pointer since.
  const [points, setPoints] = useState<readonly ProjectPoint[]>([]);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The rectangle being dragged.
  const [dragged, setDragged] = useState<ViewportDrag["corners"] | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const last = points.at(-1);
  const drawing = points.length > 0;

  const cancel = () => {
    setPoints([]);
    setPointer(null);
    setDragged(null);
    return drawing;
  };
  // Switched off, or with another shape, it starts anew.
  useEffect(() => {
    setPoints([]);
    setPointer(null);
    setDragged(null);
    if (!active) {
      setAidPreview([]);
    }
  }, [active, shape]);

  const finish = (area: readonly ProjectPoint[]) => {
    setPoints([]);
    setPointer(null);
    onDrawn(area);
  };

  /** The first point, if a polygon of three points or more closes on `event`. */
  const closesOn = (event: ViewportPointer): ProjectPoint | null => {
    const first = points[0];
    if (shape !== "polygon" || points.length < 3 || first === undefined) {
      return null;
    }
    const radius = snapRadiusAt(aids.environment, event.pixelsPerMetre);
    const distance = Math.hypot(event.point.x - first.x, event.point.y - first.y);
    return distance <= radius ? first : null;
  };

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: last, aids, units });
    const closing = closesOn(event);
    const point = closing ?? aid.point.point;
    setAidPreview(
      closing === null
        ? aid.preview.filter((shown) => shown.kind !== "label")
        : [{ kind: "snapMarker", snap: "endpoint", point: closing, text: "Bereich schließen" }],
    );
    if (event.kind === "move") {
      setPointer(point);
      return;
    }
    if (closing !== null) {
      finish(points);
      return;
    }
    if (last !== undefined && shape === "rectangle") {
      if (hasArea(last, point)) {
        finish(rectangle(last, point));
      }
      return;
    }
    if (last !== undefined && samePoint(last, point)) {
      return;
    }
    setPoints([...points, point]);
    setPointer(point);
  };

  /** Closes a polygon of three points or more; whether it did. */
  const close = (): boolean => {
    if (!active || shape !== "polygon" || points.length < 3) {
      return false;
    }
    finish(points);
    return true;
  };
  // Only while a polygon is being drawn, so that Enter goes to a focused button otherwise;
  // Backspace then takes back a point before it deletes anything selected.
  useShortcuts(
    active && shape === "polygon" && drawing
      ? {
          Enter: () => {
            close();
          },
          Backspace: () => setPoints((set) => set.slice(0, -1)),
        }
      : {},
    { overriding: true },
  );

  const preview = useMemo((): readonly PreviewShape[] => {
    if (!active) {
      return [];
    }
    const area =
      dragged !== null
        ? rectangle(...dragged)
        : points.length === 0
          ? null
          : shape === "rectangle"
            ? rectangle(points[0], pointer ?? points[0])
            : pointer === null
              ? points
              : [...points, pointer];
    return [...(area === null ? [] : [marqueeOutline(area)]), ...aidPreview];
  }, [active, dragged, points, pointer, shape, aidPreview]);

  const hint = !active
    ? null
    : shape === "rectangle"
      ? drawing
        ? "Markierungsbereich: gegenüberliegende Ecke klicken, Escape bricht ab."
        : "Markierungsbereich: erste Ecke klicken oder ein Rechteck ziehen."
      : drawing
        ? "Markierungsbereich: nächsten Punkt klicken; Klick auf den ersten Punkt, Doppelklick oder Enter schließt, Backspace nimmt den letzten Punkt zurück, Escape bricht ab."
        : "Markierungsbereich: ersten Punkt klicken.";

  return {
    preview,
    hint,
    onPointer,
    onDoubleClick: () => {
      close();
    },
    drag: (drag) => {
      if (!active || shape !== "rectangle") {
        return;
      }
      setDragged(drag.kind === "move" ? drag.corners : null);
      const [from, to] = drag.corners;
      if (drag.kind === "end" && hasArea(from, to)) {
        finish(rectangle(from, to));
      }
    },
    cancel,
  };
}

/** How a Markierungsbereich shows in the plan: its outline, dashed. */
export function marqueeOutline(points: readonly ProjectPoint[]): PreviewShape {
  return { kind: "polygon", points, dashed: true };
}

/**
 * The IDs of the components whose display meshes touch the area through `points` in the
 * plan, the whole component even if only a part of it does: a triangle of a mesh, seen from
 * above, overlaps it or meets its edge.
 */
export function touchedBy(
  points: readonly ProjectPoint[],
  meshes: readonly SceneMesh[],
): ReadonlySet<string> {
  const touched = new Set<string>();
  for (const mesh of meshes) {
    if (!touched.has(mesh.entityId) && meshTouches(mesh, points)) {
      touched.add(mesh.entityId);
    }
  }
  return touched;
}

/** Whether a triangle of `mesh`, seen from above, overlaps `area` or meets its edge. */
function meshTouches(mesh: SceneMesh, area: readonly ProjectPoint[]): boolean {
  const vertex = (index: number): ProjectPoint => ({
    x: mesh.positions[index * 3],
    y: mesh.positions[index * 3 + 1],
  });
  for (let i = 0; i + 2 < mesh.indices.length; i += 3) {
    const triangle = [
      vertex(mesh.indices[i]),
      vertex(mesh.indices[i + 1]),
      vertex(mesh.indices[i + 2]),
    ];
    if (
      triangle.some((point) => liesIn(point, area)) ||
      area.some((point) => liesIn(point, triangle)) ||
      edgesOf(triangle).some(([a, b]) => edgesOf(area).some(([c, d]) => meet(a, b, c, d)))
    ) {
      return true;
    }
  }
  return false;
}

/** The edges of the closed outline through `points`. */
function edgesOf(points: readonly ProjectPoint[]): [ProjectPoint, ProjectPoint][] {
  return points.map((point, index) => [point, points[(index + 1) % points.length]]);
}

/** Below this, a cross product in m² counts as zero: the points lie on one line. */
const COLLINEAR = 1e-12;

/** Whether `point` lies in the closed outline through `outline` or on its edge. */
function liesIn(point: ProjectPoint, outline: readonly ProjectPoint[]): boolean {
  let inside = false;
  for (const [a, b] of edgesOf(outline)) {
    if (onSegment(point, a, b)) {
      return true;
    }
    if (a.y > point.y !== b.y > point.y) {
      const x = a.x + ((point.y - a.y) * (b.x - a.x)) / (b.y - a.y);
      if (point.x < x) {
        inside = !inside;
      }
    }
  }
  return inside;
}

/** The cross product of `b − a` and `c − a`: positive if `c` lies left of the way to `b`. */
function cross(a: ProjectPoint, b: ProjectPoint, c: ProjectPoint): number {
  return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

/** Whether `point` lies on the segment from `a` to `b`. */
function onSegment(point: ProjectPoint, a: ProjectPoint, b: ProjectPoint): boolean {
  return (
    Math.abs(cross(a, b, point)) <= COLLINEAR &&
    point.x >= Math.min(a.x, b.x) - 1e-9 &&
    point.x <= Math.max(a.x, b.x) + 1e-9 &&
    point.y >= Math.min(a.y, b.y) - 1e-9 &&
    point.y <= Math.max(a.y, b.y) + 1e-9
  );
}

/** Whether the segments from `a` to `b` and from `c` to `d` cross or touch. */
function meet(a: ProjectPoint, b: ProjectPoint, c: ProjectPoint, d: ProjectPoint): boolean {
  const abc = cross(a, b, c);
  const abd = cross(a, b, d);
  const cda = cross(c, d, a);
  const cdb = cross(c, d, b);
  if (
    ((abc > COLLINEAR && abd < -COLLINEAR) || (abc < -COLLINEAR && abd > COLLINEAR)) &&
    ((cda > COLLINEAR && cdb < -COLLINEAR) || (cda < -COLLINEAR && cdb > COLLINEAR))
  ) {
    return true;
  }
  return onSegment(c, a, b) || onSegment(d, a, b) || onSegment(a, c, d) || onSegment(b, c, d);
}

/** The rectangle from corner `a` to the opposite corner `b`, around it from `a`. */
function rectangle(a: ProjectPoint, b: ProjectPoint): ProjectPoint[] {
  return [a, { x: b.x, y: a.y }, b, { x: a.x, y: b.y }];
}

/** Whether the rectangle from `a` to `b` is more than a line. */
function hasArea(a: ProjectPoint, b: ProjectPoint): boolean {
  return Math.abs(a.x - b.x) > 1e-9 && Math.abs(a.y - b.y) > 1e-9;
}

/** Whether `a` and `b` are the same point, to the millimetre the points are rounded to. */
function samePoint(a: ProjectPoint, b: ProjectPoint): boolean {
  return Math.abs(a.x - b.x) < 1e-9 && Math.abs(a.y - b.y) < 1e-9;
}
