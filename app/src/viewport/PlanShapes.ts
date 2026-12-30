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
  GLOBAL_HATCH_ORIENTATION,
  hatchLength,
  penWidth,
  polylineSegments,
  type PlanCoordinates,
} from "./PlanGeometry";
import {
  AREA_LAYOUT,
  AreaMaterials,
  type AreaTriangles,
  type Block,
  isGlobal,
  LINE_LAYOUT,
  LineMaterials,
  patternAxes,
  PenUniforms,
  type PenView,
  type Place,
  type PlanArea,
  type PlanLine,
  PlanOrigin,
  StoreyBuffer,
} from "./plan2d";
import { shapeOf } from "./PreviewDrawers";
import { trianglesOf } from "./Triangulation";
import type {
  ViewportContent,
  ViewportCutPolygon,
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

/** The order of the solid fills and hatches and that of the lines among the roles. */
const FOREGROUND_ORDER = 0.25;
const LINE_ORDER = 0.75;

const NO_TRIANGLES: AreaTriangles = { points: [], indices: [] };

/** A scene with the floor plan's cut. */
export type PlanScene = ViewportScene & Required<Pick<ViewportScene, "outlines">>;

/** What the floor plan is drawn with beside its scene; none of it is part of a Plan Key. */
export interface PlanStyle extends PenView {
  readonly comparison: ComparisonColouring | null;
}

/**
 * What a part of the floor plan is: the background of a cut area or all solid fills and hatches of
 * the storey (`"fill"`), the area a click hits (`"pick"`), all lines of the storey (`"line"`), those
 * of highlighted components drawn again (`"highlight"`) or an outline as thin lines, not drawn,
 * which the preview moves (`"outline"`).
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

/** The background of a cut area. */
interface BackgroundPart {
  /** Its index among the {@link PlanPlaces.areas} of its component. */
  readonly area: number;
  readonly mesh: Mesh;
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
  readonly backgrounds: readonly BackgroundPart[];
  readonly outlines: readonly OutlineParts[];
  /** The solid fills and hatches of its cut areas, in the buffer of the storey. */
  readonly areas: Block<PlanArea>;
  /** Its lines, or its outlines drawn as such, in the buffer of the storey. */
  readonly lines: Block<PlanLine>;
  /** Where all these stand in the lists of the scene. */
  places: PlanPlaces;
  /** The colour it was last drawn in, `null`: those of its pens; `undefined` before. */
  tint: string | null | undefined;
  highlighted: boolean;
}

/**
 * The floor plan's cut as things of three.js (#625): one group per component, with the backgrounds
 * of its cut polygons and, under each outline, the area a click hits. All solid fills and hatches
 * of the storey (#661) and all its lines (#660) are in one buffer each ({@link StoreyBuffer}): the
 * outlines in their pens (the lines instead where the scene has `lines`, dashed in their Line
 * Types).
 *
 * It keeps the parts of a component as long as its Plan Key stays the same, so a new scene builds
 * only what is new. What the key does not cover is brought up to date on the parts there are:
 * - its colour in the Compare Mode: another look, no geometry,
 * - the zoom, thin lines and another paper scale, for widths, dashes and hatches alike: values and
 *   tables of the shaders,
 * - the highlight and the place among the other components: material, render order and index.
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
  readonly #origin = new PlanOrigin();
  readonly #pens = new PenUniforms();
  readonly #areaMaterials = new AreaMaterials(this.#pens);
  readonly #areas = new StoreyBuffer(AREA_LAYOUT, this.#origin, {
    name: "areas",
    role: "fill",
    material: this.#areaMaterials.drawn,
    order: FOREGROUND_ORDER,
  });
  readonly #lineMaterials: LineMaterials;
  readonly #lines: StoreyBuffer<PlanLine, keyof typeof LINE_LAYOUT.geometry>;
  /** Of the outlines the preview moves, which are not drawn themselves. */
  readonly #hairlineMaterial: LineBasicMaterial;
  /** The material of each colour in use, shared by all backgrounds drawn with it. */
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
   * Draws the components into `group`, which it alone fills while it shows a scene, and what
   * lies in buffers into {@link buffers}.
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
    this.#lineMaterials = new LineMaterials(this.#pens, colours.highlightLine);
    this.#lines = new StoreyBuffer(
      LINE_LAYOUT,
      this.#origin,
      { name: "lines", role: "line", material: this.#lineMaterials.drawn, order: LINE_ORDER },
      {
        name: "highlightedLines",
        role: "highlight",
        material: this.#lineMaterials.highlighted,
        order: LINE_ORDER + HIGHLIGHTED_ORDER,
      },
    );
    this.#hairlineMaterial = new LineBasicMaterial({ depthTest: false });
  }

  /** The buffers of the storey, to be drawn beside the group of the components. */
  get buffers(): Group {
    return this.#origin.group;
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
    this.#origin.follow(middleOf(scene));
    this.#areaMaterials.setPatterns(scene.hatchPatterns ?? []);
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
    const components = [...this.#components.values()];
    showIn(this.#areas, components.map(({ areas, places }) => [areas, places.areas]));
    showIn(this.#lines, components.map(({ lines, places }) => [lines, places.lines]));
    for (const component of this.#components.values()) {
      this.#paint(component);
    }
    this.#highlightLines();
  }

  /**
   * Draws the scene it shows in `style`. Another zoom, paper scale or thin lines only set values and
   * tables of the shaders, whatever the size of the scene.
   */
  draw(style: PlanStyle): void {
    if (this.#scene === null) {
      return;
    }
    if (this.#style !== null && this.#style.comparison === style.comparison) {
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
    this.#areas.clear();
    this.#lines.clear();
    this.#origin.clear();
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
    this.#areaMaterials.dispose();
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

  /** The parts of the component `entityId` of `scene`, still without its colours. */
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
    const polygons = places.areas.map((index) => scene.cutPolygons![index]);
    const backgrounds = polygons.flatMap(({ points, backgroundPen }, area): BackgroundPart[] =>
      backgroundPen === null
        ? []
        : [{ area, mesh: planPart(new Mesh(shapeOf(points), unpainted), "fill", 0) }],
    );
    object.add(...backgrounds.map(({ mesh }) => mesh));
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
    const lines = places.lines.map((index): PlanLine => {
      const { points, pen, ...piece } = this.#linesOf(scene)[index];
      return {
        pieces: this.#outlinesAsLines ? edges(points) : polylineSegments(points),
        look: {
          // Its colour comes when it is drawn.
          color: this.#penFallbackColour,
          opacity: 1,
          penWidth: this.#tables.pens.get(pen)?.width ?? 0,
          row: this.#lineMaterials.rowOf("lineType" in piece ? piece.lineType : null),
        },
      };
    });
    return {
      entityId,
      planKey,
      object,
      backgrounds,
      outlines,
      areas: { items: polygons.map((polygon) => this.#areaOf(polygon)) },
      lines: { items: lines },
      places,
      tint: undefined,
      highlighted: false,
    };
  }

  /** The solid fill or the hatch of `polygon`, still without its colour. */
  #areaOf(polygon: ViewportCutPolygon): PlanArea {
    const { points, hatchPatternId, foregroundPen } = polygon;
    const orientation = polygon.hatchOrientation ?? GLOBAL_HATCH_ORIENTATION;
    const { kind, opacity } = this.#tables.patterns.get(hatchPatternId)!;
    // On axes that lie on one line a hatch has no lines.
    const drawn = kind === "solid" || patternAxes(orientation) !== null;
    return {
      triangles: drawn ? areaTriangles(points) : NO_TRIANGLES,
      orientation,
      look: {
        color: this.#penFallbackColour,
        opacity: opacity / 100,
        penWidth: this.#tables.pens.get(foregroundPen)?.width ?? 0,
        row: this.#areaMaterials.rowOf(hatchPatternId, isGlobal(orientation)),
      },
    };
  }

  /** Tells the shaders what `style` changes for them. */
  #setStyle(style: PlanStyle): void {
    this.#style = style;
    this.#content = null;
    this.#pens.set(style);
    this.#areaMaterials.setView({ paperScale: style.paperScale, origin: this.#origin.at });
  }

  /** Brings all components of `scene` up to date with `style`; those it changed. */
  #update(scene: PlanScene, style: PlanStyle): PlanComponent[] {
    this.#setStyle(style);
    const tintOf = tintsOf(scene, style.comparison);
    const changed: PlanComponent[] = [];
    for (const component of this.#components.values()) {
      const tint = tintOf(component.entityId);
      if (component.tint !== tint) {
        component.tint = tint;
        this.#tint(scene, component, tint);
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
   * Draws `component` in `tint` or, without one, in the colours of its pens; its backgrounds always
   * in those.
   */
  #tint(scene: PlanScene, component: PlanComponent, tint: string | null): void {
    const { backgrounds, areas, lines, places } = component;
    for (const { area, mesh } of backgrounds) {
      const { backgroundPen } = scene.cutPolygons![places.areas[area]];
      mesh.userData.material = this.#materialOf(this.#colourOf(backgroundPen!));
    }
    areas.items.forEach((area, index) => {
      const { foregroundPen } = scene.cutPolygons![places.areas[index]];
      area.look = { ...area.look, color: tint ?? this.#colourOf(foregroundPen) };
    });
    this.#areas.paint(areas);
    const linesInScene = this.#linesOf(scene);
    lines.items.forEach((line, index) => {
      const { pen } = linesInScene[places.lines[index]];
      line.look = { ...line.look, color: tint ?? this.#colourOf(pen) };
    });
    this.#lines.paint(lines);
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
    // Backgrounds keep their pens, as solid fills and hatches do.
    const paint = (part: Mesh, place: number, highlight: MeshBasicMaterial | null) => {
      const { order, material } = part.userData;
      const lit = highlighted && highlight !== null;
      part.material = lit ? highlight : material;
      part.renderOrder = order + (lit ? HIGHLIGHTED_ORDER : 0) + place * PLACE_ORDER;
    };
    for (const { area, mesh } of component.backgrounds) {
      paint(mesh, component.places.areas[area], null);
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
      const { entityId, places } = component;
      component.areas.items.forEach(({ look }, index) => {
        const place = places.areas[index];
        const { hatchPatternId, backgroundPen, foregroundPen } = scene.cutPolygons![place];
        const { kind, lines: families, scale } = this.#tables.patterns.get(hatchPatternId)!;
        const solid = kind === "solid";
        areas.push([
          place,
          {
            entityId,
            hatchPatternId,
            background: backgroundPen === null ? null : this.#colourOf(backgroundPen),
            foreground: look.color,
            opacity: look.opacity,
            spacings: solid
              ? []
              : families.map(({ spacing }) => hatchLength(spacing, scale, paperScale)),
            width: solid ? null : widthOf(foregroundPen),
          },
        ]);
      });
      component.lines.items.forEach(({ pieces, look }, index) => {
        const place = places.lines[index];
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

  /** The material of the backgrounds in `colour`. */
  #materialOf(colour: string): MeshBasicMaterial {
    let material = this.#materials.get(colour);
    if (material === undefined) {
      material = planMaterial(colour, 1);
      this.#materials.set(colour, material);
    }
    return material;
  }

  /** Frees the materials no background is drawn with any more. */
  #freeMaterials(): void {
    const used = new Set<unknown>();
    for (const { backgrounds } of this.#components.values()) {
      backgrounds.forEach(({ mesh }) => used.add(mesh.userData.material));
    }
    for (const [colour, material] of this.#materials) {
      if (!used.has(material)) {
        material.dispose();
        this.#materials.delete(colour);
      }
    }
  }
}

/**
 * The triangles of the face inside `points`: the one place where those of the solid fills and
 * hatches come from.
 */
function areaTriangles(points: readonly PlanCoordinates[]): AreaTriangles {
  return { points, indices: trianglesOf(points, []).flat() };
}

/** Shows `blocks` in `buffer`, each item in the order of its place in the scene. */
function showIn<Item extends PlanArea | PlanLine, Name extends string>(
  buffer: StoreyBuffer<Item, Name>,
  blocks: readonly (readonly [Block<Item>, readonly number[]])[],
): void {
  const order: Place<Item>[] = [];
  for (const [block, places] of blocks) {
    places.forEach((place, item) => {
      order[place] = { block, item };
    });
  }
  buffer.show(
    blocks.map(([block]) => block),
    // Without the places of areas whose pattern the scene lacks.
    order.filter(() => true),
  );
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

/** Tells `component` the places of its parts in the scene. */
function place(component: PlanComponent, places: PlanPlaces): void {
  component.places = places;
  component.outlines.forEach(({ pick }, index) => {
    pick.userData.place = places.outlines[index];
  });
}

/** Frees the geometry of `component` outside the buffers; its materials belong to all. */
function free({ object }: PlanComponent): void {
  for (const part of object.children) {
    (part as Mesh | LineSegments).geometry.dispose();
  }
}

/** `part` as a part of the floor plan in the role `role`, drawn in the order `order`. */
function planPart<T extends Mesh | LineSegments>(part: T, role: PlanRole, order: number): T {
  part.userData.role = role;
  // The plan never moves in the scene.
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
