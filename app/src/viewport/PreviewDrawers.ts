/**
 * How the preview of a tool is drawn: a table with one drawer per kind of preview shape.
 * The type `PreviewShape` and the table `PREVIEW_DRAWERS` are tied together, so the
 * compiler names a kind without a drawer; a new kind of preview is one entry here (and its
 * type in `ViewportTypes.ts`). The drawers do not know the viewport: it hands each the
 * {@link PreviewContext} of the current view.
 */

import {
  BufferGeometry,
  Group,
  Line,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Points,
  Shape,
  ShapeGeometry,
  Vector2,
  Vector3,
} from "three";

import { distance as distanceBetween } from "../plan/Plane";
import { referenceLinePoints } from "../plan/WallPlan";
import { snapSymbol, USER_ORIGIN_SYMBOL } from "./SnapSymbols";
import type {
  PreviewLine,
  PreviewMirror,
  PreviewPolygon,
  PreviewRectangle,
  PreviewShape,
  ProjectPoint,
} from "./ViewportTypes";

/** Size of the symbol of a snap marker, in px on the screen. */
const SNAP_MARKER_PIXELS = 10;
/** Length of the arrows of the user origin, in px on the screen. */
const USER_ORIGIN_PIXELS = 24;
/**
 * How far a text in the preview stands from its point, in px on the screen, right of it and
 * below or above it: clear of the symbol of a snap marker.
 */
const LABEL_OFFSET_PIXELS = SNAP_MARKER_PIXELS / 2 + 4;
/** Length of the tick across each end of a dimension line, in px on the screen. */
const DIMENSION_TICK_PIXELS = 10;
/** How opaque the temporary area of the preview is, 0 to 1. */
export const AREA_OPACITY = 0.25;

/** Outlines of a component as thin lines, which the preview moves. */
export interface PreviewOutline {
  /** Belongs to who gives it. */
  readonly geometry: BufferGeometry;
  /** The project point its positions count from. */
  readonly at: readonly [number, number];
}

/** The view and the materials a drawer draws with. */
export interface PreviewContext {
  /** Where the shapes go. */
  readonly group: Group;
  readonly material: LineBasicMaterial;
  readonly dashedMaterial: LineDashedMaterial;
  readonly areaMaterial: MeshBasicMaterial;
  readonly guideMaterial: LineBasicMaterial;
  /** The scale of the view, in px per metre. */
  readonly pixelsPerMetre: number;
  /** The size of the view, in px. */
  readonly width: number;
  readonly height: number;
  /** The point of the project in the middle of the view. */
  readonly centre: ProjectPoint;
  /** The outlines of the shown components among `ids`, in the order of the scene. */
  outlinesOf(ids: readonly string[]): readonly PreviewOutline[];
  /**
   * Puts the text `text` as an element of the class `className` over the canvas, its top
   * left corner `left` and `top` px on the screen from `point`.
   */
  addLabel(
    className: string,
    text: string,
    point: ProjectPoint,
    left: number,
    top: number,
    tooltip?: string,
  ): void;
}

/** Draws the shape `shape` of one kind into `context`. */
export type PreviewDrawer<K extends PreviewShape["kind"]> = (
  shape: Extract<PreviewShape, { kind: K }>,
  context: PreviewContext,
) => void;

/**
 * How one kind of preview shape is drawn. `screenBound`: the shape is drawn anew at every
 * zoom, as snap markers, ticks and the user origin keep their size, guide lines span the
 * view and texts keep their place on the screen.
 */
interface PreviewEntry<K extends PreviewShape["kind"]> {
  readonly draw: PreviewDrawer<K>;
  readonly screenBound: boolean;
}

/**
 * The render order of what {@link overScene} draws: after every part of the floor plan, the
 * tint and lines of a highlighted component (up to 1.75) and what a comparison draws (1.9) too.
 */
const OVER_SCENE_ORDER = 3;

/**
 * `shape` drawn over the scene, wherever it lies, like the preview; an area (a mesh) under the
 * lines. Its material must be transparent like the floor plan: WebGL draws opaque objects
 * before all transparent ones, whatever their `renderOrder` (#401).
 */
export function overScene<T extends Line | Points | Mesh>(shape: T): T {
  shape.frustumCulled = false;
  shape.renderOrder = shape instanceof Mesh ? OVER_SCENE_ORDER - 1 : OVER_SCENE_ORDER;
  return shape;
}

/** The filled polygon through `points` in the plane z = 0. */
function shapeOf(points: readonly (readonly [number, number])[]): ShapeGeometry {
  return new ShapeGeometry(new Shape(points.map(([x, y]) => new Vector2(x, y))));
}

/**
 * The matrix that mirrors the plan at the line of `mirror` and then moves it by `offset`;
 * z stays. Two equal points leave the plan as it is, moved only.
 */
function mirrorMatrix({ start, end }: PreviewMirror, offset: ProjectPoint): Matrix4 {
  const [dx, dy] = [end.x - start.x, end.y - start.y];
  const length = Math.hypot(dx, dy);
  if (length === 0) {
    return new Matrix4().makeTranslation(offset.x, offset.y, 0);
  }
  // With the unit direction (c, s) of the line, the reflection is
  // [[c² − s², 2cs], [2cs, s² − c²]] about `start`.
  const [c, s] = [dx / length, dy / length];
  const [a, b] = [c * c - s * s, 2 * c * s];
  return new Matrix4().set(
    a, b, 0, start.x - a * start.x - b * start.y + offset.x,
    b, -a, 0, start.y - b * start.x + a * start.y + offset.y,
    0, 0, 1, 0,
    0, 0, 0, 1,
  );
}

/** The points of `shape` in the plan, in the order a line through them draws it. */
function previewPoints(shape: PreviewLine | PreviewRectangle | PreviewPolygon): ProjectPoint[] {
  switch (shape.kind) {
    case "line":
      return referenceLinePoints({
        axis: [
          [shape.start.x, shape.start.y],
          [shape.end.x, shape.end.y],
        ],
        arcAngle: shape.arcAngle ?? 0,
      });
    case "polygon":
      return shape.points.length === 0 ? [] : [...shape.points, shape.points[0]];
    case "rectangle": {
      const [a, b] = shape.corners;
      return [a, { x: b.x, y: a.y }, b, { x: a.x, y: b.y }, a];
    }
  }
}

/** Draws a line, a rectangle or a polygon: a line through its points, dashed where it asks. */
function drawLine(
  shape: PreviewLine | PreviewRectangle | PreviewPolygon,
  context: PreviewContext,
): void {
  const geometry = new BufferGeometry().setFromPoints(
    previewPoints(shape).map((point) => new Vector3(point.x, point.y, 0)),
  );
  if ((shape.kind === "rectangle" || shape.kind === "polygon") && shape.dashed === true) {
    const line = new Line(geometry, context.dashedMaterial);
    line.computeLineDistances();
    context.group.add(overScene(line));
    return;
  }
  context.group.add(overScene(new Line(geometry, context.material)));
}

/**
 * The drawers by kind of preview shape. `satisfies` makes the compiler ask for every kind
 * of {@link PreviewShape}.
 */
const PREVIEW_DRAWERS = {
  line: { draw: drawLine, screenBound: false },
  rectangle: { draw: drawLine, screenBound: false },
  polygon: { draw: drawLine, screenBound: false },
  outlines: {
    // The outlines of the components themselves, turned and moved; they keep their
    // geometry. Turned about the origin by the angle, the group moves the centre back.
    draw: (shape, context) => {
      const outlines = new Group();
      const { centre, angle } = shape.rotation ?? { centre: { x: 0, y: 0 }, angle: 0 };
      const radians = (angle * Math.PI) / 180;
      const [cos, sin] = [Math.cos(radians), Math.sin(radians)];
      outlines.rotation.z = radians;
      outlines.position.set(
        centre.x - (centre.x * cos - centre.y * sin) + shape.offset.x,
        centre.y - (centre.x * sin + centre.y * cos) + shape.offset.y,
        0,
      );
      if (shape.mirror !== undefined) {
        outlines.matrixAutoUpdate = false;
        outlines.matrix.copy(mirrorMatrix(shape.mirror, shape.offset));
      }
      for (const { geometry, at } of context.outlinesOf(shape.entityIds)) {
        const lines = overScene(new LineSegments(geometry, context.material));
        lines.position.set(at[0], at[1], 0);
        outlines.add(lines);
      }
      context.group.add(outlines);
    },
    screenBound: false,
  },
  // Its symbol of SNAP_MARKER_PIXELS on the screen around its point, and its hint text beside.
  snapMarker: {
    draw: (marker, context) => {
      const half = SNAP_MARKER_PIXELS / 2 / context.pixelsPerMetre;
      const { x, y } = marker.point;
      const segments = snapSymbol(marker.snap).map(([[startX, startY], [endX, endY]]) => [
        new Vector3(x + startX * half, y + startY * half, 0),
        new Vector3(x + endX * half, y + endY * half, 0),
      ]);
      const geometry = new BufferGeometry().setFromPoints(segments.flat());
      context.group.add(overScene(new LineSegments(geometry, context.material)));

      // Right of and below the symbol.
      context.addLabel(
        "viewport-snap-label",
        marker.text,
        marker.point,
        LABEL_OFFSET_PIXELS,
        LABEL_OFFSET_PIXELS,
      );
    },
    screenBound: true,
  },
  // Through its point along its direction past every edge of the view, and its hint text
  // beside its point.
  guideLine: {
    draw: (guide, context) => {
      const { point, direction } = guide;
      // Farther from the point than any corner of the view.
      const reach =
        Math.hypot(context.width, context.height) / context.pixelsPerMetre +
        distanceBetween(point, context.centre);
      const geometry = new BufferGeometry().setFromPoints([
        new Vector3(point.x - direction.x * reach, point.y - direction.y * reach, 0),
        new Vector3(point.x + direction.x * reach, point.y + direction.y * reach, 0),
      ]);
      context.group.add(overScene(new Line(geometry, context.guideMaterial)));
      context.addLabel(
        "viewport-snap-label",
        guide.text,
        point,
        LABEL_OFFSET_PIXELS,
        LABEL_OFFSET_PIXELS,
      );
    },
    screenBound: true,
  },
  // The line, a tick of DIMENSION_TICK_PIXELS on the screen across each end at 45°, as on a
  // drawing, and its text centred over its middle.
  dimension: {
    draw: (dimension, context) => {
      const { start, end } = dimension;
      const length = distanceBetween(start, end);
      // The direction of the line; any for a line of no length.
      const [alongX, alongY] =
        length === 0 ? [1, 0] : [(end.x - start.x) / length, (end.y - start.y) / length];
      // Half a tick, the direction turned by 45°.
      const half = DIMENSION_TICK_PIXELS / 2 / context.pixelsPerMetre;
      const tickX = (alongX - alongY) * Math.SQRT1_2 * half;
      const tickY = (alongX + alongY) * Math.SQRT1_2 * half;
      const ticks = [start, end].flatMap(({ x, y }) => [
        new Vector3(x - tickX, y - tickY, 0),
        new Vector3(x + tickX, y + tickY, 0),
      ]);
      const geometry = new BufferGeometry().setFromPoints([
        new Vector3(start.x, start.y, 0),
        new Vector3(end.x, end.y, 0),
        ...ticks,
      ]);
      context.group.add(overScene(new LineSegments(geometry, context.material)));

      // At the middle of the line.
      context.addLabel(
        "viewport-dimension-label",
        dimension.reference === undefined
          ? dimension.text
          : `${dimension.reference} · ${dimension.text}`,
        { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 },
        0,
        0,
      );
    },
    screenBound: true,
  },
  // Right of and above the point, clear of the hint text of a snap marker below it.
  label: {
    draw: (shape, context) =>
      context.addLabel(
        "viewport-pointer-label",
        shape.text,
        shape.point,
        LABEL_OFFSET_PIXELS,
        -LABEL_OFFSET_PIXELS - 16,
      ),
    screenBound: true,
  },
  // Its arrows along +x and +y, USER_ORIGIN_PIXELS long on the screen.
  userOrigin: {
    draw: (origin, context) => {
      const length = USER_ORIGIN_PIXELS / context.pixelsPerMetre;
      const { x, y } = origin.point;
      const segments = USER_ORIGIN_SYMBOL.map(([[startX, startY], [endX, endY]]) => [
        new Vector3(x + startX * length, y + startY * length, 0),
        new Vector3(x + endX * length, y + endY * length, 0),
      ]);
      const geometry = new BufferGeometry().setFromPoints(segments.flat());
      context.group.add(overScene(new LineSegments(geometry, context.material)));
    },
    screenBound: true,
  },
  area: {
    draw: (shape, context) => {
      if (shape.points.length >= 3) {
        const area = new Mesh(
          shapeOf(shape.points.map(({ x, y }) => [x, y] as const)),
          context.areaMaterial,
        );
        context.group.add(overScene(area));
      }
    },
    screenBound: false,
  },
  // Left of and above the point, clear of the label at the pointer right of it.
  copySign: {
    draw: (shape, context) =>
      context.addLabel(
        "viewport-copy-sign",
        shape.several ? "++" : "+",
        shape.point,
        -LABEL_OFFSET_PIXELS - 16,
        -LABEL_OFFSET_PIXELS - 16,
      ),
    screenBound: true,
  },
} as const satisfies { [K in PreviewShape["kind"]]: PreviewEntry<K> };

/** Every kind of preview shape the table draws. */
export const PREVIEW_KINDS = Object.keys(PREVIEW_DRAWERS) as PreviewShape["kind"][];

/** Draws `shape` into `context` with the drawer of its kind. */
export function drawPreviewShape(shape: PreviewShape, context: PreviewContext): void {
  // TypeScript cannot follow that the drawer of `shape.kind` takes this very shape.
  const draw = PREVIEW_DRAWERS[shape.kind].draw as PreviewDrawer<PreviewShape["kind"]>;
  draw(shape, context);
}

/** Whether `kind` is drawn anew at every zoom. */
export function isScreenBound(kind: PreviewShape["kind"]): boolean {
  return PREVIEW_DRAWERS[kind].screenBound;
}
