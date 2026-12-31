import { Box3, BufferGeometry, type Group, type Material, Vector3 } from "three";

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
  BACKGROUND_LAYOUT,
  type Block,
  type ComponentTriangles,
  FaceMaterials,
  type FaceTriangles,
  isGlobal,
  LINE_LAYOUT,
  LineMaterials,
  middleOf,
  patternAxes,
  type PenUniforms,
  type PenView,
  PICK_LAYOUT,
  type Place,
  type PlanArea,
  type PlanBackground,
  type PlanFace,
  type PlanLayer,
  type PlanLine,
  type PlanOrigin,
  SOLID,
  StoreyBuffer,
  trianglesFrom,
} from "./plan2d";
import type { PreviewOutline } from "./PreviewDrawers";
import type {
  ViewportContent,
  ViewportCutPolygon,
  ViewportHatchPattern,
  ViewportLineType,
  ViewportOptions,
  ViewportPen,
  ViewportPlanArea,
  ViewportPlanLine,
  ViewportScene,
} from "./ViewportTypes";

/** The render orders of the roles, from the lowest to the highest. */
const BACKGROUND_ORDER = 0;
const FOREGROUND_ORDER = 0.25;
const PICK_ORDER = 0.5;
const LINE_ORDER = 0.75;
/**
 * Added to the render order of the tint and the lines of a highlighted component in the plan:
 * they are drawn after every part of the others (0 to 0.75), also of an original its pasted
 * copy lies exactly on (#426), and still before the preview (2).
 */
const HIGHLIGHTED_ORDER = 1;

/** The Hatch Pattern the scene brings along for a dot of a symbol, no hatch of a cut area. */
const SOLID_FILL = "builtin:solid";

const NO_TRIANGLES: FaceTriangles = { anchor: [0, 0], positions: [], indices: [], firstVertex: 0 };

/** What the floor plan is drawn with beside its scene; none of it is part of a Plan Key. */
export interface PlanStyle extends PenView {
  readonly comparison: ComparisonColouring | null;
}

/**
 * What a buffer of the floor plan draws of the storey: the backgrounds of its cut areas, all solid
 * fills and hatches (`"fill"`), all lines, and over them, of the highlighted components alone, the
 * areas a click hits (`"pick"`) and the lines again (`"highlight"`).
 */
export type PlanRole = "background" | "fill" | "line" | "pick" | "highlight";

/** The entries of the tables of a scene by the names its pieces use. */
interface PlanTables {
  readonly pens: ReadonlyMap<number, ViewportPen>;
  readonly patterns: ReadonlyMap<string, ViewportHatchPattern>;
  readonly lineTypes: ReadonlyMap<string, ViewportLineType>;
}

/** Where the pieces of a component stand in the lists of the scene, in their order. */
interface PlanPlaces {
  readonly areas: number[];
  /** Which of all cut polygons of the component each of {@link areas} is. */
  readonly fills: number[];
  readonly outlines: number[];
  readonly lines: number[];
}

/** A component of the floor plan with all that is drawn of it, which lies in the buffers. */
interface PlanComponent {
  readonly entityId: string;
  readonly planKey: string | undefined;
  /** The backgrounds of its cut areas, as far as they have one. */
  readonly backgrounds: Block<PlanBackground>;
  /** The index of each background among the {@link PlanPlaces.areas}. */
  readonly backgroundAreas: readonly number[];
  /** The solid fills and hatches of its cut areas. */
  readonly areas: Block<PlanArea>;
  /** The areas a click hits: those inside its outlines. */
  readonly picks: Block<PlanFace>;
  /** Its lines, or its outlines drawn as such. */
  readonly lines: Block<PlanLine>;
  /** Where all these stand in the lists of the scene. */
  places: PlanPlaces;
  /** The colour it was last drawn in, `null`: those of its pens; `undefined` before. */
  tint: string | null | undefined;
  /** Whether it was last drawn in the Compare Mode, whose colours go before a fill. */
  compared: boolean;
  /** Its outlines as the preview moves them; `null` until it does. */
  moved: PreviewOutline | null;
}

/**
 * The floor plan's cut as things of three.js (#625, ADR 0024). Everything of a role in the storey
 * lies in one buffer ({@link StoreyBuffer}), drawn with one call: the backgrounds of the cut
 * polygons, over them their solid fills and hatches, over these the outlines in their pens (the
 * lines instead where the scene has `lines`, dashed in their Line Types). What is highlighted is
 * drawn over all of it again: the lines, and as a tint the areas a click hits, which are not drawn
 * otherwise.
 *
 * It keeps the ranges of a component as long as its Plan Key stays the same, so a new scene writes
 * only what is new. What the key does not cover is brought up to date on what there is:
 * - its colour in the Compare Mode, also in the place of a fill: another look, no geometry,
 * - the zoom, thin lines and another paper scale, for widths, dashes and hatches alike: values and
 *   tables of the shaders,
 * - its place among the other components: the index of each buffer,
 * - the highlight: an index of its own, the drawing stays as it is.
 *
 * A scene without anything to draw, e.g. before its answer is there, only hides the buffers (#665):
 * the next scene finds what it has in common with the one before.
 *
 * It holds on to the scene it shows and never changes it.
 */
export class PlanShapes {
  readonly #planGeometryOf: NonNullable<ViewportOptions["planGeometryOf"]>;
  /** The colour of a pen the scene does not have. */
  readonly #penFallbackColour: string;
  readonly #origin: PlanOrigin;
  readonly #layer: PlanLayer;
  readonly #pens: PenUniforms;
  readonly #faceMaterials: FaceMaterials;
  readonly #areaMaterials: AreaMaterials;
  readonly #lineMaterials: LineMaterials;
  readonly #backgrounds: StoreyBuffer<PlanBackground, keyof typeof BACKGROUND_LAYOUT.geometry>;
  readonly #areas: StoreyBuffer<PlanArea, keyof typeof AREA_LAYOUT.geometry>;
  readonly #picks: StoreyBuffer<PlanFace, keyof typeof PICK_LAYOUT.geometry>;
  readonly #lines: StoreyBuffer<PlanLine, keyof typeof LINE_LAYOUT.geometry>;
  #scene: ViewportScene | null = null;
  #tables: PlanTables = { pens: new Map(), patterns: new Map(), lineTypes: new Map() };
  /** Whether the outlines are drawn as lines, as the scene has no `lines`. */
  #outlinesAsLines = false;
  /** The fill of each component that has one of its own (#590). */
  #fills: ReadonlyMap<string, string> = new Map();
  #components = new Map<string, PlanComponent>();
  /** The components shown last while the scene has none: their buffers wait for the next one. */
  #waiting = new Map<string, PlanComponent>();
  #highlighted: ReadonlySet<string> = new Set();
  /** What the scene is drawn with. */
  #style: PlanStyle | null = null;
  #content: ViewportContent["plan"] = null;

  /**
   * Draws into {@link buffers}, with the triangles `planGeometryOf` gives, see
   * {@link ViewportOptions.planGeometryOf}. It leads `origin` and sets `pens`, which everything
   * else of the plan shares.
   */
  constructor(
    { origin, pens }: { readonly origin: PlanOrigin; readonly pens: PenUniforms },
    planGeometryOf: ViewportOptions["planGeometryOf"],
    colours: {
      /** The tint of a highlighted component. */
      readonly highlightFill: string;
      /** Its lines. */
      readonly highlightLine: string;
      /** The colour of a pen the scene does not have. */
      readonly penFallback: string;
    },
  ) {
    this.#origin = origin;
    this.#layer = origin.layer("planBuffers");
    this.#pens = pens;
    this.#areaMaterials = new AreaMaterials(pens);
    this.#planGeometryOf = planGeometryOf ?? (() => undefined);
    this.#penFallbackColour = colours.penFallback;
    this.#faceMaterials = new FaceMaterials(colours.highlightFill);
    this.#lineMaterials = new LineMaterials(this.#pens, colours.highlightLine);
    const mesh = (name: string, role: PlanRole, material: Material, order: number) => ({
      name,
      role,
      material,
      order,
    });
    this.#backgrounds = new StoreyBuffer(BACKGROUND_LAYOUT, this.#layer, {
      drawn: mesh("backgrounds", "background", this.#faceMaterials.drawn, BACKGROUND_ORDER),
    });
    this.#areas = new StoreyBuffer(AREA_LAYOUT, this.#layer, {
      drawn: mesh("areas", "fill", this.#areaMaterials.drawn, FOREGROUND_ORDER),
    });
    this.#picks = new StoreyBuffer(PICK_LAYOUT, this.#layer, {
      highlighted: mesh(
        "highlightedAreas",
        "pick",
        this.#faceMaterials.highlighted,
        PICK_ORDER + HIGHLIGHTED_ORDER,
      ),
    });
    this.#lines = new StoreyBuffer(LINE_LAYOUT, this.#layer, {
      drawn: mesh("lines", "line", this.#lineMaterials.drawn, LINE_ORDER),
      highlighted: mesh(
        "highlightedLines",
        "highlight",
        this.#lineMaterials.highlighted,
        LINE_ORDER + HIGHLIGHTED_ORDER,
      ),
    });
  }

  /** What draws the buffers of the storey, for the scene of three.js. */
  get buffers(): Group {
    return this.#layer.group;
  }

  /** What a click can hit, in the order of the scene. */
  get bodies(): HitBody[] {
    return (this.#scene?.outlines ?? []).map(({ entityId, points }) => ({
      entityId,
      points,
    }));
  }

  /** The IDs of the components it draws, in the order of the scene. */
  get entityIds(): string[] {
    return [...this.#components.keys()];
  }

  /**
   * The box around the outlines of the components with the IDs `entityIds`, without them of all;
   * the width of the pens does not count.
   */
  boxOf(entityIds?: ReadonlySet<string>): Box3 {
    const box = new Box3();
    const corner = new Vector3();
    for (const { entityId, points } of this.#scene?.outlines ?? []) {
      if (entityIds === undefined || entityIds.has(entityId)) {
        points.forEach(([x, y]) => box.expandByPoint(corner.set(x, y, 0)));
      }
    }
    return box;
  }

  /**
   * The outlines of the components with the IDs `entityIds` as thin lines for the preview to move,
   * in the order of the scene; they last until their component changes or goes.
   */
  outlinesOf(entityIds: ReadonlySet<string>): PreviewOutline[] {
    return [...this.#components.values()]
      .filter(({ entityId, places }) => entityIds.has(entityId) && places.outlines.length > 0)
      .map((component) => (component.moved ??= this.#movedOf(component)));
  }

  /** Shows `scene` in `style` instead of the previous one, writing only what is new. */
  show(scene: ViewportScene, style: PlanStyle): void {
    const before = this.#components.size > 0 ? this.#components : this.#waiting;
    this.#layer.group.visible = !isEmpty(scene);
    if (isEmpty(scene)) {
      this.#scene = scene;
      this.#components = new Map();
      this.#waiting = before;
      this.#origin.follow(null);
      this.#setStyle(style);
      return;
    }
    this.#waiting = new Map();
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
    this.#origin.follow(
      middleOf(
        [...scene.outlines, ...(scene.lines ?? []), ...(scene.cutPolygons ?? [])].map(
          ({ points }) => points,
        ),
      ),
    );
    this.#areaMaterials.setPatterns(scene.hatchPatterns ?? []);
    this.#lineMaterials.setLineTypes(scene.lineTypes ?? []);
    const keys = new Map((scene.planKeys ?? []).map((entry) => [entry.entityId, entry]));
    this.#components = new Map();
    for (const [entityId, places] of this.#placesOf(scene)) {
      const key = keys.get(entityId);
      const planKey = key?.planKey;
      let component = before.get(entityId);
      if (
        component !== undefined &&
        sameRules &&
        planKey !== undefined &&
        component.planKey === planKey
      ) {
        before.delete(entityId);
      } else {
        const geometryKey = key?.geometryKey ?? null;
        const triangles = trianglesFrom(
          geometryKey === null ? undefined : this.#planGeometryOf(geometryKey),
        );
        component = this.#build(scene, entityId, planKey, places, triangles);
      }
      component.places = places;
      this.#components.set(entityId, component);
    }
    for (const gone of before.values()) {
      free(gone);
    }
    this.#update(scene, style);
    const components = [...this.#components.values()];
    showIn(
      this.#backgrounds,
      components.map(({ backgrounds, backgroundAreas, places }) => [
        backgrounds,
        backgroundAreas.map((area) => places.areas[area]),
      ]),
    );
    showIn(this.#areas, components.map(({ areas, places }) => [areas, places.areas]));
    showIn(this.#picks, components.map(({ picks, places }) => [picks, places.outlines]));
    showIn(this.#lines, components.map(({ lines, places }) => [lines, places.lines]));
    this.#highlight();
  }

  /**
   * Draws the scene it shows in `style`. Another zoom, paper scale or thin lines only set values and
   * tables of the shaders, whatever the size of the scene.
   */
  draw(style: PlanStyle): void {
    // Without a scene, what lies beside it is drawn with them all the same.
    this.#pens.set(style);
    if (this.#scene === null) {
      return;
    }
    if (this.#style !== null && this.#style.comparison === style.comparison) {
      this.#setStyle(style);
    } else {
      this.#update(this.#scene, style);
    }
  }

  /**
   * Draws the components with the IDs `ids` highlighted, also those of later scenes. The buffers of
   * the drawing and the order in it stay as they are.
   */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = ids;
    this.#highlight();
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

  /** Removes the scene and frees the resources of three.js. */
  dispose(): void {
    this.#components.forEach(free);
    this.#components.clear();
    this.#waiting.forEach(free);
    this.#waiting.clear();
    this.#backgrounds.clear();
    this.#areas.clear();
    this.#picks.clear();
    this.#lines.clear();
    this.#scene = null;
    this.#style = null;
    this.#content = null;
    this.#faceMaterials.dispose();
    this.#areaMaterials.dispose();
    this.#lineMaterials.dispose();
  }

  /**
   * The places of the pieces of each component drawn, the components in the order in which the
   * cut polygons, then the outlines and then the lines first name them.
   */
  #placesOf(scene: ViewportScene): Map<string, PlanPlaces> {
    const byId = new Map<string, PlanPlaces>();
    const placesOf = (entityId: string): PlanPlaces => {
      let places = byId.get(entityId);
      if (places === undefined) {
        places = { areas: [], fills: [], outlines: [], lines: [] };
        byId.set(entityId, places);
      }
      return places;
    };
    const fills = new Map<string, number>();
    scene.cutPolygons?.forEach((polygon, index) => {
      const { entityId, hatchPatternId } = polygon;
      const fill = fills.get(entityId) ?? 0;
      fills.set(entityId, fill + 1);
      if (this.#tables.patterns.has(hatchPatternId) || this.#fillOf(polygon) !== null) {
        const places = placesOf(entityId);
        places.areas.push(index);
        places.fills.push(fill);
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
  #linesOf(scene: ViewportScene) {
    return this.#outlinesAsLines ? scene.outlines : (scene.lines ?? []);
  }

  /**
   * What is drawn of the component `entityId` of `scene`, whose faces have `triangles`; its
   * backgrounds in their pens, all else still without a colour.
   */
  #build(
    scene: ViewportScene,
    entityId: string,
    planKey: string | undefined,
    places: PlanPlaces,
    triangles: ComponentTriangles,
  ): PlanComponent {
    const polygons = places.areas.map((index) => scene.cutPolygons![index]);
    const fills = polygons.map(({ points }, area) =>
      triangles("fills", places.fills[area], points),
    );
    const backgroundAreas = polygons.flatMap((polygon, area) =>
      polygon.backgroundPen === null || this.#fillOf(polygon) !== null ? [] : [area],
    );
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
      backgrounds: {
        items: backgroundAreas.map((area) => ({
          triangles: fills[area],
          look: {
            color: this.#colourOf(polygons[area].backgroundPen!),
            opacity: 1,
            penWidth: 0,
            row: 0,
          },
        })),
      },
      backgroundAreas,
      areas: { items: polygons.map((polygon, area) => this.#areaOf(polygon, fills[area])) },
      picks: {
        items: places.outlines.map((index, outline) => ({
          triangles: triangles("outlines", outline, scene.outlines[index].points),
        })),
      },
      lines: { items: lines },
      places,
      tint: undefined,
      compared: false,
      moved: null,
    };
  }

  /**
   * The fill of an Override-Regel, the solid fill or the hatch of `polygon` on `triangles`, still
   * without its colour.
   */
  #areaOf(polygon: ViewportCutPolygon, triangles: FaceTriangles): PlanArea {
    const { hatchPatternId, foregroundPen } = polygon;
    const orientation = polygon.hatchOrientation ?? GLOBAL_HATCH_ORIENTATION;
    if (this.#fillOf(polygon) !== null) {
      const look = { color: this.#penFallbackColour, opacity: 1, penWidth: 0, row: SOLID };
      return { triangles, orientation, look };
    }
    const { kind, opacity } = this.#tables.patterns.get(hatchPatternId)!;
    // On axes that lie on one line a hatch has no lines.
    const drawn = kind === "solid" || patternAxes(orientation) !== null;
    return {
      triangles: drawn ? triangles : NO_TRIANGLES,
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
    this.#areaMaterials.setView({ paperScale: style.paperScale, origin: this.#layer.at });
  }

  /** Brings all components of `scene` up to date with `style`. */
  #update(scene: ViewportScene, style: PlanStyle): void {
    this.#setStyle(style);
    const tintOf = tintsOf(scene, style.comparison);
    const compared = style.comparison !== null;
    for (const component of this.#components.values()) {
      const tint = tintOf(component.entityId);
      if (component.tint !== tint || component.compared !== compared) {
        component.tint = tint;
        component.compared = compared;
        this.#tint(scene, component);
      }
    }
  }

  #colourOf(pen: number): string {
    return this.#tables.pens.get(pen)?.color ?? this.#penFallbackColour;
  }

  /**
   * Draws `component` in its tint or, without one, in the colours of its pens; its backgrounds
   * stay in those. A fill keeps its own colour but in the Compare Mode, where that of what was done
   * to the component goes before.
   */
  #tint(scene: ViewportScene, component: PlanComponent): void {
    const { areas, lines, places, compared } = component;
    const tint = component.tint ?? null;
    areas.items.forEach((area, index) => {
      const polygon = scene.cutPolygons![places.areas[index]];
      const fill = this.#fillOf(polygon);
      const color =
        fill !== null && !compared ? fill : (tint ?? fill ?? this.#colourOf(polygon.foregroundPen));
      area.look = { ...area.look, color };
    });
    this.#areas.paint(areas);
    const linesInScene = this.#linesOf(scene);
    lines.items.forEach((line, index) => {
      const { pen } = linesInScene[places.lines[index]];
      line.look = { ...line.look, color: tint ?? this.#colourOf(pen) };
    });
    this.#lines.paint(lines);
  }

  #movedOf({ places }: PlanComponent): PreviewOutline {
    const rings = places.outlines.map((place) => this.#scene!.outlines[place].points);
    // From a corner of its own, so that f32 is exact enough wherever the component lies.
    const at = rings[0][0] ?? [0, 0];
    return { geometry: hairlineOf(rings, at), at };
  }

  /** Has the overlay draw the highlighted components. */
  #highlight(): void {
    const components = [...this.#components.values()].filter(({ entityId }) =>
      this.#highlighted.has(entityId),
    );
    this.#picks.highlight(new Set(components.map(({ picks }) => picks)));
    this.#lines.highlight(new Set(components.map(({ lines }) => lines)));
  }

  #contentOf(scene: ViewportScene): NonNullable<ViewportContent["plan"]> {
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
        const polygon = scene.cutPolygons![place];
        const { hatchPatternId, backgroundPen, foregroundPen } = polygon;
        const filled = this.#fillOf(polygon) !== null;
        const pattern = this.#tables.patterns.get(hatchPatternId);
        const hatch = filled || pattern?.kind !== "lines" ? null : pattern;
        areas.push([
          place,
          {
            entityId,
            hatchPatternId,
            background: backgroundPen === null || filled ? null : this.#colourOf(backgroundPen),
            foreground: look.color,
            opacity: look.opacity,
            spacings:
              hatch === null
                ? []
                : hatch.lines.map(({ spacing }) => hatchLength(spacing, hatch.scale, paperScale)),
            width: hatch === null ? null : widthOf(foregroundPen),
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
}

/** Shows `blocks` in `buffer`, each item in the order of its place in the scene. */
function showIn<Item extends PlanFace | PlanLine, Name extends string>(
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
  scene: ViewportScene,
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

/** Whether `scene` has nothing to draw. */
function isEmpty({ outlines, lines, cutPolygons }: ViewportScene): boolean {
  return outlines.length === 0 && !lines?.length && !cutPolygons?.length;
}

/** Frees the geometry of `component` outside the buffers. */
function free({ moved }: PlanComponent): void {
  moved?.geometry.dispose();
}

/** The edges of the closed outlines `rings` as thin lines in the plane z = 0, from `from` on. */
function hairlineOf(
  rings: readonly (readonly PlanCoordinates[])[],
  from: PlanCoordinates,
): BufferGeometry {
  return new BufferGeometry().setFromPoints(
    rings
      .flatMap(edges)
      .flatMap((segment) => segment.map(([x, y]) => new Vector3(x - from[0], y - from[1], 0))),
  );
}
