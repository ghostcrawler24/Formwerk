import {
  BufferGeometry,
  Color,
  DoubleSide,
  Float32BufferAttribute,
  Group,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  Vector3,
} from "three";

import { arrange } from "./Arrange";
import type { ComparisonColouring } from "./Comparison";
import type { HitBody } from "./HitTest";
import {
  dashLength,
  dashSegments,
  edges,
  hatchLength,
  hatchSegments,
  penWidth,
  polylineSegments,
  type PlanCoordinates,
  type PlanSegment,
} from "./PlanGeometry";
import { shapeOf } from "./PreviewDrawers";
import type {
  ViewportContent,
  ViewportCutPolygon,
  ViewportHatchPattern,
  ViewportLineType,
  ViewportLineWeight,
  ViewportPen,
  ViewportPlanArea,
  ViewportPlanLine,
  ViewportScene,
} from "./ViewportTypes";

/**
 * Added to the render order of the tint and the lines of a highlighted component in the plan:
 * they are drawn after every part of the others (0 to 0.75), also of an original its pasted
 * copy lies exactly on (#426), and still before the preview (2).
 */
const HIGHLIGHTED_ORDER = 1;
/**
 * Added to the render order of a part for each place in its list of the scene. Where the render
 * order is the same, three.js draws the older object first, which after a change is any: so the
 * order of the scene is in the render order itself. Small enough that 200 million parts stay
 * between the orders of two roles.
 */
const PLACE_ORDER = 1e-9;

/** The Hatch Pattern the scene brings along for a dot of a symbol, no hatch of a cut area. */
const SOLID_FILL = "builtin:solid";

/** The geometry of a stroke before it is first drawn. */
const NO_LINES = new BufferGeometry();

/** A scene with the floor plan's cut. */
export type PlanScene = ViewportScene & Required<Pick<ViewportScene, "outlines">>;

/** What the floor plan is drawn with beside its scene; none of it is part of a Plan Key. */
export interface PlanStyle {
  readonly pixelsPerMetre: number;
  /** The paper scale 1:n. */
  readonly paperScale: number;
  readonly lineWeight: ViewportLineWeight;
  readonly comparison: ComparisonColouring | null;
}

/**
 * What a part of a component in the floor plan is: a fill or the hatch lines of a cut area
 * (`"fill"`), the area a click hits (`"pick"`), an outline in its pen (`"line"`) or the
 * outline as thin lines, not drawn, which the preview moves (`"outline"`).
 */
export type PlanRole = "fill" | "pick" | "line" | "outline";

/** The entries of the tables of a scene by the names its pieces use. */
interface PlanTables {
  readonly pens: ReadonlyMap<number, ViewportPen>;
  readonly patterns: ReadonlyMap<string, ViewportHatchPattern>;
  readonly lineTypes: ReadonlyMap<string, ViewportLineType>;
}

/** Where the pieces of a component stand in the lists of the scene, in their order. */
interface PlanPlaces {
  readonly areas: number[];
  readonly outlines: number[];
  readonly lines: number[];
}

/** Lines drawn in a width, all in one mesh: the lines of a hatch or the dashes of a line. */
interface Stroke {
  readonly mesh: Mesh;
  /** The pieces at the paper scale last drawn; `null` before. */
  segments: readonly PlanSegment[] | null;
  width: number;
}

/** A cut area as drawn. */
interface AreaParts {
  place: number;
  readonly background: Mesh | null;
  /** What fills it in the place of its hatch and background (#590); `null` for its hatch. */
  readonly fill: string | null;
  readonly foreground: Mesh;
  /** The lines of its hatch in {@link foreground}; `null` for a solid fill. */
  readonly hatch: Stroke | null;
  spacings: readonly number[];
  colour: string;
}

/** The area a click hits in an outline and the outline the preview moves. */
interface OutlineParts {
  readonly pick: Mesh;
  readonly hairline: LineSegments;
}

/** A line, or an outline drawn as one, as drawn. */
interface LineParts {
  place: number;
  readonly stroke: Stroke;
  dashes: ViewportPlanLine["dashes"];
  colour: string;
}

/** A component of the floor plan with everything drawn of it. */
interface PlanComponent {
  readonly entityId: string;
  readonly planKey: string | undefined;
  readonly object: Group;
  readonly areas: readonly AreaParts[];
  readonly outlines: readonly OutlineParts[];
  readonly lines: readonly LineParts[];
  /** What it was last drawn with; `null` before. */
  drawn:
    | (Omit<PlanStyle, "comparison"> & {
        readonly tint: string | null;
        /** Whether in the Compare Mode, whose colours go before a fill. */
        readonly compared: boolean;
      })
    | null;
  highlighted: boolean;
}

/**
 * The floor plan's cut as things of three.js (#625): one group per component, with the fills and
 * the hatch lines of its cut polygons, its outlines in their pens (its lines instead where the
 * scene has `lines`, dashed in their Line Types) and, under each outline, the area a click hits.
 *
 * It keeps the parts of a component as long as its Plan Key stays the same, so a new scene builds
 * only what is new. What the key does not cover is brought up to date on the parts there are:
 * - its colour in the Compare Mode: another material, no geometry,
 * - the paper scale: the lines of hatches and dashes with lengths on paper,
 * - the zoom and thin lines: the strokes whose width is another, which by the pens are only those
 *   thinner than a pixel,
 * - the highlight and the place among the other components: material and render order.
 *
 * All lines of a hatch and all dashes of a line are one mesh, so one draw call each, as many as
 * when everything is built anew. They are not bundled over components: a bundle would have to be
 * built again whenever one of its components changes.
 *
 * It holds on to the scene it shows and never changes it.
 */
export class PlanShapes {
  readonly #group: Group;
  /** The colour of a pen the scene does not have. */
  readonly #penFallbackColour: string;
  /** The area a click hits: invisible, or tinted when highlighted. */
  readonly #pickMaterial: MeshBasicMaterial;
  readonly #highlightPickMaterial: MeshBasicMaterial;
  readonly #highlightLineMaterial: MeshBasicMaterial;
  /** Of the outlines the preview moves, which are not drawn themselves. */
  readonly #hairlineMaterial: LineBasicMaterial;
  /** The material of each colour and opacity in use, shared by all parts drawn with it. */
  readonly #materials = new Map<string, MeshBasicMaterial>();
  #scene: PlanScene | null = null;
  #tables: PlanTables = { pens: new Map(), patterns: new Map(), lineTypes: new Map() };
  /** Whether the outlines are drawn as lines, as the scene has no `lines`. */
  #outlinesAsLines = false;
  /** The fill of each component that has one of its own (#590). */
  #fills: ReadonlyMap<string, string> = new Map();
  #components = new Map<string, PlanComponent>();
  #highlighted: ReadonlySet<string> = new Set();
  #content: ViewportContent["plan"] = null;

  /** Draws into `group`, which it alone fills while it shows a scene. */
  constructor(
    group: Group,
    colours: {
      /** The tint of a highlighted component. */
      readonly highlightFill: string;
      /** Its lines. */
      readonly highlightLine: string;
      /** The colour of a pen the scene does not have. */
      readonly penFallback: string;
    },
  ) {
    this.#group = group;
    this.#penFallbackColour = colours.penFallback;
    this.#pickMaterial = planMaterial("#000000", 0);
    this.#highlightPickMaterial = planMaterial(colours.highlightFill, 0.4);
    this.#highlightLineMaterial = planMaterial(colours.highlightLine, 1);
    this.#hairlineMaterial = new LineBasicMaterial({ depthTest: false });
  }

  /** Whether it shows a scene. */
  get shown(): boolean {
    return this.#scene !== null;
  }

  /** What a click can hit, in the order of the scene. */
  get bodies(): HitBody[] {
    return (this.#scene?.outlines ?? []).map(({ entityId, points }) => ({
      kind: "polygon",
      entityId,
      points,
    }));
  }

  /** Shows `scene` in `style` instead of the previous one, building only what is new. */
  show(scene: PlanScene, style: PlanStyle): void {
    const outlinesAsLines = (scene.lines ?? null) === null;
    // How a component is drawn, but for its key.
    const sameRules = outlinesAsLines === this.#outlinesAsLines;
    this.#scene = scene;
    this.#outlinesAsLines = outlinesAsLines;
    this.#tables = {
      pens: new Map((scene.pens ?? []).map((pen) => [pen.number, pen])),
      patterns: new Map((scene.hatchPatterns ?? []).map((pattern) => [pattern.id, pattern])),
      lineTypes: new Map((scene.lineTypes ?? []).map((lineType) => [lineType.id, lineType])),
    };
    this.#fills = new Map(
      (scene.appearances ?? []).flatMap(({ entityId, fill }) =>
        typeof fill === "string" ? [[entityId, fill] as const] : [],
      ),
    );
    const planKeys = new Map(
      (scene.planKeys ?? []).map(({ entityId, planKey }) => [entityId, planKey]),
    );
    const before = this.#components;
    this.#components = new Map();
    for (const [entityId, places] of this.#placesOf(scene)) {
      const planKey = planKeys.get(entityId);
      let component = before.get(entityId);
      if (
        component !== undefined &&
        sameRules &&
        planKey !== undefined &&
        component.planKey === planKey
      ) {
        before.delete(entityId);
      } else {
        component = this.#build(scene, entityId, planKey, places);
      }
      place(component, places);
      this.#components.set(entityId, component);
    }
    for (const gone of before.values()) {
      free(gone);
    }
    arrange(
      this.#group,
      [...this.#components.values()].map(({ object }) => object),
    );
    this.#update(scene, style);
    for (const component of this.#components.values()) {
      this.#paint(component);
    }
  }

  /** Draws the scene it shows in `style`. */
  draw(style: PlanStyle): void {
    if (this.#scene === null) {
      return;
    }
    for (const component of this.#update(this.#scene, style)) {
      this.#paint(component);
    }
  }

  /** Draws the components with the IDs `ids` highlighted, also those of later scenes. */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = ids;
    for (const component of this.#components.values()) {
      if (component.highlighted !== ids.has(component.entityId)) {
        this.#paint(component);
      }
    }
  }

  /** What it draws, as plain data, the same until it draws anew; `null` without a scene. */
  content(): ViewportContent["plan"] {
    const scene = this.#scene;
    if (scene === null) {
      return null;
    }
    this.#content ??= this.#contentOf(scene);
    return this.#content;
  }

  /** Removes the scene. */
  clear(): void {
    this.#components.forEach(free);
    this.#components.clear();
    this.#group.clear();
    this.#freeMaterials();
    this.#scene = null;
    this.#content = null;
  }

  /** Frees the resources of three.js. */
  dispose(): void {
    this.clear();
    this.#pickMaterial.dispose();
    this.#highlightPickMaterial.dispose();
    this.#highlightLineMaterial.dispose();
    this.#hairlineMaterial.dispose();
  }

  /**
   * The places of the pieces of each component drawn, the components in the order in which the
   * cut polygons, then the outlines and then the lines first name them.
   */
  #placesOf(scene: PlanScene): Map<string, PlanPlaces> {
    const byId = new Map<string, PlanPlaces>();
    const placesOf = (entityId: string): PlanPlaces => {
      let places = byId.get(entityId);
      if (places === undefined) {
        places = { areas: [], outlines: [], lines: [] };
        byId.set(entityId, places);
      }
      return places;
    };
    scene.cutPolygons?.forEach((polygon, index) => {
      const { entityId, hatchPatternId } = polygon;
      if (this.#tables.patterns.has(hatchPatternId) || this.#fillOf(polygon) !== null) {
        placesOf(entityId).areas.push(index);
      }
    });
    scene.outlines.forEach(({ entityId }, index) => placesOf(entityId).outlines.push(index));
    this.#linesOf(scene).forEach(({ entityId }, index) => placesOf(entityId).lines.push(index));
    return byId;
  }

  /**
   * What fills the cut area `polygon` in the place of its hatch and background, from an
   * Override-Regel (#590); `null` if nothing. The dot at the Antritt of a stair (#606) is no cut
   * area: it keeps the colour of its pen.
   */
  #fillOf({ entityId, hatchPatternId }: ViewportCutPolygon): string | null {
    return hatchPatternId === SOLID_FILL ? null : (this.#fills.get(entityId) ?? null);
  }

  /** What is drawn in a pen: the lines of `scene`, without any its outlines. */
  #linesOf(scene: PlanScene) {
    return this.#outlinesAsLines ? scene.outlines : (scene.lines ?? []);
  }

  /** The parts of the component `entityId` of `scene`, its strokes still without lines. */
  #build(
    scene: PlanScene,
    entityId: string,
    planKey: string | undefined,
    places: PlanPlaces,
  ): PlanComponent {
    const object = new Group();
    object.name = entityId;
    object.matrixAutoUpdate = false;
    // Its material comes when it is drawn.
    const unpainted = this.#pickMaterial;
    const strokeIn = (): Stroke => ({
      mesh: new Mesh(NO_LINES, unpainted),
      segments: null,
      width: 0,
    });
    const areas = places.areas.map((index): AreaParts => {
      const polygon = scene.cutPolygons![index];
      const { points, hatchPatternId, backgroundPen } = polygon;
      const fill = this.#fillOf(polygon);
      const solid = fill !== null || this.#tables.patterns.get(hatchPatternId)!.kind === "solid";
      const hatch = solid ? null : strokeIn();
      const background =
        backgroundPen === null || fill !== null
          ? null
          : planPart(new Mesh(shapeOf(points), unpainted), "fill", 0);
      const foreground = planPart(
        hatch === null ? new Mesh(shapeOf(points), unpainted) : hatch.mesh,
        "fill",
        0.25,
      );
      object.add(...(background === null ? [] : [background]), foreground);
      return { place: index, background, fill, foreground, hatch, spacings: [], colour: "" };
    });
    const outlines = places.outlines.map((index): OutlineParts => {
      const { points } = scene.outlines[index];
      const pick = planPart(new Mesh(shapeOf(points), this.#pickMaterial), "pick", 0.5);
      // The outline as thin lines, not drawn: what the preview moves.
      const hairline = planPart(
        new LineSegments(hairlineOf(points), this.#hairlineMaterial),
        "outline",
        0.75,
      );
      hairline.visible = false;
      object.add(pick, hairline);
      return { pick, hairline };
    });
    const lines = places.lines.map((index): LineParts => {
      const stroke = strokeIn();
      object.add(planPart(stroke.mesh, "line", 0.75));
      return { place: index, stroke, dashes: undefined, colour: "" };
    });
    return {
      entityId,
      planKey,
      object,
      areas,
      outlines,
      lines,
      drawn: null,
      highlighted: false,
    };
  }

  /** Brings all components of `scene` up to date with `style`; those it changed. */
  #update(scene: PlanScene, style: PlanStyle): PlanComponent[] {
    this.#content = null;
    const { pixelsPerMetre, paperScale, lineWeight } = style;
    const tintOf = tintsOf(scene, style.comparison);
    const compared = style.comparison !== null;
    const changed: PlanComponent[] = [];
    for (const component of this.#components.values()) {
      const tint = tintOf(component.entityId);
      const { drawn } = component;
      if (
        drawn === null ||
        drawn.tint !== tint ||
        drawn.compared !== compared ||
        drawn.pixelsPerMetre !== pixelsPerMetre ||
        drawn.paperScale !== paperScale ||
        drawn.lineWeight !== lineWeight
      ) {
        this.#drawComponent(scene, component, style, tint);
        component.drawn = { tint, compared, pixelsPerMetre, paperScale, lineWeight };
        changed.push(component);
      }
    }
    this.#freeMaterials();
    return changed;
  }

  /**
   * Draws the colours and the strokes of `component` in `style`, building only strokes whose
   * pieces or width are others than before; `tint` is its colour instead of those of its pens.
   */
  #drawComponent(
    scene: PlanScene,
    component: PlanComponent,
    { pixelsPerMetre, paperScale, lineWeight, comparison }: PlanStyle,
    tint: string | null,
  ): void {
    const { pens, patterns, lineTypes } = this.#tables;
    const colourOf = (pen: number) => pens.get(pen)?.color ?? this.#penFallbackColour;
    // One width for every line: that of its pen, with thin lines 1 px.
    const widthOf = (pen: number) =>
      lineWeight === "thin"
        ? 1 / pixelsPerMetre
        : penWidth(pens.get(pen)?.width ?? 0, paperScale, pixelsPerMetre);
    // Whether lengths of the scale `scale` are others than when it was last drawn.
    const rescaled = (scale: "paper" | "model") =>
      component.drawn === null || (scale === "paper" && component.drawn.paperScale !== paperScale);

    for (const area of component.areas) {
      const polygon = scene.cutPolygons![area.place];
      if (area.fill !== null) {
        // In the Compare Mode the colour of what was done to it goes before.
        area.colour = comparison === null ? area.fill : (tint ?? area.fill);
        area.foreground.userData.material = this.#materialOf(area.colour, 1);
        continue;
      }
      const pattern = patterns.get(polygon.hatchPatternId)!;
      if (area.background !== null) {
        area.background.userData.material = this.#materialOf(colourOf(polygon.backgroundPen!), 1);
      }
      area.colour = tint ?? colourOf(polygon.foregroundPen);
      area.foreground.userData.material = this.#materialOf(area.colour, pattern.opacity / 100);
      if (area.hatch === null) {
        continue;
      }
      let { segments } = area.hatch;
      if (segments === null || rescaled(pattern.scale)) {
        const lengthOf = (length: number) => hatchLength(length, pattern.scale, paperScale);
        area.spacings = pattern.lines.map(({ spacing }) => lengthOf(spacing));
        // Always true, also with lines closer than a pixel (#182).
        segments = pattern.lines.flatMap(({ angle, spacing, offset }) =>
          hatchSegments(
            polygon.points,
            angle,
            lengthOf(spacing),
            lengthOf(offset),
            polygon.hatchOrientation,
          ),
        );
      }
      drawStroke(area.hatch, segments, widthOf(polygon.foregroundPen));
    }

    for (const line of component.lines) {
      const { points, pen, ...piece } = this.#linesOf(scene)[line.place];
      line.colour = tint ?? colourOf(pen);
      line.stroke.mesh.userData.material = this.#materialOf(line.colour, 1);
      let { segments } = line.stroke;
      const name = "lineType" in piece ? piece.lineType : null;
      const type = typeof name === "string" ? lineTypes.get(name) : undefined;
      if (segments === null || (type !== undefined && rescaled(type.scale))) {
        segments = this.#outlinesAsLines ? edges(points) : polylineSegments(points);
        if (type?.kind === "dashed") {
          line.dashes = type.dashes.map(({ dash, gap }) => ({
            dash: dashLength(dash, type.scale, paperScale),
            gap: dashLength(gap, type.scale, paperScale),
          }));
          segments = dashSegments(
            segments,
            line.dashes.flatMap(({ dash, gap }) => [dash, gap]),
          );
        }
      }
      drawStroke(line.stroke, segments, widthOf(pen));
    }
  }

  /** Gives `component` its materials and render orders, for highlighted or not. */
  #paint(component: PlanComponent): void {
    const highlighted = this.#highlighted.has(component.entityId);
    component.highlighted = highlighted;
    // Fills and hatch lines keep their pens.
    const paint = (part: Mesh, place: number, highlight: MeshBasicMaterial | null) => {
      const { order, material } = part.userData;
      const lit = highlighted && highlight !== null;
      part.material = lit ? highlight : material;
      part.renderOrder = order + (lit ? HIGHLIGHTED_ORDER : 0) + place * PLACE_ORDER;
    };
    for (const { place, background, foreground } of component.areas) {
      if (background !== null) {
        paint(background, place, null);
      }
      paint(foreground, place, null);
    }
    for (const { pick } of component.outlines) {
      paint(pick, pick.userData.place, this.#highlightPickMaterial);
    }
    for (const { place, stroke } of component.lines) {
      paint(stroke.mesh, place, this.#highlightLineMaterial);
    }
  }

  #contentOf(scene: PlanScene): NonNullable<ViewportContent["plan"]> {
    const areas: [number, ViewportPlanArea][] = [];
    const lines: [number, ViewportPlanLine][] = [];
    const lineOf = this.#linesOf(scene);
    for (const component of this.#components.values()) {
      const { entityId } = component;
      for (const { place, fill, hatch, spacings, colour } of component.areas) {
        const { hatchPatternId, backgroundPen } = scene.cutPolygons![place];
        const segments = hatch?.segments ?? [];
        areas.push([
          place,
          {
            entityId,
            hatchPatternId,
            background:
              backgroundPen === null || fill !== null
                ? null
                : (this.#tables.pens.get(backgroundPen)?.color ?? this.#penFallbackColour),
            foreground: colour,
            opacity: fill === null ? this.#tables.patterns.get(hatchPatternId)!.opacity / 100 : 1,
            spacings,
            segments: segments.length,
            width: hatch?.width ?? null,
            hatchLines: segments,
          },
        ]);
      }
      for (const { place, stroke, dashes, colour } of component.lines) {
        const line = { entityId, kind: lineOf[place].kind, color: colour, width: stroke.width };
        lines.push([
          place,
          dashes === undefined
            ? line
            : { ...line, dashes, pieces: stroke.segments?.length ?? 0 },
        ]);
      }
    }
    const inScene = <T>(placed: [number, T][]): T[] =>
      placed.sort(([a], [b]) => a - b).map(([, piece]) => piece);
    return { areas: inScene(areas), lines: inScene(lines) };
  }

  /** The material in `colour` with `opacity` (0 to 1). */
  #materialOf(colour: string, opacity: number): MeshBasicMaterial {
    const name = `${colour} ${opacity}`;
    let material = this.#materials.get(name);
    if (material === undefined) {
      material = planMaterial(colour, opacity);
      this.#materials.set(name, material);
    }
    return material;
  }

  /** Frees the materials no part is drawn with any more. */
  #freeMaterials(): void {
    const used = new Set<unknown>();
    for (const { areas, lines } of this.#components.values()) {
      for (const { background, foreground } of areas) {
        used.add(background?.userData.material);
        used.add(foreground.userData.material);
      }
      for (const { stroke } of lines) {
        used.add(stroke.mesh.userData.material);
      }
    }
    for (const [name, material] of this.#materials) {
      if (!used.has(material)) {
        material.dispose();
        this.#materials.delete(name);
      }
    }
  }
}

/**
 * The colour in which each component of `scene` is drawn instead of in those of its pens, but
 * for the backgrounds of its cut areas; `null`: in those of its pens.
 */
function tintsOf(
  scene: PlanScene,
  comparison: ComparisonColouring | null,
): (entityId: string) => string | null {
  // In the Compare Mode (#386) the colour of a component is that of what was done to it.
  if (comparison !== null) {
    const { colours, changedAsOverlay } = comparison;
    const changes = new Map(comparison.marks.map(({ entityId, change }) => [entityId, change]));
    return (entityId) => {
      const change = changes.get(entityId);
      // Not overlaid, a changed component is violet in its new state alone (#394).
      return change === "changed" && !changedAsOverlay
        ? colours.changed
        : change === "added" || change === "changed"
          ? colours.added
          : colours.unchanged;
    };
  }
  // One of its own, from „Umbau“ (#327), the Umbau-Filter (#587) or an Override-Regel (#590).
  const colours = new Map((scene.appearances ?? []).map((of) => [of.entityId, of.color]));
  return (entityId) => colours.get(entityId) ?? null;
}

/** Tells the parts of `component` their places in the scene. */
function place({ areas, outlines, lines }: PlanComponent, places: PlanPlaces): void {
  areas.forEach((area, index) => {
    area.place = places.areas[index];
  });
  outlines.forEach(({ pick }, index) => {
    pick.userData.place = places.outlines[index];
  });
  lines.forEach((line, index) => {
    line.place = places.lines[index];
  });
}

/** Frees the geometry of `component`; its materials belong to all. */
function free({ object }: PlanComponent): void {
  for (const part of object.children) {
    (part as Mesh | LineSegments).geometry.dispose();
  }
}

/** Draws `stroke` with `segments`, `width` wide, if it is not drawn so already. */
function drawStroke(stroke: Stroke, segments: readonly PlanSegment[], width: number): void {
  if (stroke.segments === segments && stroke.width === width) {
    return;
  }
  stroke.mesh.geometry.dispose();
  stroke.mesh.geometry = strokeOf(segments, width);
  // Without lines, e.g. in an area smaller than their spacing, there is nothing to draw.
  stroke.mesh.visible = segments.length > 0;
  stroke.segments = segments;
  stroke.width = width;
}

/** `part` as a part of the floor plan in the role `role`, drawn in the order `order`. */
function planPart<T extends Mesh | LineSegments>(part: T, role: PlanRole, order: number): T {
  part.userData.role = role;
  // The plan is drawn in project coordinates: no part of it ever moves in the scene.
  part.matrixAutoUpdate = false;
  // The material and the render order when not highlighted.
  part.userData.material = part.material;
  part.userData.order = order;
  part.renderOrder = order;
  return part;
}

/**
 * A material of the floor plan in `colour` with `opacity` (0 to 1). All parts lie in one
 * plane, so they are drawn without the depth test in the order of their parts.
 */
function planMaterial(colour: string, opacity: number): MeshBasicMaterial {
  return new MeshBasicMaterial({
    color: new Color(colour),
    opacity,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    side: DoubleSide,
  });
}

/** The edges of the closed outline through `points` as thin lines in the plane z = 0. */
export function hairlineOf(points: readonly PlanCoordinates[]): BufferGeometry {
  return new BufferGeometry().setFromPoints(
    edges(points).flatMap((segment) => segment.map(([x, y]) => new Vector3(x, y, 0))),
  );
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
