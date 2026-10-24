/**
 * The viewport: shows display meshes and reports clicks and the pointer. It is the only
 * module of the UI that uses three.js; the rest of the UI hands it plain data and gets
 * IDs and project coordinates back, so the engine that draws can be exchanged (see
 * "Viewport als abgeschlossene Komponente" in
 * Documentation/software-architektur/rendering-export.md). It does not know
 * `BackendClient`.
 *
 * It is a floor plan: an orthographic view from above, looking down along Z. A scene with
 * the floor plan's cut (`outlines`, since M3) shows its cut areas with their hatch patterns
 * and pens and its outlines; a scene without shows the meshes from above. The middle mouse
 * button moves the view, and so does the primary button while Space is held; the wheel
 * zooms about the pointer, also with Ctrl, as the browser reports a pinch on the trackpad.
 * It draws components highlighted when told their IDs, e.g. those of the selection, whose
 * logic it does not know; of a highlighted wall it also shows the reference line (the axis)
 * with its end points as handles. A drag with the primary button it reports as a rectangle and,
 * once released, with the components the rectangle touches. Over the scene it shows the
 * preview of a tool: lines, rectangles, closed outlines, the outlines of components at an
 * offset, snap markers with their hint text, guide lines with theirs, dimension lines
 * with their text, labels at the pointer and temporary grey areas.
 */

import {
  Box3,
  BufferGeometry,
  Color,
  DoubleSide,
  EdgesGeometry,
  Float32BufferAttribute,
  Group,
  Line,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Object3D,
  OrthographicCamera,
  Points,
  PointsMaterial,
  Raycaster,
  Scene,
  Shape,
  ShapeGeometry,
  Triangle,
  Uint32BufferAttribute,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";

import {
  WALL_ENDS,
  alongAndAcross,
  axisArc,
  axisPoint,
  facesAcrossAxis,
  pointBeside,
  referenceLinePoints,
  type PlanWall,
  type WallEnd,
} from "../plan/WallPlan";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import {
  dashLength,
  DEFAULT_PAPER_SCALE,
  dashSegments,
  edges,
  gridSegments,
  hatchLength,
  hatchSegments,
  penWidth,
  polylineSegments,
  type HatchOrientation,
  type PlanGrid,
  type PlanSegment,
} from "./PlanGeometry";
import {
  ProposedShapes,
  type ViewportProposal,
  type ViewportProposedComponent,
} from "./Proposed";

/** A point in project coordinates, in metres. In the floor plan x points right, y up. */
export interface ProjectPoint {
  readonly x: number;
  readonly y: number;
}

/**
 * The display mesh of one component, as the backend sends it: number sequences in project
 * coordinates (metres, Z up) with the ID of the component. A `SceneMesh` of
 * `BackendClient` is one.
 */
export interface ViewportMesh {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** Vertex positions as consecutive x, y, z. */
  readonly positions: readonly number[];
  /** Unit normal per vertex as consecutive x, y, z. */
  readonly normals: readonly number[];
  /** Every three indices into the vertices form one triangle. */
  readonly indices: readonly number[];
}

/**
 * A wall in plan, for its hotspots: the axis, which is its reference line, the thickness and
 * on which side of the body the axis lies, looking from its start to its end point (see
 * `PlanWall`). A `SceneWall` of `BackendClient` is one.
 */
export interface ViewportWall extends PlanWall {
  /** ID of the wall (a Project Entity ID). */
  readonly entityId: string;
}

/**
 * A cut area of the floor plan with its fill: the polygon of a layer, or of neighbouring
 * layers of the same Building Material, of a component. A `SceneCutPolygon` of
 * `BackendClient` is one.
 */
export interface ViewportCutPolygon {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** Indices of its layers, counted from 0 at the left face of the component. */
  readonly layers: readonly number[];
  /** The closed polygon, `[x, y]` in metres, its corners without repeating the first. */
  readonly points: readonly (readonly [number, number])[];
  /** ID of its pattern among the scene's `hatchPatterns`. */
  readonly hatchPatternId: string;
  /** Pen number of the pattern's lines or solid fill, among the scene's `pens`. */
  readonly foregroundPen: number;
  /** Pen number of the fill behind the pattern; `null`: transparent. */
  readonly backgroundPen: number | null;
  /** How its pattern lies; without one at the project origin along x and y. */
  readonly hatchOrientation?: ViewportHatchOrientation;
}

/**
 * How a hatch lies in plan: the origin and the axes of the pattern's own coordinates, in
 * which its angles, spacings and offsets are measured; the point `(u, v)` of the pattern
 * lies at `origin + u · xAxis + v · yAxis`. Every hatch is drawn this way, with turned,
 * scaled or skewed axes alike.
 */
export type ViewportHatchOrientation = HatchOrientation;

/**
 * A closed outline of the floor plan in a pen: of a cut area (`"cut"`), or a view line of a
 * component below the cut plane (`"view"`). A `SceneOutline` of `BackendClient` is one.
 */
export interface ViewportOutline {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** The closed outline, `[x, y]` in metres, its corners without repeating the first. */
  readonly points: readonly (readonly [number, number])[];
  /** Pen number, among the scene's `pens`. */
  readonly pen: number;
  readonly kind: "cut" | "view";
}

/**
 * A line of the floor plan in a pen, by what it shows of a component: a piece of its contour
 * (`"contour"`), the boundary between two of its layers (`"boundary"`), the end of a layer
 * at a free end (`"end"`) or its view line below the cut plane (`"view"`). A `SceneLine` of
 * `BackendClient` is one.
 */
export interface ViewportLine {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** The polyline, `[x, y]` in metres; a closed one repeats its first point at the end. */
  readonly points: readonly (readonly [number, number])[];
  /** Pen number, among the scene's `pens`. */
  readonly pen: number;
  readonly kind: "contour" | "boundary" | "end" | "view";
  /** Index of the layer of a boundary (the layer before it) or an end line; else `null`. */
  readonly layer: number | null;
  /**
   * ID of its Line Type among the scene's `lineTypes` (#178); `null`, a missing field or a
   * Line Type the scene lacks: solid.
   */
  readonly lineType?: string | null;
}

/**
 * A Line Type of the floor plan (#178): solid, or dashes each with the gap after it,
 * repeated along the line from its first point, the lengths in millimetres on paper or in
 * metres in the model. A `SceneLineType` of `BackendClient` is one.
 */
export interface ViewportLineType {
  readonly id: string;
  readonly kind: "solid" | "dashed";
  readonly dashes: readonly { readonly dash: number; readonly gap: number }[];
  /** `"paper"`: millimetres on paper at the scale 1:100; `"model"`: metres. */
  readonly scale: "paper" | "model";
}

/**
 * A hatch pattern of the floor plan: a solid fill or families of parallel lines, its lengths
 * in millimetres on paper or in metres in the model. A `SceneHatchPattern` of
 * `BackendClient` is one.
 */
export interface ViewportHatchPattern {
  readonly id: string;
  readonly kind: "solid" | "lines";
  /** The line families: direction in degrees, spacing and shift from the origin across them. */
  readonly lines: readonly {
    readonly angle: number;
    readonly spacing: number;
    readonly offset: number;
  }[];
  /** `"paper"`: millimetres on the screen at every zoom; `"model"`: metres. */
  readonly scale: "paper" | "model";
  /** Opacity of the foreground from 0 to 100. */
  readonly opacity: number;
}

/** A pen: its number, colour as `#rrggbb` and width in millimetres on paper. */
export interface ViewportPen {
  readonly number: number;
  readonly color: string;
  readonly width: number;
}

/** A cut area as the floor plan draws it, for tests ({@link ViewportContent}). */
export interface ViewportPlanArea {
  readonly entityId: string;
  readonly hatchPatternId: string;
  /** Colour of the background; `null`: transparent. */
  readonly background: string | null;
  /** Colour of the lines or the solid fill. */
  readonly foreground: string;
  /** Opacity of the foreground from 0 to 1. */
  readonly opacity: number;
  /** The spacing of each line family in the model at the current zoom, in metres. */
  readonly spacings: readonly number[];
  /** How many line pieces lie in the area at the current zoom. */
  readonly segments: number;
  /**
   * Width of its lines in the model at the current zoom, in metres, like that of a
   * {@link ViewportPlanLine}; `null` for a solid fill.
   */
  readonly width: number | null;
  /** The pieces of its lines as drawn, each from one edge of the area to another, in metres. */
  readonly hatchLines: readonly PlanSegment[];
}

/**
 * How the floor plan draws its lines, the outlines, view lines and the lines of hatches:
 * `"pen"` in the width of their pens, `"thin"` all 1 px wide on the screen. Backgrounds and
 * solid fills stay areas either way.
 */
export type ViewportLineWeight = "pen" | "thin";

/**
 * The construction grid (Konstruktionsraster) the floor plan draws under everything else:
 * major lines every `major` metres and minor lines every `minor` metres between them, in
 * the direction `angle` (degrees, counter-clockwise from x) and square to it, through the
 * project origin. See {@link Viewport.setGrid}.
 */
export type ViewportGrid = PlanGrid;

/** A line of the grid as drawn, from one edge of the visible area to the other. */
export type ViewportGridLine = readonly [ProjectPoint, ProjectPoint];

/** A line or outline as the floor plan draws it, for tests ({@link ViewportContent}). */
export interface ViewportPlanLine {
  readonly entityId: string;
  readonly kind: ViewportOutline["kind"] | ViewportLine["kind"];
  readonly color: string;
  /** Width in the model at the current zoom, in metres. */
  readonly width: number;
  /**
   * Only for a dashed line (#178): each dash with the gap after it, in metres in the model,
   * and how many straight pieces its dashes draw.
   */
  readonly dashes?: readonly { readonly dash: number; readonly gap: number }[];
  readonly pieces?: number;
}

/**
 * What the viewport shows: display meshes, e.g. those of one Storey, and the walls among
 * them in plan, whose hotspots a click reports, as far as they are shown; without `walls`,
 * a click reports bodies only. With `outlines`, the floor plan's cut, it draws the plan
 * instead of the meshes: the cut polygons with their hatch patterns and pens, and the
 * outlines in their pens; a component shows (and a click hits it) within its outlines, so
 * one with meshes but without outlines, e.g. above the cut plane, does not show. A
 * `StoreyScene` of `BackendClient` is one.
 */
export interface ViewportScene {
  readonly meshes: readonly ViewportMesh[];
  readonly walls?: readonly ViewportWall[];
  readonly cutPolygons?: readonly ViewportCutPolygon[];
  readonly outlines?: readonly ViewportOutline[];
  /** The hatch patterns the cut polygons name. */
  readonly hatchPatterns?: readonly ViewportHatchPattern[];
  /** The pens the cut polygons and outlines name; a missing one draws in `--text`, 1 px. */
  readonly pens?: readonly ViewportPen[];
  /**
   * The lines of the floor plan, drawn in their pens instead of the outlines, which then
   * only give the area a click hits; without them, it draws the outlines in their pens.
   */
  readonly lines?: readonly ViewportLine[];
  /** The Line Types the lines name (#178); without them every line is solid. */
  readonly lineTypes?: readonly ViewportLineType[];
}

/**
 * A place of a component that a click can hit, by `kind`: its body (`"body"`, the display
 * mesh, its long edges included, beside every mesh also within {@link EDGE_PIXELS} outside
 * a long edge of a wall that is not its reference line); an end point of the axis of a wall
 * (`"endpoint"`, `end` `"start"` or `"end"`); the reference line of a wall between its ends
 * (`"referenceLine"`, with `point`, the click projected onto the line).
 */
export type ViewportHotspot =
  | { readonly kind: "body"; readonly entityId: string }
  | { readonly kind: "endpoint"; readonly entityId: string; readonly end: WallEnd }
  | { readonly kind: "referenceLine"; readonly entityId: string; readonly point: ProjectPoint };

/**
 * A line of the preview, e.g. the axis of the wall the wall tool would create; with an
 * `arcAngle` other than 0 it runs on the arc between its ends, like the reference line of an
 * arc wall (`placement.arcAngle`: degrees, positive bulging left).
 */
export interface PreviewLine {
  readonly kind: "line";
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
  readonly arcAngle?: number;
}

/**
 * A rectangle of the preview from two opposite corners, e.g. the one a drag spans; with
 * `dashed` its outline is dashed ({@link DASH_PIXELS} on, {@link GAP_PIXELS} off, at every
 * zoom), otherwise solid.
 */
export interface PreviewRectangle {
  readonly kind: "rectangle";
  readonly corners: readonly [ProjectPoint, ProjectPoint];
  readonly dashed?: boolean;
}

/**
 * A closed outline of the preview through `points`, back to the first, e.g. the plan of a
 * wall with a new end („Ecke verschieben“); with `dashed` dashed like a
 * {@link PreviewRectangle}, e.g. a Markierungsbereich, otherwise solid.
 */
export interface PreviewPolygon {
  readonly kind: "polygon";
  readonly points: readonly ProjectPoint[];
  readonly dashed?: boolean;
}

/**
 * The outlines of shown components, moved by `offset` in the plan, e.g. where the
 * components being moved would go, and first turned by `rotation` if given, e.g. where the
 * components being rotated would go („Drehen“). An ID the scene does not show has no
 * outline.
 */
export interface PreviewOutlines {
  readonly kind: "outlines";
  /** The IDs of the components whose outlines it shows. */
  readonly entityIds: readonly string[];
  /** How far the outlines lie from their components, in metres along x and y. */
  readonly offset: ProjectPoint;
  /** A turn of the outlines about `centre` by `angle` degrees counter-clockwise, before `offset`. */
  readonly rotation?: PreviewRotation;
  /**
   * A mirror image of the outlines at the line through `start` and `end`, e.g. where the
   * components being mirrored would go („Spiegeln“), before `offset` and instead of
   * `rotation`. Two equal points mirror nothing.
   */
  readonly mirror?: PreviewMirror;
}

/** The axis of a mirror image in the plan: the line through two points. */
export interface PreviewMirror {
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
}

/** A turn in the plan about `centre` by `angle` degrees counter-clockwise. */
export interface PreviewRotation {
  readonly centre: ProjectPoint;
  readonly angle: number;
}

/**
 * The kind of a snap (Fangart), which picks the symbol of its marker: a wall end
 * (`"endpoint"`, „Endpunkt“), the middle of the reference line of a wall (`"midpoint"`,
 * „Mitte“), the point where the reference lines of two walls cross, extended beyond their
 * ends (`"intersection"`, „Schnittpunkt“), or the foot of the perpendicular from the point a
 * tool goes out from onto the reference line of a wall (`"perpendicular"`, „Lot“),
 * or a point on the reference line of a wall
 * between its ends (`"referenceLine"`, „Auf Bezugslinie“), or a point on a long edge of a
 * wall (`"edge"`, „Kante“), or the user origin (`"userOrigin"`, „Benutzerursprung“), or the
 * centre of an arc wall (`"center"`, „Zentrum“), or the point of contact of a tangent to an
 * arc wall (`"tangent"`, „Tangente“), or a
 * point of the special snap (Sonderfang) on a reference line: a division point
 * (`"division"`, „Teilung 1/3“) or a point at a distance from an end (`"distance"`, „Abstand
 * 1.20 m“), or a crossing of the construction grid (`"gridPoint"`, „Rasterpunkt“) or a point
 * on one of its lines (`"gridLine"`, „Rasterlinie“), or the crossing of two track lines
 * (`"guideCrossing"`, „Schnitt zweier Spurlinien“) or a point on a track line
 * (`"guideLine"`, „Spurlinie“). A new kind is a new value here and a symbol in the viewport.
 */
export type SnapKind =
  | "endpoint"
  | "midpoint"
  | "center"
  | "intersection"
  | "perpendicular"
  | "tangent"
  | "referenceLine"
  | "edge"
  | "userOrigin"
  | "division"
  | "distance"
  | "guideCrossing"
  | "guideLine"
  | "gridPoint"
  | "gridLine";

/**
 * The marker of a snap (Fangmarkierung): a symbol for its kind `snap`, the same size on the
 * screen at every zoom, centred on `point`, and beside it the hint text `text`, e.g.
 * „Endpunkt“.
 */
export interface PreviewSnapMarker {
  readonly kind: "snapMarker";
  readonly snap: SnapKind;
  readonly point: ProjectPoint;
  readonly text: string;
}

/**
 * A guide line (Hilfslinie): the line without end through `point` along `direction`, a unit
 * vector, drawn across the whole view at every zoom, and beside `point` the hint text
 * `text`, e.g. „90°“ for a direction snapped to the axis of the plan upwards.
 */
export interface PreviewGuideLine {
  readonly kind: "guideLine";
  readonly point: ProjectPoint;
  readonly direction: ProjectPoint;
  readonly text: string;
}

/**
 * A dimension line (Maßlinie) of a measurement: from `start` to `end`, with a tick of the
 * same size on the screen at every zoom across each end, and the text `text` over its
 * middle, e.g. „5.00 m · 53.1° · Δx 3.00 · Δy 4.00“. With `reference`, the abbreviation of
 * the reference (Bezug) the value is measured at, e.g. „IK“ for the inner edge, the text is
 * led by it: „IK · Abstand 3.76 m · Winkel 0.0°“.
 */
export interface PreviewDimension {
  readonly kind: "dimension";
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
  readonly text: string;
  readonly reference?: string;
}

/**
 * A label at the pointer (Etikett am Zeiger): the text `text` beside `point`, the same size
 * on the screen at every zoom, e.g. length and angle of the wall being drawn, „3.50 m ·
 * 90.0°“.
 */
export interface PreviewLabel {
  readonly kind: "label";
  readonly point: ProjectPoint;
  readonly text: string;
}

/**
 * The user origin (Benutzerursprung), the temporary zero point of the coordinates: two short
 * arrows from `point` along +x and +y, the same size on the screen at every zoom.
 */
export interface PreviewUserOrigin {
  readonly kind: "userOrigin";
  readonly point: ProjectPoint;
}

/**
 * A temporary area (Fläche) of the preview: the polygon through `points`, back to the first,
 * filled in a pale grey without outline or text, e.g. the area „Messen“ measures between its
 * points and the pointer. Its corners may cross; it is filled as given.
 */
export interface PreviewArea {
  readonly kind: "area";
  readonly points: readonly ProjectPoint[];
}

/**
 * The sign of a copy at the pointer (Kopie, #147): „+“ left of and above `point`, the same
 * size on the screen at every zoom, while a move, a rotation or a mirroring makes a copy
 * instead of moving the selection; „++“ with `several`, while each click makes one more.
 */
export interface PreviewCopySign {
  readonly kind: "copySign";
  readonly point: ProjectPoint;
  readonly several: boolean;
}

/**
 * One shape of the preview, which shows over the scene what a tool is doing; `kind` says
 * which shape it is.
 */
export type PreviewShape =
  | PreviewLine
  | PreviewRectangle
  | PreviewPolygon
  | PreviewOutlines
  | PreviewSnapMarker
  | PreviewGuideLine
  | PreviewDimension
  | PreviewLabel
  | PreviewUserOrigin
  | PreviewArea
  | PreviewCopySign;

/** The pointer over the viewport in project coordinates: moved, or clicked. */
export interface ViewportPointer {
  /** `"click"`: a click with the primary button. */
  readonly kind: "move" | "click";
  readonly point: ProjectPoint;
  /** Whether Shift was held. */
  readonly shift: boolean;
  /** Whether Alt was held, e.g. to lift the angle snap of a tool. */
  readonly alt: boolean;
  /**
   * Whether Ctrl was held, e.g. for a copy while moving, for trimming a wall or for the
   * syringe.
   */
  readonly ctrl: boolean;
  /**
   * The scale of the view at that moment, in px per metre, e.g. for a tool that snaps to
   * points within a radius on the screen.
   */
  readonly pixelsPerMetre: number;
}

/**
 * A drag with the primary button: the pointer moved more than 4 px while the button was
 * down, which is no click. Its rectangle in the plan spans from where the button went down
 * to the pointer.
 */
export interface ViewportDrag {
  /**
   * `"move"` while the button is down; `"end"` once it is released; `"cancel"` when the
   * browser takes the pointer away before.
   */
  readonly kind: "move" | "end" | "cancel";
  /** The two corners in project coordinates: where the button went down, and the pointer. */
  readonly corners: readonly [ProjectPoint, ProjectPoint];
  /** Whether Shift was held. */
  readonly shift: boolean;
  /**
   * With `"end"`, the IDs of the components whose display mesh the rectangle touches in the
   * plan, in the order of the scene; otherwise none.
   */
  readonly entityIds: readonly string[];
  /**
   * With `"end"`, the IDs of the components whose display mesh the rectangle contains
   * completely in the plan, in the order of the scene, a part of `entityIds`; otherwise none.
   */
  readonly containedEntityIds: readonly string[];
}

export interface ViewportOptions {
  /**
   * `"webgl"` draws with three.js on WebGL 2. `"none"` switches the renderer off: the
   * viewport builds its scene, picks and converts coordinates just the same, but draws
   * nothing, e.g. in jsdom, which has no WebGL. Without it, the viewport draws where the
   * browser has WebGL 2.
   */
  readonly renderer?: "webgl" | "none";
  /**
   * A click with the primary button: the ID of the component whose body it hits (the first
   * body among the hotspots), `null` beside every component, the click as `onPointer` got it
   * just before, and the hotspots under the pointer. These are, in this order, the end points
   * of the axes of walls within {@link HOTSPOT_PIXELS} on the screen, the nearest first, the
   * reference lines between their ends within {@link REFERENCE_LINE_PIXELS}, the nearest
   * first, and then the bodies under the pointer, the topmost first, or, beside every display
   * mesh, those of the walls with a long edge within {@link EDGE_PIXELS}, the nearest first;
   * none beside all of them. Last, the IDs of all components under the pointer, each once,
   * e.g. to step through them: the bodies under the pointer, the topmost first (so the hit one
   * comes first), then the walls with a long edge within {@link EDGE_PIXELS} beside them, the
   * nearest first, then the other walls with an end point or the reference line among the
   * hotspots; none beside all of them.
   */
  readonly onPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
    entityIds: readonly string[],
  ) => void;
  /**
   * A double click with the primary button, after the two clicks it consists of: the ID of
   * the component whose body it hits, as for `onPick`, `null` beside every component.
   */
  readonly onDoublePick?: (entityId: string | null) => void;
  /**
   * A right click: built like `onPick`, with the component, the hotspots and all components
   * under the pointer, but no `onPick` and no `onPointer`, e.g. for a context menu. The
   * browser's own menu does not open.
   */
  readonly onContextPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
    entityIds: readonly string[],
  ) => void;
  /**
   * The pointer moved or clicked; not while the middle button moves the view. During a
   * drag it moves, but there is no click.
   */
  readonly onPointer?: (pointer: ViewportPointer) => void;
  /**
   * The pointer moved onto other components: the IDs of all components under it, built like
   * the last argument of `onPick`, after `onPointer`, each time they change; `[]` once it is
   * beside all of them or leaves the view. Not while the middle button moves the view. E.g.
   * to step through the components under the pointer.
   */
  readonly onHover?: (entityIds: readonly string[]) => void;
  /** A drag with the primary button, each move after `onPointer`. */
  readonly onDrag?: (drag: ViewportDrag) => void;
  /**
   * The scale of the view, in px per metre: once when the viewport is created and after
   * every change, e.g. by zooming; moving the view keeps it.
   */
  readonly onScale?: (pixelsPerMetre: number) => void;
}

/**
 * The reference line of a highlighted wall, which the viewport shows over it: its axis, the
 * two end points drawn as handles that a click can grab.
 */
export interface ViewportReferenceLine {
  /** ID of the wall. */
  readonly entityId: string;
  /** Start and end point of the axis, in project coordinates (metres). */
  readonly ends: readonly [ProjectPoint, ProjectPoint];
  /**
   * For an arc wall, the line drawn along the arc from the start to the end point, split into
   * chords no farther than 1 mm from it; none for a straight wall.
   */
  readonly points?: readonly ProjectPoint[];
}

/** What a viewport shows, as plain data, e.g. for tests, which run without WebGL. */
export interface ViewportContent {
  /** The scale of the view, in px per metre. */
  readonly pixelsPerMetre: number;
  /** The IDs of the shown components, one object per ID, in the order of the scene. */
  readonly objectIds: readonly string[];
  /**
   * The IDs of the pale underlay (see {@link Viewport.setUnderlay}), one per component, in
   * its order; `[]` without one.
   */
  readonly underlayIds: readonly string[];
  /**
   * The shapes of the preview as last set, in their order; none without a preview. Outlines
   * name only the IDs of shown components, in the order of the scene.
   */
  readonly preview: readonly PreviewShape[];
  /** The IDs of the shown components that are drawn highlighted, in the order of the scene. */
  readonly highlightedIds: readonly string[];
  /**
   * The components of the preview of an open AI Change Set (#223, see
   * {@link Viewport.setProposed}), each once with what it proposes, in its order; `[]`
   * without one.
   */
  readonly proposed: readonly ViewportProposedComponent[];
  /**
   * The reference lines with their handles, one per highlighted wall of the scene that has
   * a display mesh, in the order of its walls.
   */
  readonly referenceLines: readonly ViewportReferenceLine[];
  /**
   * The floor plan's cut as drawn at the current zoom, in the order of the scene: the cut
   * areas with a known pattern and the outlines; `null` for a scene without it.
   */
  readonly plan: {
    readonly areas: readonly ViewportPlanArea[];
    readonly lines: readonly ViewportPlanLine[];
  } | null;
  /**
   * The lines of the construction grid as drawn in the visible area at the current zoom,
   * major and minor (without those on a major line); a family closer than a few pixels is
   * empty. `null` without a grid (see {@link Viewport.setGrid}).
   */
  readonly grid: {
    readonly major: readonly ViewportGridLine[];
    readonly minor: readonly ViewportGridLine[];
  } | null;
  /**
   * The pointer the view draws itself (#198), `null` while the pointer is not over it. See
   * {@link ViewportPointerShape}.
   */
  readonly pointer: ViewportPointerShape | null;
}

/** The two kinds the user chooses from (working environment, #198). */
export type ViewportPointerStyle = "crosshair" | "arrow";

/** The tool a click would use now (#199), shown instead of the chosen pointer. */
export type ViewportPointerTool = "eyedropper" | "syringe";

/**
 * The kinds of pointer over the view: `crosshair` two lines across the whole view through the
 * point, `arrow` an arrow with its tip at the point (the styles, {@link ViewportPointerStyle});
 * `eyedropper` and `syringe` the Pipette and the Spritze with their tip at the point (the
 * tools, {@link ViewportPointerTool}); `pan` the system's hand (moving the view with Space or
 * the middle button), which the view does not draw itself.
 */
export type ViewportPointerKind = ViewportPointerStyle | ViewportPointerTool | "pan";

/**
 * What the view shows as its pointer, as plain data, e.g. for tests: its `kind`, its
 * `colour` (always black, whatever lies under it) and the `point` it sits on in project
 * coordinates: the snapped point if the caller named one (see
 * {@link Viewport.setPointerSnap}), else the pointer itself.
 */
export interface ViewportPointerShape {
  readonly kind: ViewportPointerKind;
  readonly colour: string;
  readonly point: ProjectPoint | null;
}

/** The colour of the pointer the view draws: black, also over the selection. */
const POINTER_COLOUR = "#000000";

/** Size of the handles at the end points of a reference line, in px on the screen. */
const HANDLE_PIXELS = 7;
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
/**
 * The kinds of preview shape drawn anew at every zoom: snap markers, ticks and the user
 * origin keep their size, guide lines span the view, and texts keep their place on the
 * screen.
 */
const SCREEN_BOUND_PREVIEW: ReadonlySet<PreviewShape["kind"]> = new Set([
  "snapMarker",
  "userOrigin",
  "guideLine",
  "dimension",
  "label",
  "copySign",
]);
/** How opaque the temporary area of the preview is, 0 to 1. */
const AREA_OPACITY = 0.25;
/** The dashes of a dashed preview outline and the gaps between them, in px on the screen. */
export const DASH_PIXELS = 6;
export const GAP_PIXELS = 4;
/** A press of the primary button that moves farther than this, in px, is a drag. */
const DRAG_PIXELS = 4;
/** A click as close as this to an end point of an axis, in px on the screen, hits it. */
export const HOTSPOT_PIXELS = 6;
/**
 * A click as close as this to the reference line of a wall, in px on the screen, between its
 * ends, hits the line: a narrow strip around the line shown, so that beside it is the body.
 */
export const REFERENCE_LINE_PIXELS = 3;
/**
 * A click beside every display mesh as close as this to a long edge of a wall, in px on the
 * screen, hits its body: the edge drawn belongs to it. The long edge that is the reference
 * line has the strip of {@link REFERENCE_LINE_PIXELS} instead.
 */
export const EDGE_PIXELS = 3;
/** The scale before anyone zooms: 50 px per metre, so 800 px show 16 m. */
const DEFAULT_PIXELS_PER_METRE = 50;
/** Zoom limits: 0.5 px per metre (800 px show 1.6 km) up to 20 px per millimetre. */
const MIN_PIXELS_PER_METRE = 0.5;
const MAX_PIXELS_PER_METRE = 20_000;
/** Zoom per pixel the wheel turns: one notch of 100 px zooms by about 16 %. */
const ZOOM_PER_WHEEL_PIXEL = 0.0015;
/** Pixels per line, for a wheel that counts in lines. */
const WHEEL_LINE_PIXELS = 16;
/** The share of width or height the scene fills after {@link Viewport.showAll}. */
const SHOW_ALL_FILL = 0.8;
/** How opaque the fills of the underlay are: pale beside the scene. */
const UNDERLAY_OPACITY = 0.3;
/** How opaque the lines of the underlay are: thin, so a little stronger than its fills. */
const UNDERLAY_LINE_OPACITY = 0.5;
/** The underlay is drawn after the grid (−2, −1) and before the scene (0 and up). */
const UNDERLAY_ORDER = -0.5;
/** The camera looks down from this height; it sees from 5 km below to 5 km above zero. */
const CAMERA_HEIGHT = 5_000;

/** The viewports that have not been disposed, by the element they fill. */
const live = new Map<Element, Viewport>();

/**
 * What the viewport in `element` (or `element` itself) shows; `undefined` if there is no
 * viewport in it. For tests, which see neither WebGL nor the picture.
 */
export function viewportContent(element: Element): ViewportContent | undefined {
  for (const [host, viewport] of live) {
    if (element.contains(host)) {
      return viewport.content();
    }
  }
  return undefined;
}

/**
 * A viewport filling the element `host`: it puts a `<canvas>` into it and listens to the
 * pointer there. Before anyone moves the view, the project origin lies in the middle at
 * 50 px per metre. Throw it away with {@link dispose}.
 */
export class Viewport {
  readonly #host: HTMLElement;
  readonly #options: ViewportOptions;
  readonly #canvas: HTMLCanvasElement;
  readonly #renderer: WebGLRenderer | null;
  readonly #scene = new Scene();
  readonly #camera = new OrthographicCamera();
  readonly #raycaster = new Raycaster();
  /** One group per component, named by its ID. */
  readonly #objects = new Group();
  /** The filled meshes of all components, which a click can hit. */
  #fills: Mesh[] = [];
  /** The walls of the scene in plan, whose end points a click can hit. */
  #walls: readonly ViewportWall[] = [];
  readonly #fillMaterial: MeshBasicMaterial;
  readonly #outlineMaterial: LineBasicMaterial;
  readonly #highlightFillMaterial: MeshBasicMaterial;
  readonly #highlightOutlineMaterial: LineBasicMaterial;
  /** The IDs to draw highlighted, also in a later scene. */
  #highlighted: ReadonlySet<string> = new Set();
  /** The IDs of the components under the pointer as last reported to `onHover`. */
  #hovered: readonly string[] = [];
  /** One line per shape of the preview, for outlines a group of them. */
  readonly #previewShapes = new Group();
  readonly #previewMaterial: LineBasicMaterial;
  /** The fill of a temporary area of the preview, pale grey. */
  readonly #areaMaterial: MeshBasicMaterial;
  /** Guide lines: the colour of the preview, paler, so the line being drawn stands out. */
  readonly #guideMaterial: LineBasicMaterial;
  /** Dashed preview rectangles: the colour of the preview, dashes as long at every zoom. */
  readonly #dashedPreviewMaterial: LineDashedMaterial;
  #preview: readonly PreviewShape[] = [];
  /**
   * The hint texts of the snap markers and the texts of the dimension lines of the preview,
   * as elements over the canvas.
   */
  #labels: HTMLElement[] = [];
  /** The reference lines of the highlighted walls and their handles. */
  readonly #referenceShapes = new Group();
  readonly #handleMaterial: PointsMaterial;
  /** The floor plan's cut of the scene; `null` for a scene that shows its meshes. */
  #plan:
    | (Required<Omit<ViewportScene, "meshes" | "walls" | "lines">> & {
        readonly lines: readonly ViewportLine[] | null;
      })
    | null = null;
  /** The scale the plan was last drawn at. */
  #planScale = 0;
  /** What the plan draws, as plain data. */
  #planContent: ViewportContent["plan"] = null;
  /** How the plan draws its lines, see {@link setLineWeight}. */
  #lineWeight: ViewportLineWeight = "pen";
  /** The paper scale of the plan, 1:n, see {@link setPaperScale}. */
  #paperScale = DEFAULT_PAPER_SCALE;
  /** The construction grid, see {@link setGrid}; `null`: none. */
  #grid: ViewportGrid | null = null;
  /** The lines of the grid, under everything else. */
  readonly #gridShapes = new Group();
  readonly #gridMajorMaterial: LineBasicMaterial;
  readonly #gridMinorMaterial: LineBasicMaterial;
  /** What the grid draws, as plain data. */
  #gridContent: ViewportContent["grid"] = null;
  /**
   * The pale underlay, see {@link setUnderlay}: one group per component, between the grid
   * and the scene; nothing in it can be hit.
   */
  readonly #underlay = new Group();
  readonly #underlayFillMaterial: MeshBasicMaterial;
  readonly #underlayLineMaterial: LineBasicMaterial;
  /** The preview of an open AI Change Set (#223), see {@link setProposed}. */
  readonly #proposed: ProposedShapes;
  /** The area a click hits in the plan: invisible, or tinted when highlighted. */
  readonly #pickMaterial: MeshBasicMaterial;
  readonly #highlightPickMaterial: MeshBasicMaterial;
  /** Outlines of highlighted components in the plan. */
  readonly #highlightLineMaterial: MeshBasicMaterial;
  /** Colour of a pen the scene does not have. */
  readonly #penFallbackColour: string;

  /** What the view shows: the project point in its middle and the scale. */
  #centre: ProjectPoint = { x: 0, y: 0 };
  #pixelsPerMetre = DEFAULT_PIXELS_PER_METRE;
  /** The scale last reported to {@link ViewportOptions.onScale}. */
  #reportedScale: number | null = null;
  #width = 0;
  #height = 0;
  /** {@link showAll} waits for the element to get a size. */
  #showAllPending = false;
  /** Whether Space is held: then the primary button moves the view. */
  #spaceHeld = false;
  /** Whether the pointer is over the view: then Space does nothing else, e.g. press a button. */
  #pointerOver = false;
  /** The pointer as the last move reported it, in project coordinates; `null` outside. */
  #pointerRaw: ProjectPoint | null = null;
  /** The kind of pointer the user chose, see {@link setPointerStyle}. */
  #pointerStyle: ViewportPointerStyle = "crosshair";
  /** The Pipette or Spritze a click would use, see {@link setPointerTool}; `null`: none. */
  #pointerTool: ViewportPointerTool | null = null;
  /** The snapped point the pointer sits on, see {@link setPointerSnap}; `null`: none. */
  #pointerSnap: ProjectPoint | null = null;
  /** The layer the pointer is drawn on, over the canvas and under the palettes. */
  readonly #pointerLayer: HTMLDivElement;
  /** While a button moves the view: its pointer and where it was last. */
  #pan: { pointerId: number; x: number; y: number } | null = null;
  /**
   * While the primary button is down: its pointer, where it went down (in px and in project
   * coordinates), where the pointer was last, and whether it has become a drag.
   */
  #press: {
    pointerId: number;
    x: number;
    y: number;
    start: ProjectPoint;
    end: ProjectPoint;
    dragging: boolean;
  } | null = null;
  /** After a drag, the click the browser sends on release is none. */
  #swallowClick = false;

  readonly #listening = new AbortController();
  readonly #resizeObserver: ResizeObserver | null;
  #frame = 0;

  constructor(host: HTMLElement, options: ViewportOptions = {}) {
    this.#host = host;
    this.#options = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.className = "viewport-canvas";
    // The view draws its own pointer (#198).
    this.#canvas.style.cursor = "none";
    host.append(this.#canvas);
    this.#pointerLayer = document.createElement("div");
    this.#pointerLayer.className = "viewport-pointer";
    host.append(this.#pointerLayer);
    this.#renderer = createRenderer(this.#canvas, options.renderer);

    // Colours of the template, from the CSS variables of the page.
    const colour = (variable: string, fallback: string) => {
      const value = getComputedStyle(host).getPropertyValue(variable).trim();
      return new Color(value === "" ? fallback : value);
    };
    this.#renderer?.setClearColor(colour("--panel", "#ffffff"));
    this.#fillMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      side: DoubleSide,
    });
    // Lines lie in the planes of the faces; without the depth test they stay visible.
    this.#outlineMaterial = new LineBasicMaterial({
      color: colour("--text", "#1d1d1f"),
      depthTest: false,
    });
    this.#highlightFillMaterial = new MeshBasicMaterial({
      color: colour("--accent-dim", "#8ab8f0"),
      side: DoubleSide,
    });
    this.#highlightOutlineMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      depthTest: false,
    });
    this.#previewMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      depthTest: false,
    });
    this.#areaMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      transparent: true,
      opacity: AREA_OPACITY,
      depthTest: false,
      depthWrite: false,
      side: DoubleSide,
    });
    this.#dashedPreviewMaterial = new LineDashedMaterial({
      color: colour("--accent", "#0a84ff"),
      depthTest: false,
    });
    this.#guideMaterial = new LineBasicMaterial({
      color: colour("--accent", "#0a84ff"),
      transparent: true,
      opacity: 0.45,
      depthTest: false,
    });
    this.#pickMaterial = planMaterial("#000000", 0);
    this.#highlightPickMaterial = planMaterial(colour("--accent-dim", "#8ab8f0").getStyle(), 0.4);
    this.#highlightLineMaterial = planMaterial(colour("--accent", "#0a84ff").getStyle(), 1);
    this.#penFallbackColour = `#${colour("--text", "#1d1d1f").getHexString()}`;
    // Squares of the same size at every zoom.
    this.#handleMaterial = new PointsMaterial({
      color: colour("--accent", "#0a84ff"),
      size: HANDLE_PIXELS,
      sizeAttenuation: false,
      depthTest: false,
    });
    // The grid in the colour of borders, its minor lines paler; it neither hides nor is hit.
    const gridMaterial = (opacity: number) =>
      new LineBasicMaterial({
        color: colour("--border", "#d2d2d7"),
        transparent: true,
        opacity,
        depthTest: false,
        depthWrite: false,
      });
    this.#gridMajorMaterial = gridMaterial(1);
    this.#gridMinorMaterial = gridMaterial(0.45);
    // The underlay pale in `--dim`, without writing depth: the components cover it, and
    // the meshes of a scene without a floor plan, which lie higher, hide it.
    this.#underlayFillMaterial = new MeshBasicMaterial({
      color: colour("--dim", "#86868b"),
      side: DoubleSide,
      transparent: true,
      opacity: UNDERLAY_OPACITY,
      depthWrite: false,
    });
    this.#underlayLineMaterial = new LineBasicMaterial({
      color: colour("--dim", "#86868b"),
      transparent: true,
      opacity: UNDERLAY_LINE_OPACITY,
      depthWrite: false,
    });
    this.#proposed = new ProposedShapes(
      colour("--accent", "#0a84ff").getStyle(),
      colour("--dim", "#86868b").getStyle(),
    );
    this.#scene.add(
      this.#gridShapes,
      this.#underlay,
      this.#objects,
      this.#proposed.group,
      this.#referenceShapes,
      this.#previewShapes,
    );

    this.#listen();
    this.#resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#resize());
    this.#resizeObserver?.observe(host);
    this.#resize();
    this.#reportScale();
    live.set(host, this);
  }

  /**
   * Shows `scene` instead of the previous one: one object per component ID. What the view
   * shows and which IDs are highlighted stay as they are.
   */
  setScene(scene: ViewportScene): void {
    this.#walls = structuredClone(scene.walls ?? []);
    if (scene.outlines !== undefined) {
      this.#plan = structuredClone({
        cutPolygons: scene.cutPolygons ?? [],
        outlines: scene.outlines,
        hatchPatterns: scene.hatchPatterns ?? [],
        pens: scene.pens ?? [],
        lines: scene.lines ?? null,
        lineTypes: scene.lineTypes ?? [],
      });
      this.#drawPlan();
      return;
    }
    this.#plan = null;
    this.#planContent = null;
    this.#clearObjects();
    const byId = new Map<string, Group>();
    for (const mesh of scene.meshes) {
      const geometry = new BufferGeometry();
      geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
      geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
      geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
      const fill = new Mesh(geometry, this.#fillMaterial);
      const outline = new LineSegments(new EdgesGeometry(geometry), this.#outlineMaterial);
      outline.renderOrder = 1;

      let object = byId.get(mesh.entityId);
      if (object === undefined) {
        object = new Group();
        object.name = mesh.entityId;
        byId.set(mesh.entityId, object);
        this.#objects.add(object);
      }
      object.add(fill, outline);
      this.#fills.push(fill);
    }
    this.#applyHighlight();
    this.#drawReferenceLines();
    // Outlines in the preview follow the new scene.
    this.#drawPreview();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Shows `underlay` pale under the scene, e.g. the scene of the Storey below
   * („Durchscheinen“), instead of the previous one; `null`: none. Like {@link setScene} it
   * draws the floor plan's cut where it has `outlines`: each outline as a thin pale line,
   * without fills, hatches and pens; otherwise its meshes, pale filled and outlined. A
   * click, a drag, a hotspot or a highlight never finds it, and a new scene keeps it.
   */
  setUnderlay(underlay: Pick<ViewportScene, "meshes" | "outlines"> | null): void {
    this.#clearUnderlay();
    const byId = new Map<string, Group>();
    const objectOf = (entityId: string): Group => {
      let object = byId.get(entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        byId.set(entityId, object);
        this.#underlay.add(object);
      }
      return object;
    };
    if (underlay?.outlines !== undefined) {
      for (const outline of underlay.outlines) {
        const line = new LineSegments(
          new BufferGeometry().setFromPoints(
            edges(outline.points).flatMap((segment) =>
              segment.map(([x, y]) => new Vector3(x, y, 0)),
            ),
          ),
          this.#underlayLineMaterial,
        );
        line.renderOrder = UNDERLAY_ORDER;
        objectOf(outline.entityId).add(line);
      }
    } else {
      for (const mesh of underlay?.meshes ?? []) {
        const geometry = new BufferGeometry();
        geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
        geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
        geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
        const fill = new Mesh(geometry, this.#underlayFillMaterial);
        const line = new LineSegments(new EdgesGeometry(geometry), this.#underlayLineMaterial);
        fill.renderOrder = line.renderOrder = UNDERLAY_ORDER;
        objectOf(mesh.entityId).add(fill, line);
      }
    }
    this.#underlay.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Draws the components with the IDs `ids` highlighted, the others as usual; it holds
   * for later scenes too. An ID the scene does not show highlights nothing.
   */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = new Set(ids);
    this.#applyHighlight();
    this.#drawReferenceLines();
    this.#requestRender();
  }

  /**
   * Shows `proposal`, the preview of an open AI Change Set (#223), over the scene instead of
   * the previous one; `null`: none. Its outlines (or meshes without) are drawn in the colour
   * of the highlight, deleted components dashed and pale; a click never finds them, and a
   * new scene keeps them.
   */
  setProposed(proposal: ViewportProposal | null): void {
    this.#proposed.set(proposal);
    this.#requestRender();
  }

  /**
   * Shows `shapes` as the preview, over the scene, instead of the previous one; `[]`: none.
   * Outlines follow later scenes.
   */
  setPreview(shapes: readonly PreviewShape[]): void {
    this.#preview = structuredClone(shapes);
    this.#drawPreview();
    this.#requestRender();
  }

  /**
   * Draws the lines of the floor plan's cut, outlines, view lines and the lines of hatches,
   * in the width of their pens (`"pen"`, the default) or all 1 px wide (`"thin"`);
   * backgrounds and solid fills stay. It holds for later scenes too and changes nothing but
   * the picture.
   */
  setLineWeight(lineWeight: ViewportLineWeight): void {
    if (lineWeight === this.#lineWeight) {
      return;
    }
    this.#lineWeight = lineWeight;
    this.#drawPlan();
  }

  /**
   * Draws the floor plan at the paper scale (Papiermaßstab) 1:`paperScale`, 1:100 at the
   * start: pen widths and the lengths of hatch patterns and Line Types bound to paper are
   * millimetres on paper at this scale, the same in the model at every zoom (#193). The zoom
   * never changes it. It holds for later scenes too and changes nothing but the picture.
   */
  setPaperScale(paperScale: number): void {
    if (paperScale === this.#paperScale) {
      return;
    }
    this.#paperScale = paperScale;
    this.#drawPlan();
  }

  /**
   * Draws the construction grid `grid` under everything else, `null`: none. It draws only
   * the visible area, anew whenever the view moves or zooms, and only lines at least a few
   * pixels apart: zoomed out, first the minor lines go, then the major ones. It holds for
   * later scenes too and changes nothing but the picture; a click never hits it.
   */
  setGrid(grid: ViewportGrid | null): void {
    const same =
      grid === null || this.#grid === null
        ? grid === this.#grid
        : grid.major === this.#grid.major &&
          grid.minor === this.#grid.minor &&
          grid.angle === this.#grid.angle;
    if (same) {
      return;
    }
    this.#grid = grid === null ? null : { major: grid.major, minor: grid.minor, angle: grid.angle };
    this.#drawGrid();
    this.#requestRender();
  }

  /**
   * Moves and zooms the view so that it shows the whole scene, in the middle. An empty
   * scene leaves the view as it is; before the element has a size, it waits for one.
   */
  showAll(): void {
    // The bodies of the components, without the width of the pens in the plan.
    const box = new Box3();
    for (const object of this.#objects.children) {
      for (const part of object.children) {
        if ((part.userData.role ?? "pick") === "pick") {
          box.expandByObject(part);
        }
      }
    }
    this.#showAllPending = false;
    if (box.isEmpty()) {
      return;
    }
    if (this.#width === 0 || this.#height === 0) {
      this.#showAllPending = true;
      return;
    }
    const size = box.getSize(new Vector3());
    const centre = box.getCenter(new Vector3());
    this.#centre = { x: centre.x, y: centre.y };
    this.#pixelsPerMetre = clampScale(
      SHOW_ALL_FILL * Math.min(this.#width / size.x, this.#height / size.y),
    );
    this.#updateCamera();
  }

  /** What the viewport shows, as plain data. */
  content(): ViewportContent {
    return {
      pixelsPerMetre: this.#pixelsPerMetre,
      objectIds: this.#objects.children.map((object) => object.name),
      underlayIds: this.#underlay.children.map((object) => object.name),
      preview: this.#preview.map((shape) =>
        shape.kind === "outlines"
          ? { ...shape, entityIds: this.#shownOf(shape.entityIds).map((object) => object.name) }
          : shape,
      ),
      highlightedIds: this.#objects.children
        .map((object) => object.name)
        .filter((id) => this.#highlighted.has(id)),
      proposed: this.#proposed.content(),
      referenceLines: this.#referenceLines(),
      plan: this.#planContent,
      grid: this.#gridContent,
      pointer: this.#pointerShape(),
    };
  }

  /**
   * Chooses the pointer drawn over the view (#198): a `crosshair` through the point or an
   * `arrow`; the system pointer is hidden over it. Holds for later scenes too.
   */
  setPointerStyle(style: ViewportPointerStyle): void {
    if (style !== this.#pointerStyle) {
      this.#pointerStyle = style;
      this.#showCursor();
    }
  }

  /**
   * Shows the Pipette or Spritze instead of the chosen pointer while a click would use it
   * (#199); `null`: the chosen pointer again. The hand of moving the view goes before.
   */
  setPointerTool(tool: ViewportPointerTool | null): void {
    if (tool !== this.#pointerTool) {
      this.#pointerTool = tool;
      this.#drawPointer();
    }
  }

  /**
   * Names the point the pointer sits on, e.g. the point a tool snapped to (#198); `null`:
   * the pointer itself.
   */
  setPointerSnap(point: ProjectPoint | null): void {
    const same =
      point === null || this.#pointerSnap === null
        ? point === this.#pointerSnap
        : point.x === this.#pointerSnap.x && point.y === this.#pointerSnap.y;
    if (!same) {
      this.#pointerSnap = point;
      this.#drawPointer();
    }
  }

  /** Stops listening, frees the resources of three.js and removes the canvas. */
  dispose(): void {
    live.delete(this.#host);
    this.#listening.abort();
    this.#resizeObserver?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#clearObjects();
    this.#fillMaterial.dispose();
    this.#outlineMaterial.dispose();
    this.#highlightFillMaterial.dispose();
    this.#highlightOutlineMaterial.dispose();
    this.#clearPreview();
    this.#previewMaterial.dispose();
    this.#areaMaterial.dispose();
    this.#guideMaterial.dispose();
    this.#dashedPreviewMaterial.dispose();
    this.#clearGrid();
    this.#gridMajorMaterial.dispose();
    this.#gridMinorMaterial.dispose();
    this.#clearUnderlay();
    this.#underlayFillMaterial.dispose();
    this.#underlayLineMaterial.dispose();
    this.#proposed.dispose();
    this.#clearReferenceLines();
    this.#handleMaterial.dispose();
    this.#pickMaterial.dispose();
    this.#highlightPickMaterial.dispose();
    this.#highlightLineMaterial.dispose();
    this.#renderer?.dispose();
    this.#canvas.remove();
    this.#pointerLayer.remove();
  }

  #listen(): void {
    const host = this.#host;
    const options = { signal: this.#listening.signal };
    host.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button === 0 && this.#spaceHeld) {
          // Moves the view; the click the browser sends on release is none.
          this.#swallowClick = true;
          this.#startPan(event);
          return;
        }
        if (event.button === 0) {
          this.#swallowClick = false;
          const start = this.#toProject(event);
          this.#press =
            start === null
              ? null
              : {
                  pointerId: event.pointerId,
                  x: event.clientX,
                  y: event.clientY,
                  start,
                  end: start,
                  dragging: false,
                };
        }
        if (event.button === 1) {
          event.preventDefault();
          this.#startPan(event);
        }
      },
      options,
    );
    // Without this, a middle click starts the browser's autoscroll on Windows.
    host.addEventListener(
      "mousedown",
      (event) => {
        if (event.button === 1) {
          event.preventDefault();
        }
      },
      options,
    );
    host.addEventListener(
      "pointermove",
      (event) => {
        this.#pointerOver = true;
        this.#pointerRaw = this.#toProject(event);
        this.#drawPointer();
        const pan = this.#pan;
        if (pan !== null && pan.pointerId === event.pointerId) {
          // The plan moves with the pointer.
          this.#centre = {
            x: this.#centre.x - (event.clientX - pan.x) / this.#pixelsPerMetre,
            y: this.#centre.y + (event.clientY - pan.y) / this.#pixelsPerMetre,
          };
          this.#pan = { ...pan, x: event.clientX, y: event.clientY };
          this.#updateCamera();
          return;
        }
        const point = this.#toProject(event);
        if (point !== null) {
          this.#options.onPointer?.({
            kind: "move",
            point,
            shift: event.shiftKey,
            alt: event.altKey,
            ctrl: event.ctrlKey,
            pixelsPerMetre: this.#pixelsPerMetre,
          });
          if (this.#options.onHover !== undefined) {
            this.#hover(this.#hitAt(event, point).entityIds);
          }
          this.#followPress(event, point);
        }
      },
      options,
    );
    const endPan = (event: PointerEvent) => {
      if (this.#pan?.pointerId === event.pointerId) {
        this.#pan = null;
        this.#showCursor();
      }
    };
    host.addEventListener(
      "pointerup",
      (event) => {
        endPan(event);
        this.#endPress(event, "end");
      },
      options,
    );
    host.addEventListener(
      "pointercancel",
      (event) => {
        endPan(event);
        this.#endPress(event, "cancel");
      },
      options,
    );
    host.addEventListener(
      "click",
      (event) => {
        if (this.#swallowClick) {
          this.#swallowClick = false;
          return;
        }
        const point = event.button === 0 ? this.#toProject(event) : null;
        if (point !== null) {
          const pointer: ViewportPointer = {
            kind: "click",
            point,
            shift: event.shiftKey,
            alt: event.altKey,
            ctrl: event.ctrlKey,
            pixelsPerMetre: this.#pixelsPerMetre,
          };
          this.#options.onPointer?.(pointer);
          const hit = this.#hitAt(event, point);
          this.#options.onPick?.(hit.entityId, pointer, hit.hotspots, hit.entityIds);
        }
      },
      options,
    );
    host.addEventListener(
      "contextmenu",
      (event) => {
        event.preventDefault();
        const point = this.#toProject(event);
        if (point !== null) {
          const hit = this.#hitAt(event, point);
          this.#options.onContextPick?.(
            hit.entityId,
            {
              kind: "click",
              point,
              shift: event.shiftKey,
              alt: event.altKey,
              ctrl: event.ctrlKey,
              pixelsPerMetre: this.#pixelsPerMetre,
            },
            hit.hotspots,
            hit.entityIds,
          );
        }
      },
      options,
    );
    host.addEventListener(
      "dblclick",
      (event) => {
        // With Space held a double click opens nothing: it belongs to moving the view.
        const point = event.button === 0 && !this.#spaceHeld ? this.#toProject(event) : null;
        if (point !== null) {
          this.#options.onDoublePick?.(this.#hitAt(event, point).entityId);
        }
      },
      options,
    );
    host.addEventListener(
      "pointerleave",
      () => {
        this.#pointerOver = false;
        this.#pointerRaw = null;
        this.#drawPointer();
        this.#hover([]);
      },
      options,
    );
    // Space, not typed into an input field or a dialog, makes the primary button move the
    // view; released anywhere, it no longer does (the focus may have gone into a field).
    const followSpace = (event: KeyboardEvent) => {
      if (event.key !== " ") {
        return;
      }
      const down = event.type === "keydown";
      if (down && leavesKeysAlone(event.target)) {
        return;
      }
      if (this.#pointerOver && (down || this.#spaceHeld)) {
        // Over the view Space is only the hand: it presses no focused button.
        event.preventDefault();
      }
      this.#spaceHeld = down;
      this.#showCursor();
    };
    window.addEventListener("keydown", followSpace, options);
    window.addEventListener("keyup", followSpace, options);
    // Alt and Strg change what a click does (#199): the tools hear it as a move of the pointer
    // that stays where it is, so that the pointer follows without a move of the mouse.
    const followModifiers = (event: KeyboardEvent) => {
      if ((event.key !== "Alt" && event.key !== "Control") || !this.#pointerOver) {
        return;
      }
      if (event.key === "Alt" && event.type === "keydown") {
        // Alt alone would put the focus on the menu of the window.
        event.preventDefault();
      }
      const point = this.#pointerRaw;
      if (point !== null && this.#pan === null) {
        this.#options.onPointer?.({
          kind: "move",
          point,
          shift: event.shiftKey,
          alt: event.altKey,
          ctrl: event.ctrlKey,
          pixelsPerMetre: this.#pixelsPerMetre,
        });
      }
    };
    window.addEventListener("keydown", followModifiers, options);
    window.addEventListener("keyup", followModifiers, options);
    window.addEventListener(
      "blur",
      () => {
        this.#spaceHeld = false;
        this.#showCursor();
      },
      options,
    );
    host.addEventListener(
      "wheel",
      (event) => {
        event.preventDefault();
        const pixels =
          event.deltaMode === WheelEvent.DOM_DELTA_LINE
            ? event.deltaY * WHEEL_LINE_PIXELS
            : event.deltaMode === WheelEvent.DOM_DELTA_PAGE
              ? event.deltaY * this.#height
              : event.deltaY;
        this.#zoomAt(event, Math.exp(-pixels * ZOOM_PER_WHEEL_PIXEL));
      },
      { ...options, passive: false },
    );
  }

  /** Starts moving the view with the pointer of `event`. */
  #startPan(event: PointerEvent): void {
    this.#showAllPending = false;
    this.#pan = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
    // Keeps the pointer while the view moves, also beyond the element.
    this.#host.setPointerCapture?.(event.pointerId);
    this.#showCursor();
  }

  /** The pointer: a closed hand while the view moves, an open one while Space is held. */
  #showCursor(): void {
    // The hand is the system's; otherwise the system pointer is hidden, the view draws its own.
    this.#canvas.style.cursor = this.#pan !== null ? "grabbing" : this.#spaceHeld ? "grab" : "none";
    this.#drawPointer();
  }

  /** The kind of pointer now: the hand while the view moves or Space is held. */
  #pointerKind(): ViewportPointerKind {
    return this.#pan !== null || this.#spaceHeld ? "pan" : (this.#pointerTool ?? this.#pointerStyle);
  }

  /** What the pointer shows now, `null` outside the view. */
  #pointerShape(): ViewportPointerShape | null {
    if (!this.#pointerOver) {
      return null;
    }
    return {
      kind: this.#pointerKind(),
      colour: POINTER_COLOUR,
      point: this.#pointerSnap ?? this.#pointerRaw,
    };
  }

  /** Draws the pointer on its layer anew: two lines across the view, or an arrow. */
  #drawPointer(): void {
    const layer = this.#pointerLayer;
    const shape = this.#pointerShape();
    layer.replaceChildren();
    if (shape === null || shape.point === null || shape.kind === "pan") {
      return;
    }
    const device = new Vector3(shape.point.x, shape.point.y, 0).project(this.#camera);
    const x = ((device.x + 1) / 2) * this.#width;
    const y = ((1 - device.y) / 2) * this.#height;
    if (shape.kind === "crosshair") {
      const horizontal = document.createElement("div");
      horizontal.className = "viewport-pointer-line";
      horizontal.style.cssText = `left:0;width:100%;top:${y}px;height:1px;background:${shape.colour}`;
      const vertical = document.createElement("div");
      vertical.className = "viewport-pointer-line";
      vertical.style.cssText = `top:0;height:100%;left:${x}px;width:1px;background:${shape.colour}`;
      layer.append(horizontal, vertical);
      return;
    }
    if (shape.kind === "eyedropper" || shape.kind === "syringe") {
      // The tip sits on the point, the body reaches up and to the right.
      const look = { left: x, top: y - 20, fill: "#ffffff", stroke: shape.colour, strokeWidth: 1.5 };
      layer.append(
        pointerSymbol(shape.kind, POINTER_TOOL_PATHS[shape.kind], { width: 20, height: 20 }, look),
      );
      return;
    }
    const look = { left: x, top: y, fill: shape.colour, stroke: "#ffffff", strokeWidth: 1 };
    layer.append(pointerSymbol("arrow", POINTER_ARROW_PATH, { width: 14, height: 20 }, look));
  }

  /**
   * Follows the press of the primary button to the pointer of `event` at `point`: once it
   * has moved more than {@link DRAG_PIXELS}, it is a drag, reported with every move.
   */
  #followPress(event: PointerEvent, point: ProjectPoint): void {
    const press = this.#press;
    if (press === null || press.pointerId !== event.pointerId) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      // Released where the viewport did not see it.
      this.#endPress(event, "end");
      return;
    }
    press.end = point;
    if (!press.dragging) {
      if (Math.hypot(event.clientX - press.x, event.clientY - press.y) <= DRAG_PIXELS) {
        return;
      }
      press.dragging = true;
      // Keeps the pointer while the rectangle grows, also beyond the element.
      this.#host.setPointerCapture?.(event.pointerId);
    }
    this.#options.onDrag?.({
      kind: "move",
      corners: [press.start, point],
      shift: event.shiftKey,
      entityIds: [],
      containedEntityIds: [],
    });
  }

  /**
   * Ends the press of the primary button by the pointer of `event`. A drag reports how it
   * ended, once released with the components its rectangle touches and those it contains;
   * the click the browser sends after the release is none.
   */
  #endPress(event: PointerEvent, kind: "end" | "cancel"): void {
    const press = this.#press;
    if (press === null || press.pointerId !== event.pointerId) {
      return;
    }
    this.#press = null;
    if (!press.dragging) {
      return;
    }
    this.#swallowClick = kind === "end";
    const corners = [press.start, this.#toProject(event) ?? press.end] as const;
    this.#options.onDrag?.({
      kind,
      corners,
      shift: event.shiftKey,
      entityIds: kind === "end" ? this.#touched(corners) : [],
      containedEntityIds: kind === "end" ? this.#contained(corners) : [],
    });
  }

  /** Zooms by `factor` (above 1: closer) so that the point under the pointer stays. */
  #zoomAt(event: MouseEvent, factor: number): void {
    const point = this.#toProject(event);
    if (point === null) {
      return;
    }
    this.#showAllPending = false;
    this.#pixelsPerMetre = clampScale(this.#pixelsPerMetre * factor);
    const { x, y } = this.#offset(event);
    this.#centre = {
      x: point.x - (x - this.#width / 2) / this.#pixelsPerMetre,
      y: point.y + (y - this.#height / 2) / this.#pixelsPerMetre,
    };
    this.#updateCamera();
  }

  /** Where the pointer of `event` is in the element, in px from its top left corner. */
  #offset(event: MouseEvent): { x: number; y: number } {
    const box = this.#host.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  /** The pointer of `event` as normalised device coordinates of the camera. */
  #deviceCoordinates(event: MouseEvent): Vector2 | null {
    if (this.#width === 0 || this.#height === 0) {
      return null;
    }
    const { x, y } = this.#offset(event);
    return new Vector2((x / this.#width) * 2 - 1, 1 - (y / this.#height) * 2);
  }

  /** The project point under the pointer of `event`, through the camera that draws. */
  #toProject(event: MouseEvent): ProjectPoint | null {
    const device = this.#deviceCoordinates(event);
    if (device === null) {
      return null;
    }
    const point = new Vector3(device.x, device.y, 0).unproject(this.#camera);
    return { x: point.x, y: point.y };
  }

  /**
   * What a click at `point` (from `event`) hits: the topmost component, or none, every
   * hotspot there: end points, reference lines and the bodies, a display mesh under the
   * pointer or else a long edge beside it, and all components there, see
   * {@link ViewportOptions.onPick}.
   */
  #hitAt(
    event: MouseEvent,
    point: ProjectPoint,
  ): { entityId: string | null; hotspots: ViewportHotspot[]; entityIds: string[] } {
    const meshes = this.#pick(event);
    const beside = this.#besideEdges(point);
    const bodies = meshes.length > 0 ? meshes : beside;
    const hotspots = [
      ...this.#endpoints(point),
      ...this.#referenceLinesAt(point),
      ...bodies.map((entityId): ViewportHotspot => ({ kind: "body", entityId })),
    ];
    return {
      entityId: bodies[0] ?? null,
      hotspots,
      entityIds: [
        ...new Set([...meshes, ...beside, ...hotspots.map((hotspot) => hotspot.entityId)]),
      ],
    };
  }

  /** Reports `entityIds` to {@link ViewportOptions.onHover} if they are other than before. */
  #hover(entityIds: readonly string[]): void {
    const before = this.#hovered;
    if (before.length === entityIds.length && before.every((id, i) => id === entityIds[i])) {
      return;
    }
    this.#hovered = entityIds;
    this.#options.onHover?.(entityIds);
  }

  /**
   * The IDs of the components under the pointer of `event`, looking down from the camera,
   * the topmost first.
   */
  #pick(event: MouseEvent): string[] {
    const device = this.#deviceCoordinates(event);
    if (device === null) {
      return [];
    }
    this.#raycaster.setFromCamera(device, this.#camera);
    const ids = this.#raycaster
      .intersectObjects(this.#fills, false)
      .map((hit) => hit.object.parent?.name)
      .filter((id) => id !== undefined);
    return [...new Set(ids)];
  }

  /**
   * The end points of the axes of the walls within {@link HOTSPOT_PIXELS} of `point` on the
   * screen, the nearest first.
   */
  #endpoints(point: ProjectPoint): ViewportHotspot[] {
    const radius = HOTSPOT_PIXELS / this.#pixelsPerMetre;
    const endpoints: [number, ViewportHotspot][] = [];
    for (const wall of this.#shownWalls()) {
      for (const end of WALL_ENDS) {
        const [x, y] = axisPoint(wall.axis, end);
        const distance = Math.hypot(point.x - x, point.y - y);
        if (distance <= radius) {
          endpoints.push([distance, { kind: "endpoint", entityId: wall.entityId, end }]);
        }
      }
    }
    return endpoints.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
  }

  /**
   * The reference lines of the walls within {@link REFERENCE_LINE_PIXELS} of `point` on the
   * screen, strictly between the ends of their axes, the nearest first, each with `point`
   * projected onto it.
   */
  #referenceLinesAt(point: ProjectPoint): ViewportHotspot[] {
    const strip = REFERENCE_LINE_PIXELS / this.#pixelsPerMetre;
    const lines: [number, ViewportHotspot][] = [];
    for (const wall of this.#shownWalls()) {
      const { along, across, length } = alongAndAcross(wall, point);
      if (along > 0 && along < length && Math.abs(across) <= strip) {
        const [x, y] = pointBeside(wall, along, 0);
        lines.push([
          Math.abs(across),
          { kind: "referenceLine", entityId: wall.entityId, point: { x, y } },
        ]);
      }
    }
    return lines.sort(([a], [b]) => a - b).map(([, hotspot]) => hotspot);
  }

  /**
   * The IDs of the walls with a long edge within {@link EDGE_PIXELS} of `point` on the
   * screen, outside their body and between the ends of their axis, the nearest first; the
   * side of a long edge that is the reference line is left out. For a click beside every
   * display mesh: the edge drawn belongs to the body.
   */
  #besideEdges(point: ProjectPoint): string[] {
    const strip = EDGE_PIXELS / this.#pixelsPerMetre;
    const walls: [number, string][] = [];
    for (const wall of this.#shownWalls()) {
      const { along, across, length } = alongAndAcross(wall, point);
      const [right, left] = facesAcrossAxis(wall);
      // How far outside the right and the left long face; the face it lies outside of.
      const [outsideRight, outsideLeft] = [right - across, across - left];
      const outside = Math.max(outsideRight, outsideLeft);
      const face = outsideRight > outsideLeft ? right : left;
      // A face at 0 is the reference line, which has its own strip.
      if (along >= 0 && along <= length && outside <= strip && face !== 0) {
        walls.push([outside, wall.entityId]);
      }
    }
    return walls.sort(([a], [b]) => a - b).map(([, entityId]) => entityId);
  }

  /** The walls of the scene that have a display mesh; one without shows nothing to hit. */
  #shownWalls(): ViewportWall[] {
    const shown = new Set(this.#objects.children.map((object) => object.name));
    return this.#walls.filter((wall) => shown.has(wall.entityId));
  }

  /**
   * The IDs of the components whose display mesh the rectangle `corners` touches in the
   * plan, in the order of the scene: a triangle of the mesh, seen from above, overlaps it
   * or meets its edge.
   */
  #touched(corners: readonly [ProjectPoint, ProjectPoint]): string[] {
    const column = columnOver(corners);
    return this.#objects.children
      .filter((object) => pickMeshes(object).some((mesh) => meets(mesh.geometry, column)))
      .map((object) => object.name);
  }

  /**
   * The IDs of the components whose display mesh the rectangle `corners` contains completely
   * in the plan, in the order of the scene: seen from above, every corner of the mesh lies in
   * it or on its edge.
   */
  #contained(corners: readonly [ProjectPoint, ProjectPoint]): string[] {
    const column = columnOver(corners);
    return this.#objects.children
      .filter((object) => {
        const meshes = pickMeshes(object);
        return meshes.length > 0 && meshes.every((mesh) => liesIn(mesh.geometry, column));
      })
      .map((object) => object.name);
  }

  #resize(): void {
    const width = this.#host.clientWidth;
    const height = this.#host.clientHeight;
    if (width === this.#width && height === this.#height) {
      return;
    }
    this.#width = width;
    this.#height = height;
    this.#renderer?.setSize(width, height, false);
    if (this.#showAllPending) {
      this.showAll();
    } else {
      this.#updateCamera();
    }
  }

  /** Points the camera at what the view shows: straight down, x right, y up. */
  #updateCamera(): void {
    const camera = this.#camera;
    // The dashes are measured along the line in metres: so many px at this zoom.
    this.#dashedPreviewMaterial.dashSize = DASH_PIXELS / this.#pixelsPerMetre;
    this.#dashedPreviewMaterial.gapSize = GAP_PIXELS / this.#pixelsPerMetre;
    const halfWidth = this.#width / 2 / this.#pixelsPerMetre;
    const halfHeight = this.#height / 2 / this.#pixelsPerMetre;
    camera.left = -halfWidth;
    camera.right = halfWidth;
    camera.top = halfHeight;
    camera.bottom = -halfHeight;
    camera.near = 1;
    camera.far = 2 * CAMERA_HEIGHT;
    camera.position.set(this.#centre.x, this.#centre.y, CAMERA_HEIGHT);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    // The grid covers the visible area only, so it follows every move.
    this.#drawGrid();
    if (this.#plan !== null && this.#planScale !== this.#pixelsPerMetre) {
      this.#drawPlan();
    } else if (this.#preview.some((shape) => SCREEN_BOUND_PREVIEW.has(shape.kind))) {
      this.#drawPreview();
    }
    this.#drawPointer();
    this.#reportScale();
    this.#requestRender();
  }

  /** Reports the scale to {@link ViewportOptions.onScale} if it changed since last time. */
  #reportScale(): void {
    if (this.#reportedScale !== this.#pixelsPerMetre) {
      this.#reportedScale = this.#pixelsPerMetre;
      this.#options.onScale?.(this.#pixelsPerMetre);
    }
  }

  /** Draws once at the next frame, if there is a renderer. */
  #requestRender(): void {
    const renderer = this.#renderer;
    if (renderer === null || this.#frame !== 0) {
      return;
    }
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      renderer.render(this.#scene, this.#camera);
    });
  }

  /** Gives every component the materials for highlighted or not. */
  #applyHighlight(): void {
    for (const object of this.#objects.children) {
      const highlighted = this.#highlighted.has(object.name);
      for (const part of object.children) {
        const role: PlanRole | undefined = part.userData.role;
        if (role === "pick" && part instanceof Mesh) {
          part.material = highlighted ? this.#highlightPickMaterial : this.#pickMaterial;
        } else if (role === "line" && part instanceof Mesh) {
          part.material = highlighted ? this.#highlightLineMaterial : part.userData.material;
        } else if (role !== undefined) {
          // Fills and hatch lines keep their pens.
        } else if (part instanceof Mesh) {
          part.material = highlighted ? this.#highlightFillMaterial : this.#fillMaterial;
        } else if (part instanceof LineSegments) {
          part.material = highlighted ? this.#highlightOutlineMaterial : this.#outlineMaterial;
        }
      }
    }
  }

  #clearObjects(): void {
    for (const object of this.#objects.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
          if (part.userData.material?.userData.owned === true) {
            part.userData.material.dispose();
          }
        }
      }
    }
    this.#objects.clear();
    this.#fills = [];
  }

  /**
   * Draws the floor plan of the scene at the current zoom, instead of the objects before:
   * per component the fills and hatch lines of its cut polygons, its outlines in their pens
   * (its lines instead where the scene has `lines`, dashed in their Line Types) and, under
   * each outline, the area a click hits. Pens and lengths bound to paper hold at the paper
   * scale (#193); only the smallest line width (1 px, and every line with thin lines)
   * depends on the zoom, so it draws again when the zoom changes.
   */
  #drawPlan(): void {
    const plan = this.#plan;
    if (plan === null) {
      return;
    }
    this.#clearObjects();
    const pixelsPerMetre = this.#pixelsPerMetre;
    const paperScale = this.#paperScale;
    this.#planScale = pixelsPerMetre;
    const pens = new Map(plan.pens.map((pen) => [pen.number, pen]));
    const patterns = new Map(plan.hatchPatterns.map((pattern) => [pattern.id, pattern]));
    const lineTypes = new Map(plan.lineTypes.map((lineType) => [lineType.id, lineType]));
    const colourOf = (pen: number) => pens.get(pen)?.color ?? this.#penFallbackColour;
    // One width for every line: that of its pen, with thin lines 1 px.
    const widthOf = (pen: number) =>
      this.#lineWeight === "thin"
        ? 1 / pixelsPerMetre
        : penWidth(pens.get(pen)?.width ?? 0, paperScale, pixelsPerMetre);
    const byId = new Map<string, Group>();
    const objectOf = (entityId: string): Group => {
      let object = byId.get(entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        byId.set(entityId, object);
        this.#objects.add(object);
      }
      return object;
    };

    const areas: ViewportPlanArea[] = [];
    for (const polygon of plan.cutPolygons) {
      const pattern = patterns.get(polygon.hatchPatternId);
      if (pattern === undefined) {
        continue;
      }
      const object = objectOf(polygon.entityId);
      const background = polygon.backgroundPen === null ? null : colourOf(polygon.backgroundPen);
      if (background !== null) {
        object.add(
          planPart(new Mesh(shapeOf(polygon.points), planMaterial(background, 1)), "fill", 0),
        );
      }
      const foreground = colourOf(polygon.foregroundPen);
      const opacity = pattern.opacity / 100;
      const spacings: number[] = [];
      const segments: PlanSegment[] = [];
      if (pattern.kind === "solid") {
        object.add(
          planPart(
            new Mesh(shapeOf(polygon.points), planMaterial(foreground, opacity)),
            "fill",
            0.25,
          ),
        );
      } else {
        for (const family of pattern.lines) {
          const spacing = hatchLength(family.spacing, pattern.scale, paperScale);
          spacings.push(spacing);
          // Always true, also with lines closer than a pixel (#182).
          const offset = hatchLength(family.offset, pattern.scale, paperScale);
          segments.push(
            ...hatchSegments(
              polygon.points,
              family.angle,
              spacing,
              offset,
              polygon.hatchOrientation,
            ),
          );
        }
        if (segments.length > 0) {
          const stroke = strokeOf(segments, widthOf(polygon.foregroundPen));
          object.add(planPart(new Mesh(stroke, planMaterial(foreground, opacity)), "fill", 0.25));
        }
      }
      areas.push({
        entityId: polygon.entityId,
        hatchPatternId: pattern.id,
        background,
        foreground,
        opacity,
        spacings,
        segments: segments.length,
        width: pattern.kind === "solid" ? null : widthOf(polygon.foregroundPen),
        hatchLines: segments,
      });
    }

    const lines: ViewportPlanLine[] = [];
    // A line of a component, its pieces `segments` drawn in the pen `pen`, dashed in the
    // Line Type `lineType` if it has one in the scene.
    const drawLine = (
      entityId: string,
      segments: readonly PlanSegment[],
      pen: number,
      kind: ViewportPlanLine["kind"],
      lineType: string | null = null,
    ) => {
      const color = colourOf(pen);
      const width = widthOf(pen);
      const type = lineType === null ? undefined : lineTypes.get(lineType);
      const dashes =
        type?.kind === "dashed"
          ? type.dashes.map(({ dash, gap }) => ({
              dash: dashLength(dash, type.scale, paperScale),
              gap: dashLength(gap, type.scale, paperScale),
            }))
          : undefined;
      const pieces =
        dashes === undefined
          ? segments
          : dashSegments(segments, dashes.flatMap(({ dash, gap }) => [dash, gap]));
      const stroke = strokeOf(pieces, width);
      objectOf(entityId).add(planPart(new Mesh(stroke, planMaterial(color, 1)), "line", 0.75));
      lines.push(
        dashes === undefined
          ? { entityId, kind, color, width }
          : { entityId, kind, color, width, dashes, pieces: pieces.length },
      );
    };
    for (const outline of plan.outlines) {
      const object = objectOf(outline.entityId);
      const pick = planPart(new Mesh(shapeOf(outline.points), this.#pickMaterial), "pick", 0.5);
      this.#fills.push(pick);
      // The outline as thin lines, not drawn: what the preview moves.
      const hairline = new LineSegments(
        new BufferGeometry().setFromPoints(
          edges(outline.points).flatMap((segment) => segment.map(([x, y]) => new Vector3(x, y, 0))),
        ),
        this.#outlineMaterial,
      );
      hairline.visible = false;
      object.add(pick, planPart(hairline, "outline", 0.75));
      if (plan.lines === null) {
        drawLine(outline.entityId, edges(outline.points), outline.pen, outline.kind);
      }
    }
    for (const line of plan.lines ?? []) {
      drawLine(
        line.entityId,
        polylineSegments(line.points),
        line.pen,
        line.kind,
        line.lineType ?? null,
      );
    }
    this.#planContent = { areas, lines };

    this.#applyHighlight();
    this.#drawReferenceLines();
    // Outlines in the preview follow the new objects.
    this.#drawPreview();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /**
   * Draws the lines of {@link setGrid} across the visible area at the current zoom, instead
   * of those before, under everything else (render order −1).
   */
  #drawGrid(): void {
    this.#clearGrid();
    const grid = this.#grid;
    if (grid === null) {
      this.#gridContent = null;
      return;
    }
    const halfWidth = this.#width / 2 / this.#pixelsPerMetre;
    const halfHeight = this.#height / 2 / this.#pixelsPerMetre;
    const { x, y } = this.#centre;
    const area: PlanSegment[0][] =
      halfWidth > 0 && halfHeight > 0
        ? [
            [x - halfWidth, y - halfHeight],
            [x + halfWidth, y - halfHeight],
            [x + halfWidth, y + halfHeight],
            [x - halfWidth, y + halfHeight],
          ]
        : [];
    const { major, minor } = gridSegments(grid, area, this.#pixelsPerMetre);
    const draw = (segments: readonly PlanSegment[], material: LineBasicMaterial, order: number) => {
      if (segments.length === 0) {
        return;
      }
      const lines = new LineSegments(
        new BufferGeometry().setFromPoints(
          segments.flatMap((segment) => segment.map(([px, py]) => new Vector3(px, py, 0))),
        ),
        material,
      );
      lines.renderOrder = order;
      this.#gridShapes.add(lines);
    };
    draw(minor, this.#gridMinorMaterial, -2);
    draw(major, this.#gridMajorMaterial, -1);
    this.#gridShapes.updateMatrixWorld();
    const lineOf = ([[startX, startY], [endX, endY]]: PlanSegment): ViewportGridLine => [
      { x: startX, y: startY },
      { x: endX, y: endY },
    ];
    this.#gridContent = { major: major.map(lineOf), minor: minor.map(lineOf) };
  }

  #clearUnderlay(): void {
    for (const object of this.#underlay.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
        }
      }
    }
    this.#underlay.clear();
  }

  #clearGrid(): void {
    for (const lines of this.#gridShapes.children) {
      if (lines instanceof LineSegments) {
        lines.geometry.dispose();
      }
    }
    this.#gridShapes.clear();
  }

  /** Draws the shapes of {@link setPreview} with the components of the scene. */
  #drawPreview(): void {
    this.#clearPreview();
    for (const shape of this.#preview) {
      if (shape.kind === "outlines") {
        // The outlines of the components themselves, turned and moved; they keep their
        // geometry. Turned about the origin by the angle, the group moves the centre back.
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
        for (const object of this.#shownOf(shape.entityIds)) {
          for (const part of object.children) {
            if (part instanceof LineSegments) {
              outlines.add(overScene(new LineSegments(part.geometry, this.#previewMaterial)));
            }
          }
        }
        this.#previewShapes.add(outlines);
        continue;
      }
      if (shape.kind === "snapMarker") {
        this.#drawSnapMarker(shape);
        continue;
      }
      if (shape.kind === "guideLine") {
        this.#drawGuideLine(shape);
        continue;
      }
      if (shape.kind === "userOrigin") {
        this.#drawUserOrigin(shape);
        continue;
      }
      if (shape.kind === "dimension") {
        this.#drawDimension(shape);
        continue;
      }
      if (shape.kind === "area") {
        if (shape.points.length >= 3) {
          const area = new Mesh(
            shapeOf(shape.points.map(({ x, y }) => [x, y] as const)),
            this.#areaMaterial,
          );
          area.frustumCulled = false;
          // Under the lines of the preview.
          area.renderOrder = 1;
          this.#previewShapes.add(area);
        }
        continue;
      }
      if (shape.kind === "label") {
        // Right of and above the point, clear of the hint text of a snap marker below it.
        this.#addLabel(
          "viewport-pointer-label",
          shape.text,
          shape.point,
          LABEL_OFFSET_PIXELS,
          -LABEL_OFFSET_PIXELS - 16,
        );
        continue;
      }
      if (shape.kind === "copySign") {
        // Left of and above the point, clear of the label at the pointer right of it.
        this.#addLabel(
          "viewport-copy-sign",
          shape.several ? "++" : "+",
          shape.point,
          -LABEL_OFFSET_PIXELS - 16,
          -LABEL_OFFSET_PIXELS - 16,
        );
        continue;
      }
      const geometry = new BufferGeometry().setFromPoints(
        previewPoints(shape).map((point) => new Vector3(point.x, point.y, 0)),
      );
      if ((shape.kind === "rectangle" || shape.kind === "polygon") && shape.dashed === true) {
        const line = new Line(geometry, this.#dashedPreviewMaterial);
        line.computeLineDistances();
        this.#previewShapes.add(overScene(line));
        continue;
      }
      this.#previewShapes.add(overScene(new Line(geometry, this.#previewMaterial)));
    }
  }

  /**
   * Draws the snap marker `marker` at the current zoom: its symbol of
   * {@link SNAP_MARKER_PIXELS} on the screen around its point, and its hint text beside it.
   */
  #drawSnapMarker(marker: PreviewSnapMarker): void {
    const half = SNAP_MARKER_PIXELS / 2 / this.#pixelsPerMetre;
    const { x, y } = marker.point;
    const segments = snapSymbol(marker.snap).map(([[startX, startY], [endX, endY]]) => [
      new Vector3(x + startX * half, y + startY * half, 0),
      new Vector3(x + endX * half, y + endY * half, 0),
    ]);
    const geometry = new BufferGeometry().setFromPoints(segments.flat());
    this.#previewShapes.add(overScene(new LineSegments(geometry, this.#previewMaterial)));

    // Right of and below the symbol.
    this.#addLabel(
      "viewport-snap-label",
      marker.text,
      marker.point,
      LABEL_OFFSET_PIXELS,
      LABEL_OFFSET_PIXELS,
    );
  }

  /**
   * Draws the user origin `origin` at the current zoom: its arrows along +x and +y,
   * {@link USER_ORIGIN_PIXELS} long on the screen.
   */
  #drawUserOrigin(origin: PreviewUserOrigin): void {
    const length = USER_ORIGIN_PIXELS / this.#pixelsPerMetre;
    const { x, y } = origin.point;
    const segments = USER_ORIGIN_SYMBOL.map(([[startX, startY], [endX, endY]]) => [
      new Vector3(x + startX * length, y + startY * length, 0),
      new Vector3(x + endX * length, y + endY * length, 0),
    ]);
    const geometry = new BufferGeometry().setFromPoints(segments.flat());
    this.#previewShapes.add(overScene(new LineSegments(geometry, this.#previewMaterial)));
  }

  /**
   * Draws the guide line `guide` at the current zoom: through its point along its direction
   * past every edge of the view, and its hint text beside its point.
   */
  #drawGuideLine(guide: PreviewGuideLine): void {
    const { point, direction } = guide;
    // Farther from the point than any corner of the view.
    const reach =
      Math.hypot(this.#width, this.#height) / this.#pixelsPerMetre +
      Math.hypot(point.x - this.#centre.x, point.y - this.#centre.y);
    const geometry = new BufferGeometry().setFromPoints([
      new Vector3(point.x - direction.x * reach, point.y - direction.y * reach, 0),
      new Vector3(point.x + direction.x * reach, point.y + direction.y * reach, 0),
    ]);
    this.#previewShapes.add(overScene(new Line(geometry, this.#guideMaterial)));
    this.#addLabel(
      "viewport-snap-label",
      guide.text,
      point,
      LABEL_OFFSET_PIXELS,
      LABEL_OFFSET_PIXELS,
    );
  }

  /**
   * Puts the text `text` as an element of the class `className` over the canvas, its top
   * left corner `left` and `top` px on the screen from `point`.
   */
  #addLabel(className: string, text: string, point: ProjectPoint, left: number, top: number): void {
    const label = document.createElement("div");
    label.className = className;
    label.textContent = text;
    // In px from the top left corner of the element.
    const { x, y } = point;
    label.style.left = `${this.#width / 2 + (x - this.#centre.x) * this.#pixelsPerMetre + left}px`;
    label.style.top = `${this.#height / 2 - (y - this.#centre.y) * this.#pixelsPerMetre + top}px`;
    this.#host.append(label);
    this.#labels.push(label);
  }

  /**
   * Draws the dimension line `dimension` at the current zoom: the line, a tick of
   * {@link DIMENSION_TICK_PIXELS} on the screen across each end at 45°, as on a drawing,
   * and its text centred over its middle.
   */
  #drawDimension(dimension: PreviewDimension): void {
    const { start, end } = dimension;
    const length = Math.hypot(end.x - start.x, end.y - start.y);
    // The direction of the line; any for a line of no length.
    const [alongX, alongY] =
      length === 0 ? [1, 0] : [(end.x - start.x) / length, (end.y - start.y) / length];
    // Half a tick, the direction turned by 45°.
    const half = DIMENSION_TICK_PIXELS / 2 / this.#pixelsPerMetre;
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
    this.#previewShapes.add(overScene(new LineSegments(geometry, this.#previewMaterial)));

    // At the middle of the line.
    this.#addLabel(
      "viewport-dimension-label",
      dimension.reference === undefined
        ? dimension.text
        : `${dimension.reference} · ${dimension.text}`,
      { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 },
      0,
      0,
    );
  }

  /** The reference lines of the highlighted walls that have a display mesh. */
  #referenceLines(): ViewportReferenceLine[] {
    return this.#shownWalls()
      .filter((wall) => this.#highlighted.has(wall.entityId))
      .map((wall): ViewportReferenceLine => {
        const [start, end] = wall.axis.map(([x, y]) => ({ x, y }));
        return axisArc(wall) === null
          ? { entityId: wall.entityId, ends: [start, end] }
          : { entityId: wall.entityId, ends: [start, end], points: referenceLinePoints(wall) };
      });
  }

  /** Draws the reference lines of the highlighted walls, with their handles, over the scene. */
  #drawReferenceLines(): void {
    this.#clearReferenceLines();
    for (const { ends, points } of this.#referenceLines()) {
      const toVectors = (line: readonly ProjectPoint[]) =>
        line.map((point) => new Vector3(point.x, point.y, 0));
      const handles = new BufferGeometry().setFromPoints(toVectors(ends));
      // On an arc the line runs through its points; the handles stay at the ends.
      const line =
        points === undefined ? handles : new BufferGeometry().setFromPoints(toVectors(points));
      this.#referenceShapes.add(
        overScene(new Line(line, this.#previewMaterial)),
        overScene(new Points(handles, this.#handleMaterial)),
      );
    }
  }

  #clearReferenceLines(): void {
    // Line and handles share their geometry, but on an arc; disposing twice does no harm.
    for (const shape of this.#referenceShapes.children) {
      if (shape instanceof Line || shape instanceof Points) {
        shape.geometry.dispose();
      }
    }
    this.#referenceShapes.clear();
  }

  /** The objects of the shown components among `ids`, in the order of the scene. */
  #shownOf(ids: readonly string[]): Object3D[] {
    return this.#objects.children.filter((object) => ids.includes(object.name));
  }

  /** Removes the preview; the geometry of moved outlines belongs to the scene. */
  #clearPreview(): void {
    for (const shape of this.#previewShapes.children) {
      if (shape instanceof Line || shape instanceof Mesh) {
        shape.geometry.dispose();
      }
    }
    this.#previewShapes.clear();
    for (const label of this.#labels) {
      label.remove();
    }
    this.#labels = [];
  }
}

/**
 * What a part of a component in the floor plan is: a fill or the hatch lines of a cut area
 * (`"fill"`), the area a click hits (`"pick"`), an outline in its pen (`"line"`) or the
 * outline as thin lines, not drawn, which the preview moves (`"outline"`).
 */
type PlanRole = "fill" | "pick" | "line" | "outline";

/** `part` as a part of the floor plan in the role `role`, drawn in the order `order`. */
function planPart<T extends Mesh | LineSegments>(part: T, role: PlanRole, order: number): T {
  part.userData.role = role;
  // The material when not highlighted.
  part.userData.material = part.material;
  part.renderOrder = order;
  return part;
}

/**
 * A material of the floor plan in `colour` with `opacity` (0 to 1). All parts lie in one
 * plane, so they are drawn without the depth test in the order of their parts.
 */
function planMaterial(colour: string, opacity: number): MeshBasicMaterial {
  const material = new MeshBasicMaterial({
    color: new Color(colour),
    opacity,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    side: DoubleSide,
  });
  // Belongs to its part and goes with it.
  material.userData.owned = true;
  return material;
}

/** The filled polygon through `points` in the plane z = 0. */
function shapeOf(points: readonly (readonly [number, number])[]): ShapeGeometry {
  return new ShapeGeometry(new Shape(points.map(([x, y]) => new Vector2(x, y))));
}

/**
 * The pieces `segments` drawn `width` wide in the plane z = 0: a rectangle per piece,
 * lengthened by half the width at both ends, so that the pieces of an outline meet at its
 * corners.
 */
function strokeOf(segments: readonly PlanSegment[], width: number): BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  const half = width / 2;
  for (const [[startX, startY], [endX, endY]] of segments) {
    const length = Math.hypot(endX - startX, endY - startY);
    if (length === 0) {
      continue;
    }
    const [alongX, alongY] = [((endX - startX) / length) * half, ((endY - startY) / length) * half];
    const [acrossX, acrossY] = [-alongY, alongX];
    const first = positions.length / 3;
    positions.push(
      startX - alongX - acrossX,
      startY - alongY - acrossY,
      0,
      endX + alongX - acrossX,
      endY + alongY - acrossY,
      0,
      endX + alongX + acrossX,
      endY + alongY + acrossY,
      0,
      startX - alongX + acrossX,
      startY - alongY + acrossY,
      0,
    );
    indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  return geometry;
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

/** `shape` drawn over the scene, wherever it lies, like the preview. */
function overScene<T extends Line | Points>(shape: T): T {
  shape.frustumCulled = false;
  shape.renderOrder = 2;
  return shape;
}

/**
 * The corners of a circle around (`x`, `y`) with `radius`, as a polygon of twelve corners
 * for a symbol of a snap marker.
 */
function circleCorners(x: number, y: number, radius: number): [number, number][] {
  return Array.from({ length: 12 }, (_, index): [number, number] => {
    const angle = (index * Math.PI) / 6;
    return [x + radius * Math.cos(angle), y + radius * Math.sin(angle)];
  });
}

/**
 * The symbol of a snap marker of the kind `snap`, as line pieces around its point, from −1
 * to 1 for half its size: a square on a wall end, a triangle on a middle, a circle with a
 * small cross on a centre, a diamond on an intersection, the sign ⊥ on the foot of a
 * perpendicular, a circle resting on a bar on a tangent point, a cross on a reference line,
 * two parallel bars on an edge, an upright
 * cross in a square on the user origin, a bar across a line through the point for a division
 * point, a bar with a short arrow tip for a point at a distance, a small upright cross on a
 * grid crossing, a short bar with a tick on a grid line, an upright cross in an octagon on
 * the crossing of two track lines, a short dash on a track line (whose guide line shows it).
 */
function snapSymbol(snap: SnapKind): PlanSegment[] {
  switch (snap) {
    case "endpoint":
      return edges([
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1],
      ]);
    case "midpoint":
      return edges([
        [-1, -1],
        [1, -1],
        [0, 1],
      ]);
    case "center":
      return [
        ...edges(circleCorners(0, 0, 1)),
        [
          [-0.4, 0],
          [0.4, 0],
        ],
        [
          [0, -0.4],
          [0, 0.4],
        ],
      ];
    case "intersection":
      return edges([
        [0, -1],
        [1, 0],
        [0, 1],
        [-1, 0],
      ]);
    case "perpendicular":
      return [
        [
          [-1, -1],
          [1, -1],
        ],
        [
          [0, -1],
          [0, 1],
        ],
      ];
    case "tangent":
      return [
        ...edges(circleCorners(0, 0.5, 0.5)),
        [
          [-1, 0],
          [1, 0],
        ],
      ];
    case "referenceLine":
      return [
        [
          [-1, -1],
          [1, 1],
        ],
        [
          [-1, 1],
          [1, -1],
        ],
      ];
    case "edge":
      return [
        [
          [-1, -0.5],
          [1, -0.5],
        ],
        [
          [-1, 0.5],
          [1, 0.5],
        ],
      ];
    case "userOrigin":
      return [
        ...edges([
          [-1, -1],
          [1, -1],
          [1, 1],
          [-1, 1],
        ]),
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [0, -1],
          [0, 1],
        ],
      ];
    case "division":
      return [
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [0, -1],
          [0, 1],
        ],
        [
          [-0.5, -1],
          [0.5, -1],
        ],
        [
          [-0.5, 1],
          [0.5, 1],
        ],
      ];
    case "distance":
      return [
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [1, -1],
          [1, 1],
        ],
        [
          [1, 0],
          [0.4, 0.5],
        ],
        [
          [1, 0],
          [0.4, -0.5],
        ],
      ];
    case "guideCrossing":
      return [
        ...edges([
          [-0.5, -1],
          [0.5, -1],
          [1, -0.5],
          [1, 0.5],
          [0.5, 1],
          [-0.5, 1],
          [-1, 0.5],
          [-1, -0.5],
        ]),
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [0, -1],
          [0, 1],
        ],
      ];
    case "guideLine":
      return [
        [
          [-0.5, 0],
          [0.5, 0],
        ],
      ];
    case "gridPoint":
      return [
        [
          [-0.6, 0],
          [0.6, 0],
        ],
        [
          [0, -0.6],
          [0, 0.6],
        ],
      ];
    case "gridLine":
      return [
        [
          [-1, 0],
          [1, 0],
        ],
        [
          [0, -0.5],
          [0, 0.5],
        ],
      ];
  }
}

/**
 * The symbol of the user origin, as line pieces from its point, 1 for the length of an
 * arrow: an arrow along +x and one along +y, each with a head.
 */
const USER_ORIGIN_SYMBOL: readonly PlanSegment[] = [
  [
    [0, 0],
    [1, 0],
  ],
  [
    [1, 0],
    [0.75, 0.15],
  ],
  [
    [1, 0],
    [0.75, -0.15],
  ],
  [
    [0, 0],
    [0, 1],
  ],
  [
    [0, 1],
    [0.15, 0.75],
  ],
  [
    [0, 1],
    [-0.15, 0.75],
  ],
];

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

/** The renderer `choice` asks for; without a choice WebGL 2 where the browser has it. */
export function createRenderer(
  canvas: HTMLCanvasElement,
  choice: ViewportOptions["renderer"],
): WebGLRenderer | null {
  const renderer = choice ?? (typeof WebGL2RenderingContext === "undefined" ? "none" : "webgl");
  if (renderer === "none") {
    return null;
  }
  try {
    const webgl = new WebGLRenderer({ canvas, antialias: true });
    webgl.setPixelRatio(window.devicePixelRatio);
    return webgl;
  } catch (error) {
    // Without a picture the viewport still reports clicks and the pointer.
    console.error("The viewport cannot draw: WebGL 2 is not available.", error);
    return null;
  }
}

/** Whether a triangle of `geometry`, whose triangles its index lists, meets `box`. */
/** Seen from above, the rectangle `corners` as a column through everything the camera sees. */
function columnOver(corners: readonly [ProjectPoint, ProjectPoint]): Box3 {
  const [a, b] = corners;
  return new Box3(
    new Vector3(Math.min(a.x, b.x), Math.min(a.y, b.y), -CAMERA_HEIGHT),
    new Vector3(Math.max(a.x, b.x), Math.max(a.y, b.y), CAMERA_HEIGHT),
  );
}

/** The meshes of the component `object` that a click or a rectangle can hit. */
function pickMeshes(object: Object3D): Mesh[] {
  return object.children.filter(
    (part): part is Mesh => part instanceof Mesh && (part.userData.role ?? "pick") === "pick",
  );
}

/** Whether every corner of `geometry` lies in `box` or on its edge. */
function liesIn(geometry: BufferGeometry, box: Box3): boolean {
  const position = geometry.getAttribute("position");
  const corner = new Vector3();
  for (let i = 0; i < position.count; i += 1) {
    if (!box.containsPoint(corner.fromBufferAttribute(position, i))) {
      return false;
    }
  }
  return true;
}

function meets(geometry: BufferGeometry, box: Box3): boolean {
  const position = geometry.getAttribute("position");
  const index = geometry.getIndex();
  if (index === null) {
    return false;
  }
  const triangle = new Triangle();
  for (let i = 0; i + 2 < index.count; i += 3) {
    const [a, b, c] = [index.getX(i), index.getX(i + 1), index.getX(i + 2)];
    if (box.intersectsTriangle(triangle.setFromAttributeAndIndices(position, a, b, c))) {
      return true;
    }
  }
  return false;
}

function clampScale(pixelsPerMetre: number): number {
  return Math.min(MAX_PIXELS_PER_METRE, Math.max(MIN_PIXELS_PER_METRE, pixelsPerMetre));
}

/** The outline of the arrow pointer, its tip at (0, 0) of a 14 × 20 box. */
const POINTER_ARROW_PATH = "M0 0 L0 16 L4 12 L7 19 L9.5 18 L6.5 11 L12 11 Z";

/** The outlines of the Pipette and the Spritze, their tip at (1, 19) of a 20 × 20 box. */
const POINTER_TOOL_PATHS: Readonly<Record<ViewportPointerTool, string>> = {
  eyedropper: "M1 19 L3 13 L12 4 L16 8 L7 17 Z M12 4 L15 1 L19 5 L16 8",
  syringe: "M1 19 L6 14 M5 10 L10 15 M7 8 L14 15 L17 12 L10 5 Z M12 3 L17 8",
};

/**
 * A symbol of the pointer layer: an SVG `size` px with the class `viewport-pointer-{kind}`
 * and the one path `d`, its top left corner at (`left`, `top`) px of the layer.
 */
function pointerSymbol(
  kind: "arrow" | ViewportPointerTool,
  d: string,
  size: { width: number; height: number },
  look: { left: number; top: number; fill: string; stroke: string; strokeWidth: number },
): SVGSVGElement {
  const svg = "http://www.w3.org/2000/svg";
  const symbol = document.createElementNS(svg, "svg");
  symbol.setAttribute("class", `viewport-pointer-${kind}`);
  symbol.setAttribute("width", String(size.width));
  symbol.setAttribute("height", String(size.height));
  symbol.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
  symbol.style.left = `${look.left}px`;
  symbol.style.top = `${look.top}px`;
  const path = document.createElementNS(svg, "path");
  path.setAttribute("d", d);
  path.setAttribute("fill", look.fill);
  path.setAttribute("stroke", look.stroke);
  path.setAttribute("stroke-width", String(look.strokeWidth));
  symbol.append(path);
  return symbol;
}
