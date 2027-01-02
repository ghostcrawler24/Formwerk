/**
 * The 3D view of the viewport: shows the display meshes of the whole model perspectively,
 * in one of two display modes (Darstellungsarten). Simply shaded (einfach schattiert),
 * each layer has the colour of its Surface, lit by a soft light from all around and one
 * from the camera. Fully rendered (voll gerendert), each layer has the PBR material of its
 * Surface: the supplied texture by box mapping in the texture size, tinted by the colour,
 * with roughness, metalness and transparency, its emission and, with `textureAlpha`, the
 * transparent pixels of the texture cut out, lit by the sun, which casts shadows on the
 * model and on the ground below it. A new scene builds only the geometry of meshes it did not
 * show yet, by their Mesh Keys ({@link MeshTable}, #621); the edges are the model edges of the
 * data. A component on a Layer shown as wireframe („3D als
 * Drahtmodell“) shows only its edges, in both display modes. Like the floor plan
 * ({@link Viewport}) it is part of the viewport module, the only one that uses three.js,
 * and it talks to the rest of the UI in plain data.
 *
 * The camera orbits around a target: a drag with the primary button turns it around the
 * target, the middle button moves the view, the wheel zooms towards the target. A click
 * reports the component it hits, a double click the component whose settings to open.
 * Editing (moving and the like) happens only in the floor plan; the 3D view reports no
 * drags and no project coordinates. Over it, it draws the pointer of the floor plan with
 * the same {@link PointerLayer} (#276), in px of the view, and the system's hand while a
 * button moves the camera.
 *
 * In the tab *Merge* (#379) it colours the components of a state of the merge by their marks
 * (see {@link ModelViewport.setMarks}) and follows a camera shared with other views
 * ({@link ModelViewport.setCamera}, {@link ModelViewportOptions.onCamera}).
 */

import {
  ACESFilmicToneMapping,
  Box3,
  type BufferGeometry,
  Color,
  DataTexture,
  DirectionalLight,
  Group,
  HemisphereLight,
  LineBasicMaterial,
  LineSegments,
  type Material,
  Mesh,
  MeshLambertMaterial,
  MeshStandardMaterial,
  type Object3D,
  PCFSoftShadowMap,
  PerspectiveCamera,
  PlaneGeometry,
  RepeatWrapping,
  RGBAFormat,
  ShadowMaterial,
  SRGBColorSpace,
  Raycaster,
  Scene,
  Sphere,
  type Texture,
  Vector2,
  Vector3,
  type WebGLRenderer,
} from "three";

import {
  frameRendered,
  measured,
  PROFILE_MEASURES,
  takeUnshown,
  type SentCommand,
} from "../profile";
import { arrange } from "./Arrange";
import {
  BUILTIN_TEXTURE_PIXELS,
  builtinTextureName,
  builtinTexturePixels,
} from "./BuiltinTextures";
import {
  markColours,
  type MarkColours,
  MarkMaterials,
  type ViewportDrawnMark,
  type ViewportMark,
  type ViewportMarks,
} from "./Marks";
import {
  comparisonColouring,
  type ComparisonColouring,
  type ViewportCompareColours,
  type ViewportComparisonContent,
  type ViewportModelComparison,
} from "./Comparison";
import { componentsOf } from "./MeshOwners";
import {
  cornersOf,
  hasFace,
  ownersOf,
  piecesOf,
} from "./MeshParts";
import { type BuiltMesh, MeshTable, type ModelGeometry } from "./MeshTable";
import { createRenderer } from "./Viewport";
import {
  ProposedShapes,
  type ViewportProposal,
  type ViewportProposedComponent,
} from "./Proposed";
import { PointerLayer } from "./PointerLayer";
import type {
  ViewportMesh,
  ViewportMeshPart,
  ViewportPointerShape,
  ViewportPointerStyle,
} from "./ViewportTypes";

/**
 * A display mesh of the 3D view: a {@link ViewportMesh} with the layer it shows and the ID of
 * its Surface. Its geometry comes from {@link ModelViewportOptions.geometryOf} by its Mesh Key. A
 * `SceneMesh` of `BackendClient` is one.
 */
export interface ModelMesh extends ViewportMesh {
  /** Index of the layer of the component; left out: 0. */
  readonly layerIndex?: number;
  /**
   * ID of the Surface the layer shows (see {@link ModelScene.surfaces}); `null`: none. Faces in
   * groups show those of their groups (#187).
   */
  readonly surfaceId?: string | null;
  /**
   * Whether the component lies on a Layer shown as wireframe („3D als Drahtmodell“): then
   * only its edges are drawn, in both display modes; left out: no.
   */
  readonly wireframe?: boolean;
}

/**
 * A Surface as the 3D view needs it: its colour, and for the display mode „rendered“ its
 * material. A `SceneSurface` of `BackendClient` is one. A value left out renders matt,
 * opaque, not metallic and without texture.
 */
export interface ModelSurface {
  readonly id: string;
  /** Colour as `#rrggbb`. */
  readonly color: string;
  /** Supplied texture as `builtin:<name>`; `null`: none. */
  readonly texture?: string | null;
  /** Width and height one repetition of the texture covers, in metres; left out: 1 × 1. */
  readonly textureSize?: readonly [number, number];
  /** Roughness 0–1; left out: 1. */
  readonly roughness?: number;
  /** Metalness 0–1; left out: 0. */
  readonly metalness?: number;
  /** Transparency from 0 (opaque) to 1; left out: 0. */
  readonly transparency?: number;
  /** Whether the alpha of the texture makes its pixels transparent; left out: no. */
  readonly textureAlpha?: boolean;
  /** How the Surface glows, colour `#rrggbb` and strength; `null` or left out: not. */
  readonly emission?: ModelEmission | null;
}

/** The glow of a Surface: its colour as `#rrggbb` and its strength; 0 does not glow. */
export interface ModelEmission {
  readonly color: string;
  readonly strength: number;
}

/**
 * How the 3D view draws: `"shaded"` simply shaded in the colour of the Surfaces,
 * `"rendered"` fully rendered with the PBR material of the Surfaces, light and shadows.
 */
export type ModelDisplayMode = "shaded" | "rendered";

/** The PBR material of a layer when fully rendered, as plain data. */
export interface ModelMaterialContent {
  /** Name of the supplied texture it shows; `null`: none (also for an unknown name). */
  readonly texture: string | null;
  /** Width and height one repetition of the texture covers, in metres. */
  readonly textureSize: readonly [number, number];
  readonly roughness: number;
  readonly metalness: number;
  /** 1 − transparency. */
  readonly opacity: number;
  /** How it glows; `null`: not, also for an emission of strength 0. */
  readonly emission: ModelEmission | null;
  /**
   * Whether the transparent pixels of its texture are cut out: `textureAlpha` with a texture
   * it shows.
   */
  readonly textureAlpha: boolean;
}

/**
 * What the 3D view shows: display meshes in project coordinates, e.g. those of all
 * Storeys, and the Surfaces they name. An `AllStoreysScene` of `BackendClient` is one.
 */
export interface ModelScene {
  readonly meshes: readonly ModelMesh[];
  readonly surfaces: readonly ModelSurface[];
}

/**
 * Where the camera of the 3D view stands: the point it looks at, how far away and from which
 * direction (#379), e.g. to share it between views.
 */
export interface ModelCamera {
  /** The point the camera looks at, in project coordinates (metres). */
  readonly target: readonly [number, number, number];
  /** How far the camera stands from the target, in metres. */
  readonly distance: number;
  /** Angle around Z from the x axis, in radians. */
  readonly azimuth: number;
  /** Angle above the plan, in radians. */
  readonly elevation: number;
}

/** What a click in the 3D view hits. */
export interface ModelHit {
  /** The component, as {@link ModelViewportOptions.onPick} names it. */
  readonly entityId: string;
  /** The group of its mesh there, e.g. `frame` of a window; `null` for a mesh without groups. */
  readonly meshGroup: string | null;
}

export interface ModelViewportOptions {
  /** As {@link ViewportOptions.renderer}: `"none"` draws nothing, e.g. in jsdom. */
  readonly renderer?: "webgl" | "none";
  /**
   * The geometry under a Mesh Key with its model edges, e.g. from the mesh store of the UI
   * (#620). Asked when the view first shows a mesh with the key; for `undefined`, it has none,
   * the view draws nothing of the mesh and asks again with the next scene.
   */
  readonly geometryOf: (meshKey: string) => ModelGeometry | undefined;
  /**
   * A click with the primary button that is no drag: the ID of the component it hits, the
   * nearest to the camera, or `null` beside every component; and whether Shift was held. On the
   * faces of a promoted detail that is the detail, on the others of its opening the opening
   * (#646).
   */
  readonly onPick?: (entityId: string | null, modifiers: { readonly shift: boolean }) => void;
  /**
   * A right click at the point `at` of the window: what it hits, `null` beside every component.
   * The browser's own menu does not open.
   */
  readonly onContextPick?: (
    hit: ModelHit | null,
    at: { readonly x: number; readonly y: number },
  ) => void;
  /** A double click on the component `entityId`, e.g. to open its settings. */
  readonly onOpen?: (entityId: string) => void;
  /**
   * The camera moved: turned, moved or zoomed by the pointer, or by {@link
   * ModelViewport.showAll} or {@link ModelViewport.reveal}; not by {@link
   * ModelViewport.setCamera} (#379).
   */
  readonly onCamera?: (camera: ModelCamera) => void;
}

/** What the 3D view shows, as plain data, for tests, which see neither WebGL nor the picture. */
export interface ModelViewportContent {
  /** How the camera projects: always perspectively. */
  readonly projection: "perspective";
  /** The display mode, see {@link ModelViewport.setDisplayMode}. */
  readonly displayMode: ModelDisplayMode;
  /** Whether the model casts shadows: only when fully rendered. */
  readonly shadows: boolean;
  /**
   * The IDs of the shown components, one object per ID, in the order of the scene, each with the
   * promoted details in it (#646) after it.
   */
  readonly objectIds: readonly string[];
  /**
   * The IDs of the shown components that are drawn highlighted, in the order of the scene; with
   * an opening its promoted details.
   */
  readonly highlightedIds: readonly string[];
  /**
   * The components of the preview of an open AI Change Set (#223, see
   * {@link ModelViewport.setProposed}), each once with what it proposes; `[]` without one.
   */
  readonly proposed: readonly ViewportProposedComponent[];
  /**
   * The marks of a state of a merge (#379, see {@link ModelViewport.setMarks}), in their
   * order; `[]` without them.
   */
  readonly marks: readonly ViewportDrawnMark[];
  /** The IDs of the deleted components it draws from the marks, each once, in their order. */
  readonly deletedIds: readonly string[];
  /**
   * What it draws of the Compare Mode (#390, see {@link ModelViewport.setComparison}); `null`
   * without one.
   */
  readonly comparison: ViewportComparisonContent | null;
  /** Each shown mesh with the colour it is shaded in, in the order of the scene. */
  readonly layers: readonly {
    readonly entityId: string;
    readonly layerIndex: number;
    readonly color: string;
    /**
     * In the Compare Mode (#390) the colour it is drawn in, `#rrggbb`, unless it is
     * highlighted; left out otherwise.
     */
    readonly compared?: string;
    /** Its PBR material when fully rendered; left out when simply shaded. */
    readonly material?: ModelMaterialContent;
    /** Whether its faces are drawn: unless it is a wireframe (see {@link ModelMesh.wireframe}). */
    readonly faces: boolean;
    /** Whether its edges are drawn: when simply shaded, and always as a wireframe. */
    readonly edges: boolean;
    /**
     * Each group of faces of the mesh with the colour and material of its own Surface, in
     * the order of the mesh; left out for a mesh without groups.
     */
    readonly groups?: readonly {
      readonly name: string;
      readonly color: string;
      readonly material?: ModelMaterialContent;
      /**
       * In a mesh with promoted details (#646): the component the group belongs to and the
       * colour it is drawn in now, `#rrggbb`; left out in every other.
       */
      readonly entityId?: string;
      readonly drawn?: string;
    }[];
  }[];
  /**
   * What the view holds of three.js for the scene (#621), with the meshes of the marks, the
   * comparison and the proposal (#622).
   */
  readonly resources: {
    /** How many meshes it has built geometry for so far, from the start of the view. */
    readonly built: number;
    /** The geometry it holds, each once, with the segments of its edges as it draws them. */
    readonly geometries: readonly {
      readonly meshKey: string;
      readonly edges: readonly number[];
    }[];
    /** How many materials it holds for the Surfaces of the scene, in both display modes. */
    readonly materials: number;
  };
  /** Where the camera stands and the point it looks at, in project coordinates (metres). */
  readonly camera: {
    readonly position: readonly [number, number, number];
    readonly target: readonly [number, number, number];
  };
  /**
   * The pointer the view draws, as over the floor plan (#276): `crosshair` or `arrow` (see
   * {@link ModelViewport.setPointerStyle}), `pan` while a button turns or moves the camera;
   * always black, its `point` in px from the top left corner of the view. `null` outside.
   */
  readonly pointer: ViewportPointerShape | null;
}

/** The colour of a layer without a Surface. */
export const MODEL_DEFAULT_COLOR = "#c8c8c8";

/** Opening angle of the camera from top to bottom, in degrees. */
const FIELD_OF_VIEW = 45;
/** A press of the primary button that moves farther than this, in px, orbits. */
const DRAG_PIXELS = 4;
/** Turn per pixel the pointer moves while orbiting, in radians. */
const ORBIT_PER_PIXEL = 0.008;
/** Zoom per pixel the wheel turns: one notch of 100 px comes about 14 % closer. */
const ZOOM_PER_WHEEL_PIXEL = 0.0015;
/** Pixels per line, for a wheel that counts in lines. */
const WHEEL_LINE_PIXELS = 16;
/** The camera keeps at least this far from the target and at most this, in metres. */
const MIN_DISTANCE = 0.1;
const MAX_DISTANCE = 20_000;
/** The camera looks at most this steeply up or down, in radians (just short of 90°). */
const MAX_ELEVATION = (89 * Math.PI) / 180;
/** The share of the view the scene fills after {@link ModelViewport.showAll}. */
const SHOW_ALL_FILL = 0.8;

/** The 3D viewports that have not been disposed, by the element they fill. */
const live = new Map<Element, ModelViewport>();

/**
 * What the 3D viewport in `element` (or `element` itself) shows; `undefined` if there is
 * none in it. For tests.
 */
export function modelViewportContent(element: Element): ModelViewportContent | undefined {
  for (const [host, viewport] of live) {
    if (element.contains(host)) {
      return viewport.content();
    }
  }
  return undefined;
}

/**
 * A 3D viewport filling the element `host`: it puts a `<canvas>` into it and listens to
 * the pointer there. Before anyone moves the view, the camera looks from the south-west and
 * from above at the project origin. Throw it away with {@link dispose}.
 */
export class ModelViewport {
  readonly #host: HTMLElement;
  readonly #options: ModelViewportOptions;
  readonly #canvas: HTMLCanvasElement;
  readonly #renderer: WebGLRenderer | null;
  /** The commands whose scene the next frame draws first (#616). */
  #unshown: SentCommand[] = [];
  readonly #scene = new Scene();
  readonly #camera = new PerspectiveCamera(FIELD_OF_VIEW, 1, 0.1, 1000);
  readonly #raycaster = new Raycaster();
  /** One group per component, named by its ID. */
  readonly #objects = new Group();
  /**
   * The geometry of the shown meshes by their Mesh Keys: those of the scene, of the marks, of the
   * comparison and of the proposal (#622).
   */
  readonly #meshes: MeshTable;
  /** The shown meshes, in the order of the scene. */
  #fills: Fill[] = [];
  /** One material per colour of the Surfaces of the scene, when simply shaded. */
  readonly #materials = new Map<string, MeshLambertMaterial>();
  /** One PBR material per Surface of the scene, by {@link ResolvedSurface.key}, when rendered. */
  readonly #pbrMaterials = new Map<string, MeshStandardMaterial>();
  /** The pictures of the supplied textures, by name, made when first needed. */
  readonly #pictures = new Map<string, Texture>();
  #displayMode: ModelDisplayMode = "shaded";
  readonly #hemisphere = new HemisphereLight(0xffffff, 0x8a8a8a, 2);
  readonly #headlight = new DirectionalLight(0xffffff, 1.2);
  /** The sun of the rendered view, from the south-west and high up; casts the shadows. */
  readonly #sun = new DirectionalLight(0xffffff, 2.5);
  /** The ground below the model, which only shows the shadows on it. */
  readonly #ground = new Mesh(new PlaneGeometry(1, 1), new ShadowMaterial({ opacity: 0.25 }));
  readonly #highlightMaterial: MeshLambertMaterial;
  readonly #edgeMaterial: LineBasicMaterial;
  /** The preview of an open AI Change Set (#223), see {@link setProposed}. */
  readonly #proposed: ProposedShapes;
  #highlighted: ReadonlySet<string> = new Set();
  /** The marks of a state of a merge (#379), see {@link setMarks}. */
  #marks: ViewportMark[] = [];
  /** The materials of the marks in their colours; none without marks. */
  readonly #markMaterials = new MarkMaterials(modelMarkMaterials);
  /** What the marks show deleted, from the common state; never hit by a click. */
  readonly #deleted = new Group();
  /** The geometry of the promoted details among {@link #deleted}, which is its own (#646). */
  #deletedPieces: BufferGeometry[] = [];
  /** The Mesh Keys of {@link #deleted}. */
  readonly #deletedKeys = new Set<string>();
  /** The Compare Mode (#390), see {@link setComparison}, and its materials. */
  #comparison: ComparisonColouring | null = null;
  readonly #comparisonMaterials = new MarkMaterials(comparisonMaterials);

  /** The point the camera looks at and where it stands around it. */
  #target = new Vector3(0, 0, 0);
  #distance = 30;
  /** Angle around Z from the x axis, and above the plan, in radians. */
  #azimuth = (-135 * Math.PI) / 180;
  #elevation = (30 * Math.PI) / 180;
  #width = 0;
  #height = 0;
  #showAllPending = false;
  /** While a button is down: its pointer, which button, where it was last, whether it orbits. */
  #press: {
    pointerId: number;
    button: 0 | 1;
    x: number;
    y: number;
    moved: boolean;
  } | null = null;
  /** After an orbit, the click the browser sends on release is none. */
  #swallowClick = false;
  /** The pointer the view draws itself, the floor plan's (#276), in px of the view. */
  readonly #pointer: PointerLayer;

  readonly #listening = new AbortController();
  readonly #resizeObserver: ResizeObserver | null;
  #frame = 0;

  constructor(host: HTMLElement, options: ModelViewportOptions) {
    this.#host = host;
    this.#options = options;
    this.#meshes = new MeshTable(options.geometryOf);
    this.#canvas = document.createElement("canvas");
    this.#canvas.className = "viewport-canvas";
    host.append(this.#canvas);
    this.#renderer = createRenderer(this.#canvas, options.renderer);
    this.#pointer = new PointerLayer(host, this.#canvas);

    const colour = (variable: string, fallback: string) => {
      const value = getComputedStyle(host).getPropertyValue(variable).trim();
      return new Color(value === "" ? fallback : value);
    };
    this.#renderer?.setClearColor(colour("--panel", "#ffffff"));
    this.#highlightMaterial = new MeshLambertMaterial({ color: colour("--accent-dim", "#8ab8f0") });
    this.#edgeMaterial = new LineBasicMaterial({
      color: colour("--text", "#1d1d1f"),
      transparent: true,
      opacity: 0.35,
    });

    if (this.#renderer !== null) {
      this.#renderer.shadowMap.type = PCFSoftShadowMap;
      this.#renderer.toneMapping = ACESFilmicToneMapping;
    }

    // Soft light from the sky and the ground, and one from the camera; fully rendered, the
    // sun takes over most of the light.
    this.#headlight.position.set(-0.5, 1, 1);
    this.#camera.add(this.#headlight);
    this.#camera.up.set(0, 0, 1);
    this.#sun.castShadow = true;
    this.#sun.shadow.mapSize.set(2048, 2048);
    this.#sun.shadow.bias = -0.0005;
    this.#sun.shadow.normalBias = 0.02;
    this.#ground.receiveShadow = true;
    this.#scene.add(this.#hemisphere, this.#camera, this.#objects, this.#sun, this.#sun.target);
    this.#scene.add(this.#ground);
    this.#proposed = new ProposedShapes(
      this.#meshes,
      colour("--accent", "#0a84ff").getStyle(),
      colour("--dim", "#86868b").getStyle(),
    );
    this.#scene.add(this.#proposed.group);
    this.#scene.add(this.#deleted);
    this.#applyLights();

    this.#listen();
    this.#resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#resize());
    this.#resizeObserver?.observe(host);
    this.#resize();
    live.set(host, this);
  }

  /**
   * Shows `scene` instead of the previous one: one object per component ID, each mesh in
   * the colour of its Surface, each group of faces of a mesh in that of its own (#187). The
   * camera and the highlighted IDs stay as they are, and so does the geometry of every mesh
   * whose Mesh Key the previous scene had: only new ones are built, those gone are freed (#621).
   */
  setScene(scene: ModelScene): void {
    measured(PROFILE_MEASURES.setSceneModel, () => this.#showScene(scene));
    if (this.#renderer !== null) {
      this.#unshown.push(...takeUnshown());
    }
  }

  #showScene(scene: ModelScene): void {
    const surfaces = new Map(
      scene.surfaces.map((surface) => [surface.id, resolveSurface(surface)] as const),
    );
    const surfaceOf = (id: string | null | undefined) => surfaces.get(id ?? "") ?? DEFAULT_SURFACE;
    // What the previous scene shows of each mesh of a component, to show it again.
    const before = new Map<string, Fill[]>();
    for (const fill of this.#fills) {
      const name = `${fill.entityId} ${fill.meshKey}`;
      before.set(name, [...(before.get(name) ?? []), fill]);
    }
    const parts = new Map<string, Object3D[]>();
    this.#fills = scene.meshes.map((mesh) => {
      const { entityId, meshKey } = mesh;
      const built = this.#meshes.get(mesh);
      const shown = before.get(`${entityId} ${meshKey}`)?.shift();
      const shapes = shown?.mesh.geometry === built.faces ? shown : this.#shapesOf(built);
      const siblings = parts.get(entityId) ?? [];
      siblings.push(shapes.mesh, shapes.edges);
      parts.set(entityId, siblings);
      return {
        mesh: shapes.mesh,
        edges: shapes.edges,
        entityId,
        meshKey,
        layerIndex: mesh.layerIndex ?? 0,
        surface: surfaceOf(mesh.surfaceId),
        wireframe: mesh.wireframe ?? false,
        groups: built.groups.map(({ name, surfaceId }) => ({
          name,
          surface: surfaceOf(surfaceId),
        })),
        parts: mesh.parts ?? [],
        built,
      };
    });
    const objects = new Map(this.#objects.children.map((object) => [object.name, object]));
    arrange(
      this.#objects,
      [...parts].map(([entityId, children]) => {
        const object = objects.get(entityId) ?? new Group();
        object.name = entityId;
        arrange(object, children);
        return object;
      }),
    );
    this.#keepMeshes();
    this.#applyMaterials();
    this.#freeMaterials();
    this.#applyLights();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /** Frees the geometry nothing shown uses any more. */
  #keepMeshes(): void {
    this.#meshes.keep(
      new Set([
        ...this.#fills.map(({ meshKey }) => meshKey),
        ...this.#deletedKeys,
        ...this.#proposed.meshKeys,
      ]),
    );
  }

  /** The faces and the edges of `built` as objects to add to a component. */
  #shapesOf(built: BuiltMesh): Pick<Fill, "mesh" | "edges"> {
    // Any shared material, until #applyMaterials gives it its own.
    const mesh = new Mesh(built.faces, this.#highlightMaterial);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    return { mesh, edges: new LineSegments(built.edges, this.#edgeMaterial) };
  }

  /**
   * Draws in the display mode `mode` from now on, also later scenes; the camera stays.
   * The view starts simply shaded.
   */
  setDisplayMode(mode: ModelDisplayMode): void {
    if (mode === this.#displayMode) {
      return;
    }
    this.#displayMode = mode;
    this.#applyMaterials();
    this.#applyLights();
    this.#requestRender();
  }

  /**
   * Chooses the pointer drawn over the view, as over the floor plan (#198, #276): a
   * `crosshair` of two lines across the view through the pointer, or an `arrow`; the system
   * pointer is hidden over it. The view starts with the crosshair.
   */
  setPointerStyle(style: ViewportPointerStyle): void {
    this.#pointer.setStyle(style);
  }

  /**
   * Draws the components with the IDs `ids` highlighted, also in later scenes; an opening with
   * its promoted details, a detail for itself (#646).
   */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = new Set(ids);
    this.#applyMaterials();
    this.#requestRender();
  }

  /**
   * Shows `proposal`, the preview of an open AI Change Set (#223), with the scene instead of
   * the previous one; `null`: none. Created and changed components are drawn in the colour
   * of the highlight, deleted ones as dashed pale edges; a new scene keeps them.
   */
  setProposed(proposal: ViewportProposal | null): void {
    this.#proposed.set(proposal);
    this.#keepMeshes();
    this.#requestRender();
  }

  /**
   * Colours the components by `marks`, those of a state of a merge (#379), instead of the
   * previous ones; `null`: none. As in its floor plan, each component is in the colour of the
   * diff palette for what was done to it, confirmed ones in that of unchanged; the deleted
   * ones, which the scene does not have, are drawn from the meshes of `marks`, translucent,
   * and cannot be clicked. A highlighted component keeps the highlight; a new scene keeps them.
   * A promoted detail has the colour of its own mark, without one that of its opening (#646).
   */
  setMarks(marks: ViewportMarks | null): void {
    this.#marks = marks === null ? [] : marks.marks.map((mark) => ({ ...mark }));
    this.#clearDeleted();
    if (marks === null) {
      this.#markMaterials.dispose();
    } else {
      this.#markMaterials.set(markColours(marks.colours));
    }
    const deleted = new Map(
      this.#marks.filter(({ change }) => change === "deleted").map((mark) => [mark.entityId, mark]),
    );
    for (const mesh of marks?.meshes ?? []) {
      this.#addDeleted(mesh, (entityId) => {
        const mark = deleted.get(entityId);
        return mark === undefined ? null : this.#materialOfMark(mark);
      });
    }
    this.#keepMeshes();
    this.#deleted.updateMatrixWorld();
    this.#applyMaterials();
    this.#requestRender();
  }

  /**
   * Draws the Compare Mode (#390) instead of the previous one; `null`: none. Every component
   * is in `unchanged` but the added ones and the new state of the changed ones, which are in
   * `added`; what was deleted and the old state of what was changed are drawn from the base,
   * translucent in `deleted`, and cannot be clicked. A highlighted component keeps the
   * highlight; a new scene keeps the comparison. A promoted detail is drawn by its own mark,
   * without one by that of its opening (#646). Not for use with {@link setMarks}.
   */
  setComparison(comparison: ViewportModelComparison | null): void {
    // Without one before and after, the deleted components are those of the marks.
    if (comparison === null && this.#comparison === null) {
      return;
    }
    this.#comparison = comparisonColouring(comparison);
    this.#clearDeleted();
    if (comparison === null) {
      this.#comparisonMaterials.dispose();
    } else {
      const { deleted } = this.#comparisonMaterials.set(comparison.colours).fromBase;
      // Only overlaid has a changed component its old state from the base (#394).
      const fromBase = new Set(
        comparison.marks
          .filter(
            ({ change }) =>
              change === "deleted" || (change === "changed" && comparison.changedAsOverlay),
          )
          .map(({ entityId }) => entityId),
      );
      for (const mesh of comparison.baseMeshes) {
        this.#addDeleted(mesh, (entityId) => (fromBase.has(entityId) ? deleted : null));
      }
      this.#deleted.updateMatrixWorld();
    }
    this.#keepMeshes();
    this.#applyMaterials();
    this.#requestRender();
  }

  /** Where the camera stands now, see {@link setCamera}. */
  camera(): ModelCamera {
    return {
      target: [this.#target.x, this.#target.y, this.#target.z],
      distance: this.#distance,
      azimuth: this.#azimuth,
      elevation: this.#elevation,
    };
  }

  /**
   * Puts the camera at `camera`, e.g. that of a coupled view (#379); it is not reported to
   * {@link ModelViewportOptions.onCamera}.
   */
  setCamera(camera: ModelCamera): void {
    this.#showAllPending = false;
    const [x, y, z] = camera.target;
    this.#target = new Vector3(x, y, z);
    this.#distance = clampDistance(camera.distance);
    this.#azimuth = camera.azimuth;
    this.#elevation = Math.min(MAX_ELEVATION, Math.max(-MAX_ELEVATION, camera.elevation));
    this.#updateCamera();
  }

  /**
   * Turns the camera to the target in the middle of the scene and moves it so far away that
   * it sees the whole scene. An empty scene leaves the view as it is; before the element
   * has a size, it waits for one.
   */
  showAll(): void {
    const box = new Box3().setFromObject(this.#objects);
    this.#showAllPending = false;
    if (box.isEmpty()) {
      return;
    }
    if (this.#width === 0 || this.#height === 0) {
      this.#showAllPending = true;
      return;
    }
    const sphere = box.getBoundingSphere(new Sphere());
    this.#target = sphere.center.clone();
    this.#distance = clampDistance(this.#fitDistance(sphere));
    this.#updateCamera();
    this.#reportCamera();
  }

  /**
   * Brings the components `entityIds` into view (#522), also those only the proposal has
   * (see {@link setProposed}): the camera turns to their middle and, from the same direction,
   * moves away as far as it takes to see all of them, never closer; of a promoted detail that is
   * the extent of its own faces (#646). Without one of them in the view, or before the element
   * has a size, the camera stays.
   */
  reveal(entityIds: readonly string[]): void {
    const wanted = new Set(entityIds);
    const box = new Box3();
    for (const object of [...this.#objects.children, ...this.#proposed.group.children]) {
      if (wanted.has(object.name)) {
        box.expandByObject(object);
      }
    }
    for (const { parts, built } of this.#fills) {
      const groups = built.groups.filter(({ name }) =>
        parts.some((part) => wanted.has(part.entityId) && part.groups.includes(name)),
      );
      const positions = built.faces.getAttribute("position");
      for (const corner of cornersOf(built, groups)) {
        box.expandByPoint(new Vector3().fromBufferAttribute(positions, corner));
      }
    }
    if (box.isEmpty() || this.#width === 0 || this.#height === 0) {
      return;
    }
    const sphere = box.getBoundingSphere(new Sphere());
    this.#showAllPending = false;
    this.#target = sphere.center.clone();
    this.#distance = clampDistance(Math.max(this.#distance, this.#fitDistance(sphere)));
    this.#updateCamera();
    this.#reportCamera();
  }

  /** How far away the camera sees the whole of `sphere` around its target. */
  #fitDistance(sphere: Sphere): number {
    const vertical = (FIELD_OF_VIEW * Math.PI) / 180 / 2;
    const horizontal = Math.atan(Math.tan(vertical) * (this.#width / this.#height));
    const radius = Math.max(sphere.radius, MIN_DISTANCE);
    return radius / Math.sin(Math.min(vertical, horizontal)) / SHOW_ALL_FILL;
  }

  content(): ModelViewportContent {
    const vector = (value: Vector3) => [value.x, value.y, value.z] as const;
    const rendered = this.#displayMode === "rendered";
    const details = new Map(
      this.#fills.map(({ entityId, parts }) => [entityId, parts.map((part) => part.entityId)]),
    );
    const shown = this.#objects.children.flatMap(({ name }) =>
      [name, ...(details.get(name) ?? [])].map((id) => ({ id, host: name })),
    );
    return {
      projection: "perspective",
      displayMode: this.#displayMode,
      shadows: rendered,
      objectIds: shown.map(({ id }) => id),
      highlightedIds: shown
        .filter(({ id, host }) => this.#highlighted.has(id) || this.#highlighted.has(host))
        .map(({ id }) => id),
      proposed: this.#proposed.content(),
      marks: this.#marks.map((mark) => {
        const drawn =
          shown.some(({ id }) => id === mark.entityId) ||
          this.#deleted.children.some((object) => object.name === mark.entityId);
        return {
          ...mark,
          colour: drawn ? `#${this.#materialOfMark(mark).color.getHexString()}` : null,
          dashed: false,
        };
      }),
      deletedIds: [...new Set(this.#deleted.children.map((shape) => shape.name))],
      comparison:
        this.#comparison === null
          ? null
          : {
              marks: this.#comparison.marks.map((mark) => ({ ...mark })),
              fromBase: [...new Set(this.#deleted.children.map((shape) => shape.name))],
              baseColour: this.#comparison.colours.deleted,
            },
      layers: this.#fills.map(({ mesh, entityId, layerIndex, surface, edges, groups, parts }) => ({
        entityId,
        layerIndex,
        color: surface.color,
        // In the Compare Mode (#390) the colour the layer is drawn in, unless highlighted.
        ...(this.#comparisonMaterials.groups !== null && mesh.material instanceof MeshLambertMaterial
          ? { compared: `#${mesh.material.color.getHexString()}` }
          : {}),
        ...(rendered ? { material: materialContent(surface) } : {}),
        faces: mesh.visible,
        edges: edges.visible,
        ...(groups.length > 0
          ? {
              groups: groups.map((group, index) => ({
                name: group.name,
                color: group.surface.color,
                ...(rendered ? { material: materialContent(group.surface) } : {}),
                ...(parts.length > 0 && Array.isArray(mesh.material)
                  ? {
                      entityId: ownersOf({ entityId, parts }, [group])[0],
                      drawn: colourOf(mesh.material[index]!),
                    }
                  : {}),
              })),
            }
          : {}),
      })),
      resources: {
        built: this.#meshes.built,
        geometries: [...this.#meshes.meshes].map(([meshKey, { edges }]) => ({
          meshKey,
          edges: Array.from(edges.getAttribute("position").array),
        })),
        materials: this.#materials.size + this.#pbrMaterials.size,
      },
      camera: { position: vector(this.#camera.position), target: vector(this.#target) },
      pointer: this.#pointer.shape(),
    };
  }

  /** Stops listening, frees the resources of three.js and removes the canvas. */
  dispose(): void {
    live.delete(this.#host);
    this.#listening.abort();
    this.#resizeObserver?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#clearObjects();
    this.#clearDeleted();
    this.#comparisonMaterials.dispose();
    this.#highlightMaterial.dispose();
    this.#edgeMaterial.dispose();
    this.#markMaterials.dispose();
    this.#proposed.dispose();
    this.#pictures.clear();
    this.#ground.geometry.dispose();
    this.#ground.material.dispose();
    this.#sun.shadow.dispose();
    this.#renderer?.dispose();
    this.#pointer.dispose();
    this.#canvas.remove();
  }

  #listen(): void {
    const host = this.#host;
    const options = { signal: this.#listening.signal };
    host.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button !== 0 && event.button !== 1) {
          return;
        }
        if (event.button === 1) {
          event.preventDefault();
        }
        this.#swallowClick = false;
        this.#press = {
          pointerId: event.pointerId,
          button: event.button,
          x: event.clientX,
          y: event.clientY,
          moved: false,
        };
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
        this.#pointer.move(this.#viewPoint(event));
        const press = this.#press;
        if (press === null || press.pointerId !== event.pointerId) {
          return;
        }
        const [dx, dy] = [event.clientX - press.x, event.clientY - press.y];
        if (!press.moved) {
          if (Math.hypot(dx, dy) <= DRAG_PIXELS) {
            return;
          }
          press.moved = true;
          this.#showAllPending = false;
          // Keeps the pointer while the view moves, also beyond the element.
          host.setPointerCapture?.(event.pointerId);
          // The system's hand while the camera moves, as when moving the floor plan.
          this.#pointer.setHand("grabbing");
        }
        press.x = event.clientX;
        press.y = event.clientY;
        if (press.button === 0) {
          this.#orbit(dx, dy);
        } else {
          this.#pan(dx, dy);
        }
        this.#reportCamera();
      },
      options,
    );
    const endPress = (event: PointerEvent) => {
      const press = this.#press;
      if (press?.pointerId === event.pointerId) {
        this.#press = null;
        this.#swallowClick = press.moved && press.button === 0;
        if (press.moved) {
          this.#pointer.setHand(null);
        }
      }
    };
    host.addEventListener("pointerup", endPress, options);
    host.addEventListener("pointercancel", endPress, options);
    // Over the bars and overlays of the view, which lie beside it, the system pointer holds.
    host.addEventListener("pointerleave", () => this.#pointer.leave(), options);
    host.addEventListener(
      "click",
      (event) => {
        if (this.#swallowClick) {
          this.#swallowClick = false;
          return;
        }
        if (event.button === 0 && this.#width > 0 && this.#height > 0) {
          this.#options.onPick?.(this.#pick(event), { shift: event.shiftKey });
        }
      },
      options,
    );
    host.addEventListener(
      "contextmenu",
      (event) => {
        event.preventDefault();
        this.#options.onContextPick?.(this.#hit(event), { x: event.clientX, y: event.clientY });
      },
      options,
    );
    host.addEventListener(
      "dblclick",
      (event) => {
        const entityId = event.button === 0 ? this.#pick(event) : null;
        if (entityId !== null) {
          this.#options.onOpen?.(entityId);
        }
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
        this.#showAllPending = false;
        this.#distance = clampDistance(this.#distance * Math.exp(pixels * ZOOM_PER_WHEEL_PIXEL));
        this.#updateCamera();
        this.#reportCamera();
      },
      { ...options, passive: false },
    );
  }

  /** Turns the camera around the target by the pointer's move of `dx`, `dy` px. */
  #orbit(dx: number, dy: number): void {
    this.#azimuth -= dx * ORBIT_PER_PIXEL;
    this.#elevation = Math.min(
      MAX_ELEVATION,
      Math.max(-MAX_ELEVATION, this.#elevation + dy * ORBIT_PER_PIXEL),
    );
    this.#updateCamera();
  }

  /** Moves the view with the pointer by `dx`, `dy` px, in the plane facing the camera. */
  #pan(dx: number, dy: number): void {
    const metresPerPixel =
      (2 * this.#distance * Math.tan((FIELD_OF_VIEW * Math.PI) / 360)) / this.#height;
    const right = new Vector3().setFromMatrixColumn(this.#camera.matrixWorld, 0);
    const up = new Vector3().setFromMatrixColumn(this.#camera.matrixWorld, 1);
    this.#target
      .addScaledVector(right, -dx * metresPerPixel)
      .addScaledVector(up, dy * metresPerPixel);
    this.#updateCamera();
  }

  /** Where the pointer of `event` is in the view, in px from its top left corner. */
  #viewPoint(event: MouseEvent): { x: number; y: number } {
    const box = this.#host.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  /** The ID of the component under the pointer of `event`, the nearest; `null`: none. */
  #pick(event: MouseEvent): string | null {
    return this.#hit(event)?.entityId ?? null;
  }

  /** The same with the group of the mesh there. */
  #hit(event: MouseEvent): ModelHit | null {
    if (this.#width === 0 || this.#height === 0) {
      return null;
    }
    const { x, y } = this.#viewPoint(event);
    const device = new Vector2((x / this.#width) * 2 - 1, 1 - (y / this.#height) * 2);
    this.#raycaster.setFromCamera(device, this.#camera);
    const [hit] = this.#raycaster.intersectObjects(
      this.#fills.map(({ mesh }) => mesh),
      false,
    );
    const fill = this.#fills.find(({ mesh }) => mesh === hit?.object);
    if (fill === undefined) {
      return null;
    }
    const faceIndex = hit?.faceIndex ?? -1;
    const group = fill.built.groups.filter((candidate) => hasFace(candidate, faceIndex));
    return {
      entityId: ownersOf(fill, group)[0] ?? fill.entityId,
      meshGroup: group[0]?.name ?? null,
    };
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

  /** Reports the camera to {@link ModelViewportOptions.onCamera}. */
  #reportCamera(): void {
    this.#options.onCamera?.(this.camera());
  }

  /** Puts the camera at its place around the target, looking at it with Z up. */
  #updateCamera(): void {
    const camera = this.#camera;
    const across = Math.cos(this.#elevation) * this.#distance;
    camera.position.set(
      this.#target.x + across * Math.cos(this.#azimuth),
      this.#target.y + across * Math.sin(this.#azimuth),
      this.#target.z + Math.sin(this.#elevation) * this.#distance,
    );
    camera.lookAt(this.#target);
    camera.aspect = this.#height === 0 ? 1 : this.#width / this.#height;
    camera.near = Math.max(0.01, this.#distance / 1000);
    camera.far = this.#distance * 1000;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    this.#requestRender();
  }

  #requestRender(): void {
    const renderer = this.#renderer;
    if (renderer === null || this.#frame !== 0) {
      return;
    }
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      renderer.render(this.#scene, this.#camera);
      frameRendered(this.#unshown.splice(0));
    });
  }

  /** The material `mark` is drawn in; only with marks. */
  #materialOfMark({ change, confirmed }: ViewportMark): MeshLambertMaterial {
    const materials = this.#markMaterials.groups!;
    return change === "deleted"
      ? materials.deleted[confirmed ? "confirmed" : "deleted"]
      : materials.shown[confirmed ? "confirmed" : change];
  }

  /**
   * Gives every mesh the material of its Surface in the display mode, a mesh with groups of
   * faces one per group, or the highlight to the whole mesh, or else the colour of its mark
   * (#379), and shows the edges only when simply shaded; a wireframe shows only its edges, in
   * both display modes. With promoted details in it (#646) each group of a mesh has the material
   * of the component it belongs to: the highlight and the mark of the detail itself, without
   * them those of its opening.
   */
  #applyMaterials(): void {
    const rendered = this.#displayMode === "rendered";
    const materialOf = (surface: ResolvedSurface) =>
      rendered ? this.#pbrMaterial(surface) : this.#material(surface.color);
    const marks = new Map(this.#marks.map((mark) => [mark.entityId, mark]));
    const comparison = this.#comparisonMaterials.groups?.shown ?? null;
    const changes = new Map(
      (this.#comparison?.marks ?? []).map((mark) => [mark.entityId, mark.change]),
    );
    /** The one material of the component `id` in the mesh of `host`; `null`: its Surfaces. */
    const colouringOf = (id: string, host: string) => {
      if (this.#highlighted.has(id) || this.#highlighted.has(host)) {
        return this.#highlightMaterial;
      }
      if (comparison !== null) {
        const change = changes.get(id) ?? changes.get(host);
        return change === undefined
          ? comparison.unchanged
          : change === "changed" && this.#comparison?.changedAsOverlay === false
            ? comparison.changed
            : comparison.added;
      }
      const mark = marks.get(id) ?? marks.get(host);
      return mark !== undefined && mark.change !== "deleted" ? this.#materialOfMark(mark) : null;
    };
    for (const fill of this.#fills) {
      const { mesh, entityId: id, surface, edges, wireframe, groups, parts } = fill;
      if (parts.length > 0 && groups.length > 0) {
        const owners = ownersOf(fill, groups);
        mesh.material = groups.map(
          (group, index) => colouringOf(owners[index]!, id) ?? materialOf(group.surface),
        );
      } else {
        mesh.material =
          colouringOf(id, id) ??
          (groups.length > 0
            ? groups.map((group) => materialOf(group.surface))
            : materialOf(surface));
      }
      mesh.visible = !wireframe;
      edges.visible = wireframe || !rendered;
    }
  }

  /**
   * Sets the lights and shadows of the display mode: fully rendered, the sun shines from
   * the south-west and high up on the whole scene, and the ground just below it catches its
   * shadows; simply shaded, neither of them.
   */
  #applyLights(): void {
    const rendered = this.#displayMode === "rendered";
    if (this.#renderer !== null && this.#renderer.shadowMap.enabled !== rendered) {
      this.#renderer.shadowMap.enabled = rendered;
      // The materials compile anew with or without shadows.
      for (const material of this.#pbrMaterials.values()) {
        material.needsUpdate = true;
      }
    }
    this.#hemisphere.intensity = rendered ? 0.8 : 2;
    this.#headlight.intensity = rendered ? 0.3 : 1.2;
    this.#sun.visible = rendered;
    this.#ground.visible = false;
    if (!rendered) {
      return;
    }
    const box = new Box3().setFromObject(this.#objects);
    if (box.isEmpty()) {
      return;
    }
    const sphere = box.getBoundingSphere(new Sphere());
    const radius = Math.max(sphere.radius, 1);
    const shadow = this.#sun.shadow.camera;
    this.#sun.target.position.copy(sphere.center);
    this.#sun.position.copy(sphere.center).addScaledVector(SUN_DIRECTION, radius * 2);
    shadow.left = -radius;
    shadow.right = radius;
    shadow.top = radius;
    shadow.bottom = -radius;
    shadow.near = radius * 0.5;
    shadow.far = radius * 4;
    shadow.updateProjectionMatrix();
    this.#ground.position.set(sphere.center.x, sphere.center.y, box.min.z - 0.001);
    this.#ground.scale.set(radius * 6, radius * 6, 1);
    this.#ground.visible = true;
    this.#scene.updateMatrixWorld();
  }

  /** The PBR material of `surface`, made once per Surface of the scene. */
  #pbrMaterial(surface: ResolvedSurface): MeshStandardMaterial {
    let material = this.#pbrMaterials.get(surface.key);
    if (material === undefined) {
      const transparent = surface.transparency > 0;
      const emission = surface.emission;
      material = new MeshStandardMaterial({
        color: new Color(surface.color),
        map: surface.texture === null ? null : this.#texture(surface.texture, surface),
        roughness: surface.roughness,
        metalness: surface.metalness,
        transparent,
        opacity: 1 - surface.transparency,
        // What lies behind a transparent layer stays visible.
        depthWrite: !transparent,
        // The transparent pixels of the texture are cut out, also from the shadow.
        alphaTest: surface.textureAlpha ? 0.5 : 0,
        ...(emission === null
          ? {}
          : { emissive: new Color(emission.color), emissiveIntensity: emission.strength }),
      });
      this.#pbrMaterials.set(surface.key, material);
    }
    return material;
  }

  /**
   * The supplied texture `name` for one material, which frees it: the picture, repeated across
   * the faces in the texture size. The texture coordinates are in metres (see {@link
   * boxMappingUvs}), so the size is up to the texture and not to the geometry.
   */
  #texture(name: string, { textureAlpha, textureSize: [width, height] }: ResolvedSurface): Texture {
    const texture = this.#picture(name, textureAlpha).clone();
    texture.repeat.set(1 / width, 1 / height);
    return texture;
  }

  /**
   * The picture of the supplied texture `name`; with `alpha` its transparent pixels stay
   * transparent, without it every pixel is opaque.
   */
  #picture(name: string, alpha: boolean): Texture {
    const key = alpha ? `${name} alpha` : name;
    let texture = this.#pictures.get(key);
    if (texture === undefined) {
      const pixels = builtinTexturePixels(name);
      if (pixels !== undefined && !alpha) {
        for (let at = 3; at < pixels.length; at += 4) {
          pixels[at] = 255;
        }
      }
      const data = new DataTexture(
        pixels ?? null,
        BUILTIN_TEXTURE_PIXELS,
        BUILTIN_TEXTURE_PIXELS,
        RGBAFormat,
      );
      data.wrapS = RepeatWrapping;
      data.wrapT = RepeatWrapping;
      data.colorSpace = SRGBColorSpace;
      data.generateMipmaps = true;
      data.needsUpdate = true;
      texture = data;
      this.#pictures.set(key, texture);
    }
    return texture;
  }

  #material(color: string): MeshLambertMaterial {
    let material = this.#materials.get(color);
    if (material === undefined) {
      material = new MeshLambertMaterial({ color: new Color(color) });
      this.#materials.set(color, material);
    }
    return material;
  }

  /** Removes the deleted components drawn from the marks or the Compare Mode. */
  #clearDeleted(): void {
    this.#deleted.clear();
    this.#deletedPieces.forEach((geometry) => geometry.dispose());
    this.#deletedPieces = [];
    this.#deletedKeys.clear();
  }

  /**
   * Draws `mesh` with what the marks or the Compare Mode show deleted, each component in it
   * (see {@link piecesOf}) in the material `materialOf` gives it; `null`: not.
   */
  #addDeleted(mesh: ViewportMesh, materialOf: (entityId: string) => Material | null): void {
    if (componentsOf(mesh).every((entityId) => materialOf(entityId) === null)) {
      return;
    }
    // A detail without a colour of its own goes with its opening.
    const colouring = (entityId: string) => materialOf(entityId) ?? materialOf(mesh.entityId);
    const wanted = (entityId: string) => colouring(entityId) !== null;
    for (const piece of piecesOf(mesh, this.#meshes.get(mesh), wanted)) {
      const shape = new Mesh(piece.faces, colouring(piece.entityId)!);
      shape.name = piece.entityId;
      this.#deleted.add(shape);
      if (piece.owned) {
        this.#deletedPieces.push(piece.faces, piece.edges);
      }
    }
    this.#deletedKeys.add(mesh.meshKey);
  }

  /** Frees the materials of Surfaces no mesh of the scene shows any more. */
  #freeMaterials(): void {
    const shown = this.#fills.flatMap(({ surface, groups }) => [
      surface,
      ...groups.map((group) => group.surface),
    ]);
    const colours = new Set(shown.map(({ color }) => color));
    for (const [colour, material] of this.#materials) {
      if (!colours.has(colour)) {
        material.dispose();
        this.#materials.delete(colour);
      }
    }
    const surfaces = new Set(shown.map(({ key }) => key));
    for (const [key, material] of this.#pbrMaterials) {
      if (!surfaces.has(key)) {
        material.map?.dispose();
        material.dispose();
        this.#pbrMaterials.delete(key);
      }
    }
  }

  #clearObjects(): void {
    this.#objects.clear();
    this.#fills = [];
    this.#meshes.keep(new Set());
    this.#freeMaterials();
  }
}

/**
 * A mesh the view shows: its faces, which a click can hit, and its edges, with the layer and the
 * Surface, whether it is a wireframe, and the Surface of each of its groups of faces.
 */
interface Fill {
  readonly mesh: Mesh;
  readonly edges: LineSegments;
  readonly entityId: string;
  readonly meshKey: string;
  readonly layerIndex: number;
  readonly surface: ResolvedSurface;
  readonly wireframe: boolean;
  readonly groups: readonly { readonly name: string; readonly surface: ResolvedSurface }[];
  /** The promoted details among the groups (#646). */
  readonly parts: readonly ViewportMeshPart[];
  /** The geometry it draws. */
  readonly built: BuiltMesh;
}

/** The colour of `material` as `#rrggbb`. */
function colourOf(material: Material): string {
  return `#${(material as MeshLambertMaterial | MeshStandardMaterial).color.getHexString()}`;
}

/** A material in `colour` for a component of the scene. */
function plainMaterial(colour: string): MeshLambertMaterial {
  return new MeshLambertMaterial({ color: new Color(colour) });
}

/** A translucent material in `colour` for a component of another state than the scene's. */
function paleMaterial(colour: string): MeshLambertMaterial {
  return new MeshLambertMaterial({
    color: new Color(colour),
    transparent: true,
    opacity: 0.3,
    depthWrite: false,
  });
}

/** The materials of the marks of a merge in `colours`; deleted components are pale. */
function modelMarkMaterials(colours: MarkColours) {
  return {
    shown: {
      created: plainMaterial(colours.created),
      updated: plainMaterial(colours.updated),
      confirmed: plainMaterial(colours.confirmed),
    },
    deleted: {
      deleted: paleMaterial(colours.deleted),
      confirmed: paleMaterial(colours.confirmed),
    },
  };
}

/** The materials of the Compare Mode in `colours`; what comes from the base is pale. */
function comparisonMaterials(colours: ViewportCompareColours) {
  return {
    shown: {
      unchanged: plainMaterial(colours.unchanged),
      added: plainMaterial(colours.added),
      changed: plainMaterial(colours.changed),
    },
    fromBase: { deleted: paleMaterial(colours.deleted) },
  };
}

/** A Surface with every value filled in and the texture as the name of a known picture. */
interface ResolvedSurface {
  /** The same for two Surfaces that look the same: what one PBR material is made for. */
  readonly key: string;
  readonly color: string;
  readonly texture: string | null;
  readonly textureSize: readonly [number, number];
  readonly roughness: number;
  readonly metalness: number;
  readonly transparency: number;
  /** Whether the texture's transparent pixels are cut out: only with a texture. */
  readonly textureAlpha: boolean;
  /** `null` also for a strength of 0, which does not glow. */
  readonly emission: ModelEmission | null;
}

/** Where the sun stands, seen from the model: south-west and high up. */
const SUN_DIRECTION = new Vector3(-0.6, -0.8, 1.6).normalize();

function resolveSurface(surface: ModelSurface): ResolvedSurface {
  const texture = builtinTextureName(surface.texture);
  const emission = surface.emission ?? null;
  const resolved = {
    color: surface.color,
    texture,
    textureSize: surface.textureSize ?? [1, 1],
    roughness: surface.roughness ?? 1,
    metalness: surface.metalness ?? 0,
    transparency: surface.transparency ?? 0,
    textureAlpha: texture !== null && (surface.textureAlpha ?? false),
    emission:
      emission === null || !(emission.strength > 0)
        ? null
        : { color: emission.color, strength: emission.strength },
  };
  return { ...resolved, key: JSON.stringify(resolved) };
}

/** The Surface of a layer that names none. */
const DEFAULT_SURFACE: ResolvedSurface = resolveSurface({ id: "", color: MODEL_DEFAULT_COLOR });

/** The PBR material of `surface` as plain data, for {@link ModelViewportContent}. */
function materialContent(surface: ResolvedSurface): ModelMaterialContent {
  return {
    texture: surface.texture,
    textureSize: surface.textureSize,
    roughness: surface.roughness,
    metalness: surface.metalness,
    opacity: 1 - surface.transparency,
    emission: surface.emission,
    textureAlpha: surface.textureAlpha,
  };
}

function clampDistance(distance: number): number {
  return Math.min(MAX_DISTANCE, Math.max(MIN_DISTANCE, distance));
}
