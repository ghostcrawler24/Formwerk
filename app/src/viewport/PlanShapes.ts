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
  isGlobal,
  LINE_LAYOUT,
  LineMaterials,
  type Look,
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

/**
 * How many components, or earlier forms of one, stay in the buffers without being shown, those
 * shown last: enough for a filter or a Layer of a large storey to come back without any geometry.
 */
const MAX_UNSHOWN = 5000;

/** The look of what was never drawn yet. */
const NO_LOOK: Look = { color: "#000000", opacity: 1, penWidth: 0, row: SOLID };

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
  /** Of all its cut polygons, also those of which nothing is drawn. */
  readonly areas: number[];
  readonly outlines: number[];
  readonly lines: number[];
}

/**
 * A component of the floor plan with all that can be drawn of it, which lies in the buffers: its
 * geometry follows from the Plan-Geometrie-Schlüssel alone, the looks from the Plan Key too.
 */
interface PlanComponent {
  readonly entityId: string;
  readonly geometryKey: string | null;
  planKey: string | undefined;
  /** The backgrounds of its cut areas, as far as they have a pen for one. */
  readonly backgrounds: Block<PlanBackground>;
  /** The index of each background among the {@link PlanPlaces.areas}. */
  readonly backgroundAreas: readonly number[];
  /** The solid fills and hatches of all its cut areas. */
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
 * It keeps the ranges of a component as long as its Plan-Geometrie-Schlüssel stays the same, so a
 * new scene writes only what is new, and for a while those of components it does not show
 * ({@link MAX_UNSHOWN}). So another Pen Set or Umbau-Filter writes no geometry (#666). All else is
 * brought up to date on what there is:
 * - another Plan Key: the colours, widths, Line Types and hatches of its pieces, no geometry,
 * - a fill in the place of hatch and background, and its colour in the Compare Mode: another look
 *   and index, no geometry,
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
  /**
   * Those not shown at the moment, by {@link formOf}, the one shown last at the end; all as the
   * buffers are written now.
   */
  readonly #unshown = new Map<string, PlanComponent>();
  /** The components shown last while the scene has none: their buffers wait for the next one. */
  #waiting = new Map<string, PlanComponent>();
  /** The origin the buffers are written from. */
  #writtenAt: PlanCoordinates | null = null;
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
    const outlinesAsLines = (scene.lines ?? null) === null;
    if (outlinesAsLines !== this.#outlinesAsLines) {
      // Other lines, whatever the keys say.
      this.#free();
    }
    this.#waiting = new Map();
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
      const geometryKey = key?.geometryKey ?? null;
      let component = before.get(entityId);
      if (component === undefined || planKey === undefined || component.planKey !== planKey) {
        component = this.#sameForm(scene, entityId, geometryKey, places, component);
        component ??= this.#build(
          scene,
          entityId,
          geometryKey,
          places,
          trianglesFrom(geometryKey === null ? undefined : this.#planGeometryOf(geometryKey)),
        );
        component.planKey = planKey;
        component.tint = undefined;
      }
      if (before.get(entityId) === component) {
        before.delete(entityId);
      }
      component.places = places;
      this.#components.set(entityId, component);
    }
    // It may also have moved for what lies beside while the scene had nothing to draw.
    const written = this.#layer.at === this.#writtenAt;
    this.#writtenAt = this.#layer.at;
    if (!written) {
      // All has to be written anew: nothing would be won with what is not shown.
      this.#unshown.clear();
    }
    before.forEach((gone) => this.#setAside(gone, written));
    this.#update(scene, style);
    const components = [...this.#components.values()];
    const unshown = [...this.#unshown.values()];
    const polygonAt = (place: number) => scene.cutPolygons![place];
    showIn(
      this.#backgrounds,
      components.map(({ backgrounds, backgroundAreas, places }) => [
        backgrounds,
        backgroundAreas
          .map((area) => places.areas[area])
          .map((place) => (this.#showsBackground(polygonAt(place)) ? place : null)),
      ]),
      unshown.map(({ backgrounds }) => backgrounds),
    );
    showIn(
      this.#areas,
      components.map(({ areas, places }) => [
        areas,
        places.areas.map((place) => (this.#draws(polygonAt(place)) ? place : null)),
      ]),
      unshown.map(({ areas }) => areas),
    );
    showIn(
      this.#picks,
      components.map(({ picks, places }) => [picks, places.outlines]),
      unshown.map(({ picks }) => picks),
    );
    showIn(
      this.#lines,
      components.map(({ lines, places }) => [lines, places.lines]),
      unshown.map(({ lines }) => lines),
    );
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
    this.#free();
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

  /** Lets go of all components; the buffers forget them with what is shown next. */
  #free(): void {
    for (const components of [this.#components, this.#waiting]) {
      components.forEach(freePreview);
      components.clear();
    }
    this.#unshown.clear();
  }

  /** Keeps `component`, which the scene does not show like this any more, for when it does. */
  #setAside(component: PlanComponent, written: boolean): void {
    freePreview(component);
    const { entityId, geometryKey } = component;
    if (!written || geometryKey === null) {
      return;
    }
    this.#unshown.set(formOf(entityId, geometryKey), component);
    if (this.#unshown.size > MAX_UNSHOWN) {
      const [longest] = this.#unshown.keys();
      this.#unshown.delete(longest);
    }
  }

  /**
   * The component `entityId` with the geometry `geometryKey` as it lies in the buffers: `shown`, as
   * it was shown last, or one set aside, which it is no longer; `undefined` if there is none.
   */
  #sameForm(
    scene: ViewportScene,
    entityId: string,
    geometryKey: string | null,
    { areas }: PlanPlaces,
    shown: PlanComponent | undefined,
  ): PlanComponent | undefined {
    if (geometryKey === null) {
      return undefined;
    }
    const form = formOf(entityId, geometryKey);
    const component = shown?.geometryKey === geometryKey ? shown : this.#unshown.get(form);
    this.#unshown.delete(form);
    // Only which areas have a background is not in the key.
    const backgrounds = backgroundAreasOf(areas.map((place) => scene.cutPolygons![place]));
    return component?.backgroundAreas.join() === backgrounds.join() ? component : undefined;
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
        places = { areas: [], outlines: [], lines: [] };
        byId.set(entityId, places);
      }
      return places;
    };
    scene.cutPolygons?.forEach(({ entityId }, index) => placesOf(entityId).areas.push(index));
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

  /**
   * Whether the cut area `polygon` shows its background: not under a fill, which stands in its
   * place, and without its pattern in the scene nothing of it is drawn.
   */
  #showsBackground(polygon: ViewportCutPolygon): boolean {
    return this.#fillOf(polygon) === null && this.#tables.patterns.has(polygon.hatchPatternId);
  }

  /**
   * Whether the cut area `polygon` has a fill or a hatch: not without its pattern in the scene, and
   * on axes that lie on one line a hatch has no lines.
   */
  #draws(polygon: ViewportCutPolygon): boolean {
    const pattern = this.#tables.patterns.get(polygon.hatchPatternId);
    return (
      this.#fillOf(polygon) !== null ||
      pattern?.kind === "solid" ||
      (pattern !== undefined && patternAxes(orientationOf(polygon)) !== null)
    );
  }

  /** What is drawn in a pen: the lines of `scene`, without any its outlines. */
  #linesOf(scene: ViewportScene) {
    return this.#outlinesAsLines ? scene.outlines : (scene.lines ?? []);
  }

  /**
   * The geometry of the component `entityId` of `scene`, whose faces have `triangles`; still
   * without its looks.
   */
  #build(
    scene: ViewportScene,
    entityId: string,
    geometryKey: string | null,
    places: PlanPlaces,
    triangles: ComponentTriangles,
  ): PlanComponent {
    const polygons = places.areas.map((index) => scene.cutPolygons![index]);
    const fills = polygons.map(({ points }, area) => triangles("fills", area, points));
    const backgroundAreas = backgroundAreasOf(polygons);
    const linesInScene = this.#linesOf(scene);
    return {
      entityId,
      geometryKey,
      planKey: undefined,
      backgrounds: {
        items: backgroundAreas.map((area) => ({ triangles: fills[area], look: NO_LOOK })),
      },
      backgroundAreas,
      areas: {
        items: polygons.map((polygon, area) => ({
          triangles: fills[area],
          orientation: orientationOf(polygon),
          look: NO_LOOK,
        })),
      },
      picks: {
        items: places.outlines.map((index, outline) => ({
          triangles: triangles("outlines", outline, scene.outlines[index].points),
        })),
      },
      lines: {
        items: places.lines.map((index) => {
          const { points } = linesInScene[index];
          return {
            pieces: this.#outlinesAsLines ? edges(points) : polylineSegments(points),
            look: NO_LOOK,
          };
        }),
      },
      places,
      tint: undefined,
      compared: false,
      moved: null,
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
        this.#paint(scene, component);
      }
    }
  }

  #colourOf(pen: number): string {
    return this.#tables.pens.get(pen)?.color ?? this.#penFallbackColour;
  }

  /**
   * Gives `component` its looks from the tables of `scene`: in its tint or, without one, in the
   * colours of its pens; its backgrounds stay in those. Only what looks otherwise is written.
   */
  #paint(scene: ViewportScene, component: PlanComponent): void {
    const { backgrounds, backgroundAreas, areas, lines, places } = component;
    const polygons = places.areas.map((place) => scene.cutPolygons![place]);
    paintIn(this.#backgrounds, backgrounds, (index) => ({
      color: this.#colourOf(polygons[backgroundAreas[index]].backgroundPen!),
      opacity: 1,
      penWidth: 0,
      row: 0,
    }));
    paintIn(this.#areas, areas, (index) => this.#lookOfArea(polygons[index], component));
    const linesInScene = this.#linesOf(scene);
    paintIn(this.#lines, lines, (index) => {
      const { pen, ...piece } = linesInScene[places.lines[index]];
      return {
        color: component.tint ?? this.#colourOf(pen),
        opacity: 1,
        penWidth: this.#tables.pens.get(pen)?.width ?? 0,
        row: this.#lineMaterials.rowOf("lineType" in piece ? piece.lineType : null),
      };
    });
  }

  /**
   * The look of the fill of an Override-Regel, the solid fill or the hatch of `polygon`. A fill of
   * a rule keeps its own colour but in the Compare Mode, where that of what was done to the
   * component goes before.
   */
  #lookOfArea(polygon: ViewportCutPolygon, { tint, compared }: PlanComponent): Look {
    const { hatchPatternId, foregroundPen } = polygon;
    const fill = this.#fillOf(polygon);
    if (fill !== null) {
      return { color: compared ? (tint ?? fill) : fill, opacity: 1, penWidth: 0, row: SOLID };
    }
    return {
      color: tint ?? this.#colourOf(foregroundPen),
      // Without its pattern it is not drawn.
      opacity: (this.#tables.patterns.get(hatchPatternId)?.opacity ?? 0) / 100,
      penWidth: this.#tables.pens.get(foregroundPen)?.width ?? 0,
      row: this.#areaMaterials.rowOf(hatchPatternId, isGlobal(orientationOf(polygon))),
    };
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
        if (!filled && pattern === undefined) {
          return;
        }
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

/** Names a component with the geometry `geometryKey`. */
const formOf = (entityId: string, geometryKey: string) => `${geometryKey} ${entityId}`;

const orientationOf = ({ hatchOrientation }: ViewportCutPolygon) =>
  hatchOrientation ?? GLOBAL_HATCH_ORIENTATION;

/** Which of `polygons` have a background. */
const backgroundAreasOf = (polygons: readonly ViewportCutPolygon[]): number[] =>
  polygons.flatMap(({ backgroundPen }, area) => (backgroundPen === null ? [] : [area]));

/** Gives the items of `block` in `buffer` the looks `lookOf`, writing them only if one changed. */
function paintIn<Item extends { look: Look }, Name extends string>(
  buffer: StoreyBuffer<Item, Name>,
  block: Block<Item>,
  lookOf: (index: number) => Look,
): void {
  let changed = false;
  block.items.forEach((item, index) => {
    const look = lookOf(index);
    const { color, opacity, penWidth, row } = item.look;
    if (
      color !== look.color ||
      opacity !== look.opacity ||
      penWidth !== look.penWidth ||
      row !== look.row
    ) {
      item.look = look;
      changed = true;
    }
  });
  if (changed) {
    buffer.paint(block);
  }
}

/**
 * Shows `blocks` in `buffer`, each item in the order of its place in the scene, one without a place
 * not at all; `unshown` only stay in it.
 */
function showIn<Item extends PlanFace | PlanLine, Name extends string>(
  buffer: StoreyBuffer<Item, Name>,
  blocks: readonly (readonly [Block<Item>, readonly (number | null)[]])[],
  unshown: readonly Block<Item>[],
): void {
  const order: Place<Item>[] = [];
  for (const [block, places] of blocks) {
    places.forEach((place, item) => {
      if (place !== null) {
        order[place] = { block, item };
      }
    });
  }
  buffer.show(
    [...blocks.map(([block]) => block), ...unshown],
    // Without the places of what is not drawn.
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

/** Frees the geometry of `component` outside the buffers, which the preview moves. */
function freePreview(component: PlanComponent): void {
  component.moved?.geometry.dispose();
  component.moved = null;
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
