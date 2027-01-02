import { useCallback, useEffect, useMemo, useState } from "react";

import type {
  MeshGeometry,
  SceneMesh,
  SceneOutline,
  SceneWall,
} from "../backend/BackendClient";
import {
  AREA_TOLERANCE,
  PLANE_TOLERANCE,
  distance,
  onSegment,
  orientation,
  samePoint,
} from "../plan/Plane";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportDrag, ViewportPointer } from "../viewport";
import { drawingAid, snapRadiusAt } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { meshCoordinate, type GeometryOf } from "./MeshNumbers";
import { planAreasOf, type PlanArea, type PlannedScene } from "./PlanArea";
import type { Selection } from "./Selection";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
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

/** The fields of the tool, for every tab and the session; not in the project. */
export const MARQUEE_SETTINGS = sessionSetting<MarqueeSettings>(DEFAULT_MARQUEE_SETTINGS);

/**
 * A Markierungsbereich (Marquee) of a floor plan: the area through `points`, three or more,
 * back to the first, and where it holds. It is no part of the project.
 */
export interface Marquee {
  readonly points: readonly ProjectPoint[];
  readonly scope: MarqueeScope;
}

/**
 * The Markierungsbereich of each floor plan by Storey ID, kept while its tab is not shown and
 * for the session; not in the project. Without an entry, none.
 */
export const MARQUEES = sessionSetting<ReadonlyMap<string, Marquee>>(new Map());

/**
 * The Markierungsbereich of the floor plan of the Storey `storeyId` (see {@link MARQUEES}),
 * `null` for none, and how to set it; `null` removes it.
 */
export function useMarquee(
  storeyId: string,
): readonly [Marquee | null, (marquee: Marquee | null) => void] {
  const [marquees, setMarquees] = useSessionSetting(MARQUEES);
  const setMarquee = useCallback(
    (marquee: Marquee | null) =>
      setMarquees((current) => withMarquee(current, storeyId, marquee)),
    [setMarquees, storeyId],
  );
  return [marquees.get(storeyId) ?? null, setMarquee];
}

/** `marquees` with `marquee` for the Storey `storeyId`; `null` removes it. */
export function withMarquee(
  marquees: ReadonlyMap<string, Marquee>,
  storeyId: string,
  marquee: Marquee | null,
): ReadonlyMap<string, Marquee> {
  const next = new Map(marquees);
  if (marquee === null) {
    next.delete(storeyId);
  } else {
    next.set(storeyId, marquee);
  }
  return next;
}

/**
 * The tool „Markierungsbereich“ of the Tool Registry: draws the Markierungsbereich of the
 * floor plan (see {@link useMarqueeTool}), with the fields „Form“ and „Geltung“ in the
 * infobox, kept for the session ({@link MARQUEE_SETTINGS}); the new area goes to the floor
 * plan as its Markierungsbereich ({@link useMarquee}), a new „Geltung“ to the one there as
 * well. Neither goes to the backend nor into the history.
 */
export const MARQUEE_TOOL = {
  id: "marquee",
  action: {
    id: "marquee-tool",
    label: "Markierungsbereich",
    title:
      "Markierungsbereich: begrenzt Strg+A, Suchen & Auswählen, Verschieben, Kopieren, Ausschneiden und die 3D-View auf einen Ausschnitt",
    icon: "marquee",
  },
  shortcut: null,
  use: useMarqueeInstance,
} as const satisfies ToolDescription;

function useMarqueeInstance({
  storeyId,
  scene,
  aids,
  on,
  active,
  clearTrack,
}: ToolContext): ToolInstance {
  const [settings, setSettings] = useSessionSetting(MARQUEE_SETTINGS);
  const [marquee, setMarquee] = useMarquee(storeyId);
  const tool = useMarqueeTool({
    active,
    shape: settings.shape,
    walls: scene.walls,
    aids,
    onDrawn: (points) => setMarquee({ points, scope: settings.scope }),
  });
  return {
    active,
    preview: tool.preview,
    hint: tool.hint,
    pointerTool: null,
    infobox: on
      ? [
          {
            kind: "choice",
            id: "marquee-shape",
            label: "Form",
            value: settings.shape,
            options: MARQUEE_SHAPES,
            onChoose: (value) => setSettings({ ...settings, shape: value as MarqueeShape }),
          },
          {
            kind: "choice",
            id: "marquee-scope",
            label: "Geltung",
            value: settings.scope,
            options: MARQUEE_SCOPES,
            onChoose: (value) => {
              const scope = value as MarqueeScope;
              setSettings({ ...settings, scope });
              if (marquee !== null) {
                setMarquee({ ...marquee, scope });
              }
            },
          },
        ]
      : [],
    onPointer: tool.onPointer,
    onDoublePick: () => tool.onDoubleClick(),
    onDrag: tool.drag,
    escape: () => clearTrack() || tool.cancel(),
    cancel: tool.cancel,
  };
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
    return distance(event.point, first) <= radius ? first : null;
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

/** What the hint text says when a limited command finds nothing to work on (#473). */
const OUTSIDE_HINT = "Keines der gewählten Bauteile liegt im Markierungsbereich.";

/** What a command the Markierungsbereich limits works on, see {@link useMarqueeSubjects}. */
export interface MarqueeSubjects {
  /**
   * The components of the selection the command works on: those `within` the
   * Markierungsbereich, all without one. `null` if none of a selection lies in it: the
   * command does not start, and {@link MarqueeSubjects.hint} says why.
   */
  readonly subjects: () => string[] | null;
  /** Why the last command did not start, until the selection or `area` changes. */
  readonly hint: string | null;
}

/**
 * Limits „Verschieben“, „Kopieren“ and „Ausschneiden“ to the Markierungsbereich (#473): of
 * the `selection` of a view they take only the components `within` it, the rule of Strg+A.
 * `area` is what `within` depends on, so that the hint ends with it.
 */
export function useMarqueeSubjects(
  selection: Selection,
  within: (entityIds: readonly string[]) => readonly string[],
  area: unknown,
): MarqueeSubjects {
  // The selection and area the last command found nothing in; `null` if it found something.
  const [refused, setRefused] = useState<{
    readonly ids: ReadonlySet<string>;
    readonly area: unknown;
  } | null>(null);
  return {
    subjects: () => {
      const inside = [...within([...selection.ids])];
      const none = inside.length === 0 && selection.ids.size > 0;
      setRefused(none ? { ids: selection.ids, area } : null);
      return none ? null : inside;
    },
    hint: refused?.ids === selection.ids && refused.area === area ? OUTSIDE_HINT : null,
  };
}

/**
 * Those of `entityIds` in the Markierungsbereich that touches the components `marked` (see
 * {@link touchedBy}); all of them without one, `null`.
 */
export function markedOf(
  marked: ReadonlySet<string> | null,
  entityIds: readonly string[],
): readonly string[] {
  return marked === null ? entityIds : entityIds.filter((id) => marked.has(id));
}

/** What {@link touchedBy} needs of a scene. */
export interface TouchableScene extends PlannedScene {
  readonly meshes: readonly SceneMesh[];
  /** The outlines of the floor plan; those of an opening are the area of its hole. */
  readonly outlines: readonly SceneOutline[];
}

/**
 * The IDs of the components of a scene that touch the area through `points` in the plan, the
 * whole component even if only a part of it does: a triangle of its display mesh, seen from
 * above, overlaps it or meets its edge. A component without a mesh, e.g. an empty window
 * without sills, counts by its outline in the floor plan instead, the area a click hits, and so
 * does one whose geometry `geometryOf` does not have; also by where its data puts it
 * ({@link planAreasOf}), so that no command leaves it out while its body is not built yet (#667)
 * and the floor plan does not show all of it, e.g. a wall above the cut plane or a stair.
 */
export function touchedBy(
  points: readonly ProjectPoint[],
  { meshes, outlines, ...planned }: TouchableScene,
  geometryOf: GeometryOf,
): ReadonlySet<string> {
  const touched = new Set<string>();
  const withMesh = new Set<string>();
  for (const { entityId, meshKey } of meshes) {
    const geometry = geometryOf(meshKey);
    if (geometry === undefined) {
      continue;
    }
    withMesh.add(entityId);
    if (!touched.has(entityId) && meshTouches(geometry, points)) {
      touched.add(entityId);
    }
  }
  for (const outline of outlines) {
    if (
      !withMesh.has(outline.entityId) &&
      overlap(outline.points.map(([x, y]) => ({ x, y })), points)
    ) {
      touched.add(outline.entityId);
    }
  }
  const isOpen = (entityId: string) => !withMesh.has(entityId) && !touched.has(entityId);
  for (const area of planAreasOf(planned, isOpen)) {
    if (areaTouches(area, points)) {
      touched.add(area.entityId);
    }
  }
  return touched;
}

/** Whether `area` without its holes overlaps the outline `points` or meets it. */
function areaTouches({ points, holes }: PlanArea, outline: readonly ProjectPoint[]): boolean {
  const inHole = (hole: readonly ProjectPoint[]) =>
    outline.every((point) => liesIn(point, hole)) &&
    !edgesOf(outline).some(([from, to]) => edgesOf(hole).some(([c, d]) => meet(from, to, c, d)));
  return overlap(points, outline) && !holes.some(inHole);
}

/** Whether a triangle of a mesh, seen from above, overlaps `area` or meets its edge. */
function meshTouches(
  { positions, indices }: MeshGeometry,
  area: readonly ProjectPoint[],
): boolean {
  const vertices: ProjectPoint[] = [];
  for (let i = 0; i + 1 < positions.length; i += 3) {
    vertices.push({ x: meshCoordinate(positions[i]), y: meshCoordinate(positions[i + 1]) });
  }
  for (let i = 0; i + 2 < indices.length; i += 3) {
    const triangle = [vertices[indices[i]], vertices[indices[i + 1]], vertices[indices[i + 2]]];
    if (overlap(triangle, area)) {
      return true;
    }
  }
  return false;
}

/** Whether the closed outlines through `a` and `b` overlap or meet at their edges. */
function overlap(a: readonly ProjectPoint[], b: readonly ProjectPoint[]): boolean {
  return (
    a.some((point) => liesIn(point, b)) ||
    b.some((point) => liesIn(point, a)) ||
    edgesOf(a).some(([from, to]) => edgesOf(b).some(([c, d]) => meet(from, to, c, d)))
  );
}

/** The edges of the closed outline through `points`. */
function edgesOf(points: readonly ProjectPoint[]): [ProjectPoint, ProjectPoint][] {
  return points.map((point, index) => [point, points[(index + 1) % points.length]]);
}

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

/** Whether the segments from `a` to `b` and from `c` to `d` cross or touch. */
function meet(a: ProjectPoint, b: ProjectPoint, c: ProjectPoint, d: ProjectPoint): boolean {
  const abc = orientation(a, b, c);
  const abd = orientation(a, b, d);
  const cda = orientation(c, d, a);
  const cdb = orientation(c, d, b);
  if (
    ((abc > AREA_TOLERANCE && abd < -AREA_TOLERANCE) || (abc < -AREA_TOLERANCE && abd > AREA_TOLERANCE)) &&
    ((cda > AREA_TOLERANCE && cdb < -AREA_TOLERANCE) || (cda < -AREA_TOLERANCE && cdb > AREA_TOLERANCE))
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
  return Math.abs(a.x - b.x) > PLANE_TOLERANCE && Math.abs(a.y - b.y) > PLANE_TOLERANCE;
}
