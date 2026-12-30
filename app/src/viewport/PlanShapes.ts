import {
  BufferGeometry,
  Color,
  DoubleSide,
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
import {
  type LineBlock,
  LineBuffer,
  lineGeometry,
  type LineLook,
  LineMaterials,
  type LinePlace,
  type LineView,
  type RangeWrites,
  repaintLines,
  SOLID,
} from "./plan2d";
import { shapeOf } from "./PreviewDrawers";
import type {
  ViewportContent,
  ViewportHatchPattern,
  ViewportLineType,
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

/** The order of the lines among the roles. */
const LINE_ORDER = 0.75;

/** The geometry of a hatch before it is first drawn. */
const NO_LINES = new BufferGeometry();

/** A scene with the floor plan's cut. */
export type PlanScene = ViewportScene & Required<Pick<ViewportScene, "outlines">>;

/** What the floor plan is drawn with beside its scene; none of it is part of a Plan Key. */
export interface PlanStyle extends LineView {
  readonly comparison: ComparisonColouring | null;
}

/**
 * What a part of the floor plan is: a fill or the hatch lines of a cut area (`"fill"`), the area a
 * click hits (`"pick"`), all lines of the storey (`"line"`), those of highlighted components drawn
 * again (`"highlight"`) or an outline as thin lines, not drawn, which the preview moves
 * (`"outline"`).
 */
export type PlanRole = "fill" | "pick" | "line" | "highlight" | "outline";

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

/** A cut area as drawn. */
interface AreaParts {
  place: number;
  readonly background: Mesh | null;
  readonly foreground: Mesh;
  /** The lines of its hatch, all in {@link foreground}; `null` for a solid fill. */
  segments: readonly PlanSegment[] | null;
  spacings: readonly number[];
  colour: string;
}

/** The area a click hits in an outline and the outline the preview moves. */
interface OutlineParts {
  readonly pick: Mesh;
  readonly hairline: LineSegments;
}

/** A component of the floor plan with everything drawn of it. */
interface PlanComponent {
  readonly entityId: string;
  readonly planKey: string | undefined;
  readonly object: Group;
  readonly areas: readonly AreaParts[];
  readonly outlines: readonly OutlineParts[];
  /** Its lines, or its outlines drawn as such, in the buffer of the storey. */
  readonly lines: LineBlock;
  /** The place of each of them in its list of the scene. */
  linePlaces: readonly number[];
  /** What it was last drawn with; `null` before. */
  drawn: { readonly tint: string | null; readonly paperScale: number } | null;
  highlighted: boolean;
}

/**
 * The floor plan's cut as things of three.js (#625): one group per component, with the fills and
 * the hatch lines of its cut polygons and, under each outline, the area a click hits; and all
 * lines of the storey in one buffer (#660, {@link LineBuffer}): the outlines in their pens (the
 * lines instead where the scene has `lines`, dashed in their Line Types).
 *
 * It keeps the parts of a component as long as its Plan Key stays the same, so a new scene builds
 * only what is new. What the key does not cover is brought up to date on the parts there are:
 * - its colour in the Compare Mode: another material or look, no geometry,
 * - the zoom, thin lines and the widths and dashes at another paper scale: values of the shader,
 *   for hatch lines too,
 * - the lines of hatches with lengths on paper at another paper scale: built anew,
 * - the highlight and the place among the other components: material, render order and index.
 *
 * All lines of a hatch are one mesh, so one draw call each.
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
  readonly #lineMaterials: LineMaterials;
  readonly #lines: LineBuffer;
  /** Of the outlines the preview moves, which are not drawn themselves. */
  readonly #hairlineMaterial: LineBasicMaterial;
  /** The material of each colour and opacity in use, shared by all fills drawn with it. */
  readonly #materials = new Map<string, MeshBasicMaterial>();
  #scene: PlanScene | null = null;
  #tables: PlanTables = { pens: new Map(), patterns: new Map(), lineTypes: new Map() };
  /** Whether the outlines are drawn as lines, as the scene has no `lines`. */
  #outlinesAsLines = false;
  #components = new Map<string, PlanComponent>();
  #highlighted: ReadonlySet<string> = new Set();
  /** What the scene is drawn with. */
  #style: PlanStyle | null = null;
  #content: ViewportContent["plan"] = null;

  /**
   * Draws the components into `group`, which it alone fills while it shows a scene, and their
   * lines into {@link lines}.
   */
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
    this.#lineMaterials = new LineMaterials(colours.highlightLine);
    this.#lines = new LineBuffer(
      this.#lineMaterials,
      LINE_ORDER,
      LINE_ORDER + HIGHLIGHTED_ORDER,
    );
    this.#hairlineMaterial = new LineBasicMaterial({ depthTest: false });
  }

  /** The lines of the storey, to be drawn beside the group of the components. */
  get lines(): Group {
    return this.#lines.group;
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
    this.#lineMaterials.setLineTypes(scene.lineTypes ?? []);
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
    this.#showLines(scene);
    for (const component of this.#components.values()) {
      this.#paint(component);
    }
    this.#highlightLines();
  }

  /**
   * Draws the scene it shows in `style`. Another zoom or thin lines only set values of the shader,
   * whatever the size of the scene.
   */
  draw(style: PlanStyle): void {
    if (this.#scene === null) {
      return;
    }
    if (
      this.#style !== null &&
      this.#style.comparison === style.comparison &&
      this.#style.paperScale === style.paperScale
    ) {
      this.#setStyle(style);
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
    this.#highlightLines();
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
    this.#lines.clear();
    this.#freeMaterials();
    this.#scene = null;
    this.#style = null;
    this.#content = null;
  }

  /** Frees the resources of three.js. */
  dispose(): void {
    this.clear();
    this.#pickMaterial.dispose();
    this.#highlightPickMaterial.dispose();
    this.#lineMaterials.dispose();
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
    scene.cutPolygons?.forEach(({ entityId, hatchPatternId }, index) => {
      if (this.#tables.patterns.has(hatchPatternId)) {
        placesOf(entityId).areas.push(index);
      }
    });
    scene.outlines.forEach(({ entityId }, index) => placesOf(entityId).outlines.push(index));
    this.#linesOf(scene).forEach(({ entityId }, index) => placesOf(entityId).lines.push(index));
    return byId;
  }

  /** What is drawn in a pen: the lines of `scene`, without any its outlines. */
  #linesOf(scene: PlanScene) {
    return this.#outlinesAsLines ? scene.outlines : (scene.lines ?? []);
  }

  /** The parts of the component `entityId` of `scene`, its hatches still without lines. */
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
    const areas = places.areas.map((index): AreaParts => {
      const { points, hatchPatternId, backgroundPen } = scene.cutPolygons![index];
      const solid = this.#tables.patterns.get(hatchPatternId)!.kind === "solid";
      const background =
        backgroundPen === null
          ? null
          : planPart(new Mesh(shapeOf(points), unpainted), "fill", 0);
      const foreground = planPart(
        solid
          ? new Mesh(shapeOf(points), unpainted)
          : new Mesh(NO_LINES, this.#lineMaterials.drawn),
        "fill",
        0.25,
      );
      foreground.userData.writes = { written: 0, painted: 0 } satisfies RangeWrites;
      object.add(...(background === null ? [] : [background]), foreground);
      return { place: index, background, foreground, segments: null, spacings: [], colour: "" };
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
    const lines = places.lines.map((index) => {
      const { points, pen, ...piece } = this.#linesOf(scene)[index];
      return {
        pieces: this.#outlinesAsLines ? edges(points) : polylineSegments(points),
        look: {
          // Its colour comes when it is drawn.
          color: this.#penFallbackColour,
          opacity: 1,
          penWidth: this.#tables.pens.get(pen)?.width ?? 0,
          lineType: this.#lineMaterials.lineTypeRow("lineType" in piece ? piece.lineType : null),
        },
      };
    });
    return {
      entityId,
      planKey,
      object,
      areas,
      outlines,
      lines: { lines },
      linePlaces: places.lines,
      drawn: null,
      highlighted: false,
    };
  }

  /** Tells the shader of the lines what `style` changes for it. */
  #setStyle(style: PlanStyle): void {
    this.#style = style;
    this.#content = null;
    this.#lineMaterials.setView(style);
  }

  /** Brings all components of `scene` up to date with `style`; those it changed. */
  #update(scene: PlanScene, style: PlanStyle): PlanComponent[] {
    this.#setStyle(style);
    const { paperScale } = style;
    const tintOf = tintsOf(scene, style.comparison);
    const changed: PlanComponent[] = [];
    for (const component of this.#components.values()) {
      const tint = tintOf(component.entityId);
      const { drawn } = component;
      if (drawn === null || drawn.tint !== tint || drawn.paperScale !== paperScale) {
        this.#drawAreas(scene, component, paperScale, tint);
        if (drawn === null || drawn.tint !== tint) {
          this.#drawLines(scene, component, tint);
        }
        component.drawn = { tint, paperScale };
        changed.push(component);
      }
    }
    this.#freeMaterials();
    return changed;
  }

  #colourOf(pen: number): string {
    return this.#tables.pens.get(pen)?.color ?? this.#penFallbackColour;
  }

  /**
   * Draws the cut areas of `component`, building only hatches whose lines are others than before;
   * `tint` is its colour instead of those of its pens.
   */
  #drawAreas(
    scene: PlanScene,
    component: PlanComponent,
    paperScale: number,
    tint: string | null,
  ): void {
    for (const area of component.areas) {
      const polygon = scene.cutPolygons![area.place];
      const pattern = this.#tables.patterns.get(polygon.hatchPatternId)!;
      if (area.background !== null) {
        area.background.userData.material = this.#materialOf(
          this.#colourOf(polygon.backgroundPen!),
          1,
        );
      }
      const colourBefore = area.colour;
      area.colour = tint ?? this.#colourOf(polygon.foregroundPen);
      if (pattern.kind === "solid") {
        area.foreground.userData.material = this.#materialOf(area.colour, pattern.opacity / 100);
        continue;
      }
      const look: LineLook = {
        color: area.colour,
        opacity: pattern.opacity / 100,
        penWidth: this.#tables.pens.get(polygon.foregroundPen)?.width ?? 0,
        lineType: SOLID,
      };
      const rescaled = pattern.scale === "paper" && component.drawn?.paperScale !== paperScale;
      if (area.segments === null || rescaled) {
        const lengthOf = (length: number) => hatchLength(length, pattern.scale, paperScale);
        area.spacings = pattern.lines.map(({ spacing }) => lengthOf(spacing));
        // Always true, also with lines closer than a pixel (#182).
        area.segments = pattern.lines.flatMap(({ angle, spacing, offset }) =>
          hatchSegments(
            polygon.points,
            angle,
            lengthOf(spacing),
            lengthOf(offset),
            polygon.hatchOrientation,
          ),
        );
        drawHatch(area.foreground, area.segments, look);
      } else if (area.colour !== colourBefore) {
        repaintLines(area.foreground.geometry, look);
        (area.foreground.userData.writes as RangeWrites).painted += 1;
      }
    }
  }

  /** Draws the lines of `component` in `tint` or, without one, in the colours of their pens. */
  #drawLines(scene: PlanScene, component: PlanComponent, tint: string | null): void {
    const inScene = this.#linesOf(scene);
    component.lines.lines.forEach((line, index) => {
      const { pen } = inScene[component.linePlaces[index]];
      line.look = { ...line.look, color: tint ?? this.#colourOf(pen) };
    });
    this.#lines.paint(component.lines);
  }

  /** Shows the lines of all components, in the order of `scene`. */
  #showLines(scene: PlanScene): void {
    const components = [...this.#components.values()];
    const order: LinePlace[] = [];
    for (const { lines: block, linePlaces } of components) {
      linePlaces.forEach((place, line) => {
        order[place] = { block, line };
      });
    }
    this.#lines.show(
      components.map(({ lines }) => lines),
      order,
      middleOf(scene),
    );
  }

  #highlightLines(): void {
    this.#lines.highlight(
      new Set(
        [...this.#components.values()].flatMap(({ highlighted, lines }) =>
          highlighted ? [lines] : [],
        ),
      ),
    );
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
  }

  #contentOf(scene: PlanScene): NonNullable<ViewportContent["plan"]> {
    const areas: [number, ViewportPlanArea][] = [];
    const lines: [number, ViewportPlanLine][] = [];
    const inScene = this.#linesOf(scene);
    const { pixelsPerMetre, paperScale, lineWeight } = this.#style!;
    // As the shader works it out: that of the pen, with thin lines 1 px.
    const widthOf = (pen: number) =>
      lineWeight === "thin"
        ? 1 / pixelsPerMetre
        : penWidth(this.#tables.pens.get(pen)?.width ?? 0, paperScale, pixelsPerMetre);
    for (const component of this.#components.values()) {
      const { entityId } = component;
      for (const { place, segments, spacings, colour } of component.areas) {
        const { hatchPatternId, backgroundPen, foregroundPen } = scene.cutPolygons![place];
        areas.push([
          place,
          {
            entityId,
            hatchPatternId,
            background: backgroundPen === null ? null : this.#colourOf(backgroundPen),
            foreground: colour,
            opacity: this.#tables.patterns.get(hatchPatternId)!.opacity / 100,
            spacings,
            segments: segments?.length ?? 0,
            width: segments === null ? null : widthOf(foregroundPen),
            hatchLines: segments ?? [],
          },
        ]);
      }
      component.lines.lines.forEach(({ pieces, look }, index) => {
        const place = component.linePlaces[index];
        const { kind, pen, ...piece } = inScene[place];
        const line = { entityId, kind, color: look.color, width: widthOf(pen) };
        const id = "lineType" in piece ? piece.lineType : null;
        const type = typeof id === "string" ? this.#tables.lineTypes.get(id) : undefined;
        if (type?.kind !== "dashed") {
          lines.push([place, line]);
          return;
        }
        const dashes = type.dashes.map(({ dash, gap }) => ({
          dash: dashLength(dash, type.scale, paperScale),
          gap: dashLength(gap, type.scale, paperScale),
        }));
        const drawn = dashSegments(
          pieces,
          dashes.flatMap(({ dash, gap }) => [dash, gap]),
        );
        lines.push([place, { ...line, dashes, pieces: drawn.length }]);
      });
    }
    const sorted = <T>(placed: [number, T][]): T[] =>
      placed.sort(([a], [b]) => a - b).map(([, piece]) => piece);
    return { areas: sorted(areas), lines: sorted(lines) };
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
    for (const { areas } of this.#components.values()) {
      for (const { background, foreground } of areas) {
        used.add(background?.userData.material);
        used.add(foreground.userData.material);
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
  // With „Umbau“ (#327) it is that of its status, new without one.
  const statuses = scene.renovationColors ?? [];
  const colours = new Map(
    statuses.flatMap(({ color, entityIds }) =>
      entityIds.map((entityId) => [entityId, color] as const),
    ),
  );
  const newColour = statuses.find(({ status }) => status === "new")?.color ?? null;
  return (entityId) => colours.get(entityId) ?? newColour;
}

/** The middle of all that `scene` draws in its lines and outlines. */
function middleOf({ outlines, lines }: PlanScene): PlanCoordinates {
  let [left, bottom, right, top] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const { points } of [...outlines, ...(lines ?? [])]) {
    for (const [x, y] of points) {
      left = Math.min(left, x);
      right = Math.max(right, x);
      bottom = Math.min(bottom, y);
      top = Math.max(top, y);
    }
  }
  return left <= right ? [(left + right) / 2, (bottom + top) / 2] : [0, 0];
}

/** Tells the parts of `component` their places in the scene. */
function place(component: PlanComponent, places: PlanPlaces): void {
  const { areas, outlines } = component;
  areas.forEach((area, index) => {
    area.place = places.areas[index];
  });
  outlines.forEach(({ pick }, index) => {
    pick.userData.place = places.outlines[index];
  });
  component.linePlaces = places.lines;
}

/** Frees the geometry of `component` but for its lines; its materials belong to all. */
function free({ object }: PlanComponent): void {
  for (const part of object.children) {
    (part as Mesh | LineSegments).geometry.dispose();
  }
}

/** Gives `mesh` the lines `segments` of a hatch in `look` instead of those before. */
function drawHatch(mesh: Mesh, segments: readonly PlanSegment[], look: LineLook): void {
  mesh.geometry.dispose();
  // Relative to one of its own points, which its matrix carries: f32 is exact enough there.
  const origin = segments[0]?.[0] ?? [0, 0];
  mesh.geometry = lineGeometry(segments, origin, look);
  mesh.matrix.makeTranslation(origin[0], origin[1], 0);
  mesh.matrixWorldNeedsUpdate = true;
  // Without lines, e.g. in an area smaller than their spacing, there is nothing to draw.
  mesh.visible = segments.length > 0;
}

/** `part` as a part of the floor plan in the role `role`, drawn in the order `order`. */
function planPart<T extends Mesh | LineSegments>(part: T, role: PlanRole, order: number): T {
  part.userData.role = role;
  // The plan never moves in the scene; the matrix of a hatch carries its origin.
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
