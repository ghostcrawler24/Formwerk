/**
 * The types of the floor plan ({@link Viewport}): what it shows, what it reports and what it
 * gives tests, as plain data. The index of the viewport passes them all on, so a new type
 * here needs no change there.
 */

import type { StairShape } from "../plan/StairLayout";
import type { PlanWall, WallEnd } from "../plan/WallPlan";
import type { HatchOrientation, PlanGrid } from "./PlanGeometry";
import type { ViewportComparisonContent } from "./Comparison";
import type { ViewportDrawnMark } from "./Marks";
import type { ViewportProposedComponent } from "./Proposed";
import type { SnapKind } from "./SnapSymbols";

/** A point in project coordinates, in metres. In the floor plan x points right, y up. */
export interface ProjectPoint {
  readonly x: number;
  readonly y: number;
}

/**
 * The display mesh of one component, as the backend sends it (#623): the ID of the component
 * and the Mesh Key that names its geometry, which {@link ViewportOptions.geometryOf} gives. A
 * `SceneMesh` of `BackendClient` is one.
 */
export interface ViewportMesh {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** The Mesh Key: the same key is the same geometry. */
  readonly meshKey: string;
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
 * A slab in plan (#309), whose points and edges a click can hit while it is selected: its
 * outline and its cut-outs, closed rings of points each with the bulge of the piece to the
 * next one (ADR 0013), its slope arrows (#314), each with its start and its direction
 * of unit length, and its slope dividers (#315), each with its two ends, in metres; none if
 * it has none. A `SceneSlab` of `BackendClient` is one.
 */
export interface ViewportSlab {
  /** ID of the slab (a Project Entity ID). */
  readonly entityId: string;
  readonly outline: readonly ViewportRingPoint[];
  readonly cutouts?: readonly (readonly ViewportRingPoint[])[] | null;
  readonly slopes?: readonly ViewportSlope[] | null;
  readonly slopeDividers?: readonly ViewportSlopeDivider[] | null;
}

/**
 * A stair in plan (#610), whose Walking Line and edges a click can hit while it is selected: the
 * line as drawn, from the Antritt to the Austritt, and what decides its layout beside it. A
 * `SceneStair` of `BackendClient` is one.
 */
export interface ViewportStair {
  /** ID of the stair (a Project Entity ID). */
  readonly entityId: string;
  readonly walkingLine: readonly (readonly [number, number])[];
  readonly shape: Omit<StairShape, "walkingLine">;
}

/** A slope divider of a slab in plan (#315): its two ends. */
export interface ViewportSlopeDivider {
  readonly from: readonly [number, number];
  readonly to: readonly [number, number];
}

/** A slope arrow of a slab in plan (#314): its start and its direction of unit length. */
export interface ViewportSlope {
  readonly start: readonly [number, number];
  readonly direction: readonly [number, number];
}

/** A point of a ring of a slab and the bulge of the piece to the next one (0 straight). */
export interface ViewportRingPoint {
  readonly point: readonly [number, number];
  readonly bulge: number;
}

/**
 * A ring of a slab: its outline, or the cut-out at `index`, from 0. An `OutlineRing` of
 * `BackendClient` is one.
 */
export type ViewportRing =
  | { readonly kind: "outline" }
  | { readonly kind: "cutout"; readonly index: number };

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
 * at a free end (`"end"`), its view line below the cut plane (`"view"`) or a line of its
 * symbol (`"symbol"`, the opened leaf of a door and its swing arc, #335). A `SceneLine` of
 * `BackendClient` is one.
 */
export interface ViewportLine {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  /** The polyline, `[x, y]` in metres; a closed one repeats its first point at the end. */
  readonly points: readonly (readonly [number, number])[];
  /** Pen number, among the scene's `pens`. */
  readonly pen: number;
  readonly kind: "contour" | "boundary" | "end" | "view" | "symbol";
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
  /**
   * Width of its lines in the model at the current zoom, in metres, like that of a
   * {@link ViewportPlanLine}; `null` for a solid fill.
   */
  readonly width: number | null;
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
 * What the viewport shows: the floor plan's cut, e.g. that of one Storey, with the cut polygons
 * in their hatch patterns and pens and the outlines in their pens, and the walls among the
 * components, whose hotspots a click reports, as far as they are shown; without `walls`, a click
 * reports bodies only. A component shows (and a click hits it) within its outlines, so one
 * without any, e.g. above the cut plane, does not show. A `StoreyScene` of `BackendClient` is one.
 */
export interface ViewportScene {
  readonly walls?: readonly ViewportWall[];
  /**
   * The slabs in plan, whose points and edges (#309) and slope arrows (#314) a click hits while
   * they are shown.
   */
  readonly slabs?: readonly ViewportSlab[] | null;
  /** The stairs in plan, whose Walking Line and edges (#610) a click hits while they are shown. */
  readonly stairs?: readonly ViewportStair[] | null;
  readonly cutPolygons?: readonly ViewportCutPolygon[];
  readonly outlines: readonly ViewportOutline[];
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
  /**
   * The components drawn in a colour or with a fill of their own, from a Pen Set that colours by
   * the Renovation Status (#327, „Umbau“), from the Umbau-Filter (#587) or from the
   * Override-Regeln (#590): the plan draws the contour, the lines and the foreground of the hatch
   * of each in that colour instead of in its pens; widths, Line Types and backgrounds stay. A
   * fill takes the place of the hatch and its background.
   */
  readonly appearances?: readonly ViewportAppearance[] | null;
  /**
   * The Plan Key of each component (#624): the same key is the same floor plan of it, with the
   * entries of the tables above it names, so the viewport keeps what it drew of it (#625). It
   * draws a component without one anew with every scene.
   */
  readonly planKeys?: readonly ViewportPlanKey[] | null;
}

/** The Plan Key of a component (#624). A `ScenePlanKey` of `BackendClient` is one. */
export interface ViewportPlanKey {
  /** ID of the component (a Project Entity ID). */
  readonly entityId: string;
  readonly planKey: string;
  /**
   * The Plan-Geometrie-Schlüssel (#662), under which {@link ViewportOptions.planGeometryOf} gives
   * the triangles of its cut areas and outlines; without one the viewport cuts them itself.
   */
  readonly geometryKey?: string | null;
}

/** Where the corners and triangles of a polygon lie in {@link ViewportPlanTriangles}. */
export interface ViewportPlanPolygon {
  /** Its first corner; the others follow in the order of its points. */
  readonly firstVertex: number;
  readonly vertexCount: number;
  /** Position of its first index, and how many it has, three per triangle. */
  readonly start: number;
  readonly count: number;
}

/**
 * The triangles of a component in the floor plan (#662), as the mesh store of the UI holds them
 * under its Plan-Geometrie-Schlüssel. A `PlanGeometry` of `BackendClient` is one.
 */
export interface ViewportPlanTriangles {
  /** Where the corners count from, in project coordinates. */
  readonly anchor: readonly [x: number, y: number];
  /** The corners as consecutive x, y, from the anchor on. */
  readonly positions: Float32Array;
  readonly indices: Uint32Array;
  /** Of all its {@link ViewportScene.cutPolygons}, in their order. */
  readonly fills: readonly ViewportPlanPolygon[];
  /** Of all its {@link ViewportScene.outlines}, in their order. */
  readonly outlines: readonly ViewportPlanPolygon[];
  /** The same outlines without the cut-outs in them. */
  readonly areas: readonly ViewportPlanPolygon[];
}

/** A component with how it is drawn instead of in its pens (#587) and hatches (#590). */
export interface ViewportAppearance {
  readonly entityId: string;
  /** Colour as `#rrggbb`; left out, those of its pens. */
  readonly color?: string | null;
  /** Colour as `#rrggbb` that fills its `cutPolygons`; left out, they are hatched. */
  readonly fill?: string | null;
}

/**
 * A place of a component that a click can hit, by `kind`: its body (`"body"`, the area
 * inside its outlines, its long edges included, beside every body also within
 * {@link EDGE_PIXELS} outside a long edge of a wall that is not its reference line); an end
 * point of the axis of a wall (`"endpoint"`, `end` `"start"` or `"end"`); the reference line of a
 * wall between its ends (`"referenceLine"`, with `point`, the click projected onto the line); a point of a ring of a
 * slab (`"vertex"`, the point `index` of `ring`, from 0, at `point`) and an edge of it between
 * its points (`"edge"`, the edge `edge` from point `edge` to the next, with `point`, the click
 * projected onto it), #309; the shaft of a slope arrow of a slab (`"slopeArrow"`, #314, with
 * `index`, its place in `parameters.slopes` from 0); the line of a slope divider of a slab
 * (`"slopeDivider"`, #315, with `index`, its place in `parameters.slopeDividers` from 0); a
 * point of the Walking Line of a stair (`"walkingLinePoint"`, `index` from 0 from the Antritt, at
 * `point`), the line between its points (`"walkingLine"`, the piece `segment` from point `segment`
 * to the next, with `point`, the click projected onto it) and an edge of its runs and landings
 * beside the line (`"stairEdge"`, with `point`, the click projected onto it, and `outwards`, of
 * length 1 across the edge away from the stair), #610.
 */
export type ViewportHotspot =
  | { readonly kind: "body"; readonly entityId: string }
  | { readonly kind: "endpoint"; readonly entityId: string; readonly end: WallEnd }
  | { readonly kind: "referenceLine"; readonly entityId: string; readonly point: ProjectPoint }
  | {
      readonly kind: "vertex";
      readonly entityId: string;
      readonly ring: ViewportRing;
      readonly index: number;
      readonly point: ProjectPoint;
    }
  | {
      readonly kind: "edge";
      readonly entityId: string;
      readonly ring: ViewportRing;
      readonly edge: number;
      readonly point: ProjectPoint;
    }
  | { readonly kind: "slopeArrow"; readonly entityId: string; readonly index: number }
  | { readonly kind: "slopeDivider"; readonly entityId: string; readonly index: number }
  | {
      readonly kind: "walkingLinePoint";
      readonly entityId: string;
      readonly index: number;
      readonly point: ProjectPoint;
    }
  | {
      readonly kind: "walkingLine";
      readonly entityId: string;
      readonly segment: number;
      readonly point: ProjectPoint;
    }
  | {
      readonly kind: "stairEdge";
      readonly entityId: string;
      readonly point: ProjectPoint;
      readonly outwards: ProjectPoint;
    };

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
 * (`"guideLine"`, „Spurlinie“). The kinds are the keys of `SNAP_LOOKS` in `SnapSymbols.ts`.
 */
export type { SnapKind };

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
   * With `"end"`, the IDs of the components whose outlines the rectangle touches in the
   * plan, in the order of the scene; otherwise none.
   */
  readonly entityIds: readonly string[];
  /**
   * With `"end"`, the IDs of the components whose outlines the rectangle contains
   * completely in the plan, in the order of the scene, a part of `entityIds`; otherwise none.
   */
  readonly containedEntityIds: readonly string[];
}

/** What the drawing of a view is kept for, see {@link ViewportOptions.keep}. */
export interface ViewportKeep {
  /**
   * The open view, e.g. its tab: once aborted, i.e. closed, the buffers are freed. `null`: there
   * is none, nothing is kept.
   */
  readonly until: AbortSignal | null;
  /** Names the drawing among several of the same view. */
  readonly as?: string;
}

export interface ViewportOptions {
  /**
   * What keeps the buffers of the plan while no viewport shows it (#665), asked for when the
   * viewport is made and when it goes: the next one with the same answer draws with them and
   * writes only what changed. Zoom, selection and all else start as in any new viewport. Without
   * it they go with the viewport.
   */
  readonly keep?: () => ViewportKeep | undefined;
  /**
   * `"webgl"` draws with three.js on WebGL 2. `"none"` switches the renderer off: the
   * viewport builds its scene, picks and converts coordinates just the same, but draws
   * nothing, e.g. in jsdom, which has no WebGL. Without it, the viewport draws where the
   * browser has WebGL 2.
   */
  readonly renderer?: "webgl" | "none";
  /**
   * The triangles of the floor plan of a component under its Plan-Geometrie-Schlüssel
   * ({@link ViewportPlanKey.geometryKey}). Where it gives none under a key, that is an error; only
   * components without a key the viewport cuts itself.
   */
  readonly planGeometryOf?: (geometryKey: string) => ViewportPlanTriangles | undefined;
  /**
   * A click with the primary button: the ID of the component whose body it hits (the first
   * body among the hotspots), `null` beside every component, the click as `onPointer` got it
   * just before, and the hotspots under the pointer. These are, in this order, the end points
   * of the axes of walls within {@link HOTSPOT_PIXELS} on the screen, the nearest first, the
   * reference lines between their ends within {@link REFERENCE_LINE_PIXELS}, the nearest
   * first, and then the bodies under the pointer, the topmost first, or, beside every
   * body, those of the walls with a long edge within {@link EDGE_PIXELS}, the nearest first;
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
  /**
   * The pointer left the view, also for something over it, e.g. the Pet Palette (#451): it
   * rests on no point of the view any longer.
   */
  readonly onLeave?: () => void;
  /** A drag with the primary button, each move after `onPointer`. */
  readonly onDrag?: (drag: ViewportDrag) => void;
  /**
   * The scale of the view, in px per metre: once when the viewport is created and after
   * every change, e.g. by zooming; moving the view keeps it.
   */
  readonly onScale?: (pixelsPerMetre: number) => void;
  /**
   * The view moved or zoomed (#368), e.g. by the wheel or the middle button, after every
   * change; not when {@link Viewport.setView} set it. E.g. to couple other views to it.
   */
  readonly onView?: (view: ViewportCamera) => void;
}

/** What a view shows: the project point in its middle and the scale, in px per metre. */
export interface ViewportCamera {
  readonly centre: ProjectPoint;
  readonly pixelsPerMetre: number;
}

/**
 * The part of the project a view shows, whatever its size on the screen (#584): the project point
 * in its middle and its width in metres; the height follows from the size.
 */
export interface ViewportRegion {
  readonly centre: ProjectPoint;
  readonly width: number;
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

/**
 * What a floor plan shows pale under its scene (see {@link Viewport.setUnderlay}): the outlines of
 * another one, with the Plan Keys by which it knows those that stay.
 */
export type ViewportUnderlay = Pick<ViewportScene, "outlines" | "planKeys">;

/**
 * A Model Branch laid over a floor plan (#392): its outlines, drawn as thin lines in `colour` (a
 * colour of the page, e.g. `var(--branch-1)`); `id` is the name of the branch.
 */
export interface ViewportOverlay extends ViewportUnderlay {
  readonly id: string;
  readonly colour: string;
}

/** What a viewport shows, as plain data, e.g. for tests, which run without WebGL. */
export interface ViewportContent {
  /** The scale of the view, in px per metre. */
  readonly pixelsPerMetre: number;
  /** The point of the project at the middle of the view, in metres (#347). */
  readonly centre: ProjectPoint;
  /** The IDs of the shown components, one object per ID, in the order of the scene. */
  readonly objectIds: readonly string[];
  /**
   * The IDs of the pale underlay (see {@link Viewport.setUnderlay}), one per component, in
   * its order; `[]` without one.
   */
  readonly underlayIds: readonly string[];
  /**
   * The overlaid branches (see {@link Viewport.setOverlays}), in their order: the ID and the
   * colour as given and the IDs of the components drawn, one per component; `[]` without any.
   */
  readonly overlays: readonly {
    readonly id: string;
    readonly colour: string;
    readonly entityIds: readonly string[];
  }[];
  /**
   * The shapes of the preview as last set, in their order; none without a preview. Outlines
   * name only the IDs of shown components, in the order of the scene.
   */
  readonly preview: readonly PreviewShape[];
  /** The IDs of the shown components that are drawn highlighted, in the order of the scene. */
  readonly highlightedIds: readonly string[];
  /** The kept points of the track that show their ring (see {@link Viewport.setKeptPoints}). */
  readonly keptPoints: readonly ProjectPoint[];
  /**
   * The components of the preview of an open AI Change Set (#223, see
   * {@link Viewport.setProposed}), each once with what it proposes, in its order; `[]`
   * without one.
   */
  readonly proposed: readonly ViewportProposedComponent[];
  /**
   * The marks of the floor plan of a merge (#368, see {@link Viewport.setMarks}), in their
   * order; `[]` without any.
   */
  readonly marks: readonly ViewportDrawnMark[];
  /**
   * What the Compare Mode (#386, see {@link Viewport.setComparison}) draws from its base, with
   * its marks; `null` while it is off. The colours of the plan stand in `plan.lines`.
   */
  readonly comparison: ViewportComparisonContent | null;
  /**
   * The reference lines with their handles, one per highlighted wall of the scene that is
   * shown, in the order of its walls.
   */
  readonly referenceLines: readonly ViewportReferenceLine[];
  /**
   * The handles at the points of the highlighted slabs that are shown (#309), one
   * entry per slab with the points of its outline and then of its cut-outs, in the order of
   * its slabs.
   */
  readonly slabHandles: readonly { readonly entityId: string; readonly points: readonly ProjectPoint[] }[];
  /**
   * The handles at the points of the Walking Lines of the highlighted stairs that are shown
   * (#610), one entry per stair, in the order of its stairs.
   */
  readonly stairHandles: readonly { readonly entityId: string; readonly points: readonly ProjectPoint[] }[];
  /**
   * The floor plan's cut as drawn at the current zoom, in the order of the scene: the cut
   * areas with a known pattern and the outlines; `null` before the first scene.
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
 * {@link Viewport.setPointerSnap}), else the pointer itself. Over the 3D view (#276), which has
 * no project point under the pointer, `point` is in px from the top left corner of the view.
 */
export interface ViewportPointerShape {
  readonly kind: ViewportPointerKind;
  readonly colour: string;
  readonly point: ProjectPoint | null;
}

/** A wish to bring components into view; each new one moves the view (#522). */
export interface ViewportReveal {
  readonly entityIds: readonly string[];
  /** Points of them the floor plan shows too (see `Viewport.reveal`). */
  readonly places?: readonly ProjectPoint[];
  /** Counts up, so that the same components are brought into view again. */
  readonly signal: number;
}
