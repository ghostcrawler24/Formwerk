/**
 * The 3D view of the viewport: shows the display meshes of the whole model perspectively,
 * simply shaded (einfach schattiert): each layer in the colour of its Surface, lit by a
 * soft light from all around and one from the camera. Like the floor plan ({@link Viewport})
 * it is part of the viewport module, the only one that uses three.js, and it talks to the
 * rest of the UI in plain data.
 *
 * The camera orbits around a target: a drag with the primary button turns it around the
 * target, the middle button moves the view, the wheel zooms towards the target. A click
 * reports the component it hits, a double click the component whose settings to open.
 * Editing (moving and the like) happens only in the floor plan; the 3D view reports no
 * drags and no project coordinates.
 */

import {
  Box3,
  BufferGeometry,
  Color,
  DirectionalLight,
  EdgesGeometry,
  Float32BufferAttribute,
  Group,
  HemisphereLight,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshLambertMaterial,
  PerspectiveCamera,
  Raycaster,
  Scene,
  Sphere,
  Uint32BufferAttribute,
  Vector2,
  Vector3,
  type WebGLRenderer,
} from "three";

import { createRenderer, type ViewportMesh } from "./Viewport";

/**
 * A display mesh of the 3D view: a {@link ViewportMesh} with the layer it shows and the ID
 * of its Surface. A `SceneMesh` of `BackendClient` is one.
 */
export interface ModelMesh extends ViewportMesh {
  /** Index of the layer of the component; left out: 0. */
  readonly layerIndex?: number;
  /** ID of the Surface the layer shows (see {@link ModelScene.surfaces}); `null`: none. */
  readonly surfaceId?: string | null;
}

/** A Surface as the 3D view needs it when simply shaded: its colour. */
export interface ModelSurface {
  readonly id: string;
  /** Colour as `#rrggbb`. */
  readonly color: string;
}

/**
 * What the 3D view shows: display meshes in project coordinates, e.g. those of all
 * Storeys, and the Surfaces they name. An `AllStoreysScene` of `BackendClient` is one.
 */
export interface ModelScene {
  readonly meshes: readonly ModelMesh[];
  readonly surfaces: readonly ModelSurface[];
}

export interface ModelViewportOptions {
  /** As {@link ViewportOptions.renderer}: `"none"` draws nothing, e.g. in jsdom. */
  readonly renderer?: "webgl" | "none";
  /**
   * A click with the primary button that is no drag: the ID of the component it hits, the
   * nearest to the camera, or `null` beside every component; and whether Shift was held.
   */
  readonly onPick?: (entityId: string | null, modifiers: { readonly shift: boolean }) => void;
  /** A double click on the component `entityId`, e.g. to open its settings. */
  readonly onOpen?: (entityId: string) => void;
}

/** What the 3D view shows, as plain data, for tests, which see neither WebGL nor the picture. */
export interface ModelViewportContent {
  /** How the camera projects: always perspectively. */
  readonly projection: "perspective";
  /** The IDs of the shown components, one object per ID, in the order of the scene. */
  readonly objectIds: readonly string[];
  /** The IDs of the shown components that are drawn highlighted, in the order of the scene. */
  readonly highlightedIds: readonly string[];
  /** Each shown mesh with the colour it is shaded in, in the order of the scene. */
  readonly layers: readonly {
    readonly entityId: string;
    readonly layerIndex: number;
    readonly color: string;
  }[];
  /** Where the camera stands and the point it looks at, in project coordinates (metres). */
  readonly camera: {
    readonly position: readonly [number, number, number];
    readonly target: readonly [number, number, number];
  };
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
  readonly #scene = new Scene();
  readonly #camera = new PerspectiveCamera(FIELD_OF_VIEW, 1, 0.1, 1000);
  readonly #raycaster = new Raycaster();
  /** One group per component, named by its ID. */
  readonly #objects = new Group();
  /** The shaded meshes, which a click can hit, with the layer and the colour of each. */
  #fills: { mesh: Mesh; layerIndex: number; color: string }[] = [];
  /** One material per colour of a Surface. */
  readonly #materials = new Map<string, MeshLambertMaterial>();
  readonly #highlightMaterial: MeshLambertMaterial;
  readonly #edgeMaterial: LineBasicMaterial;
  #highlighted: ReadonlySet<string> = new Set();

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

  readonly #listening = new AbortController();
  readonly #resizeObserver: ResizeObserver | null;
  #frame = 0;

  constructor(host: HTMLElement, options: ModelViewportOptions = {}) {
    this.#host = host;
    this.#options = options;
    this.#canvas = document.createElement("canvas");
    this.#canvas.className = "viewport-canvas";
    host.append(this.#canvas);
    this.#renderer = createRenderer(this.#canvas, options.renderer);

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

    // Simply shaded: soft light from the sky and the ground, and one from the camera.
    this.#scene.add(new HemisphereLight(0xffffff, 0x8a8a8a, 2));
    const headlight = new DirectionalLight(0xffffff, 1.2);
    headlight.position.set(-0.5, 1, 1);
    this.#camera.add(headlight);
    this.#camera.up.set(0, 0, 1);
    this.#scene.add(this.#camera, this.#objects);

    this.#listen();
    this.#resizeObserver =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#resize());
    this.#resizeObserver?.observe(host);
    this.#resize();
    live.set(host, this);
  }

  /**
   * Shows `scene` instead of the previous one: one object per component ID, each mesh in
   * the colour of its Surface. The camera and the highlighted IDs stay as they are.
   */
  setScene(scene: ModelScene): void {
    this.#clearObjects();
    const colours = new Map(scene.surfaces.map((surface) => [surface.id, surface.color]));
    const byId = new Map<string, Group>();
    for (const mesh of scene.meshes) {
      const geometry = new BufferGeometry();
      geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
      geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
      geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
      const color = colours.get(mesh.surfaceId ?? "") ?? MODEL_DEFAULT_COLOR;
      const fill = new Mesh(geometry);
      const edges = new LineSegments(new EdgesGeometry(geometry), this.#edgeMaterial);

      let object = byId.get(mesh.entityId);
      if (object === undefined) {
        object = new Group();
        object.name = mesh.entityId;
        byId.set(mesh.entityId, object);
        this.#objects.add(object);
      }
      object.add(fill, edges);
      this.#fills.push({ mesh: fill, layerIndex: mesh.layerIndex ?? 0, color });
    }
    this.#applyMaterials();
    this.#scene.updateMatrixWorld();
    this.#requestRender();
  }

  /** Draws the components with the IDs `ids` highlighted, also in later scenes. */
  setHighlighted(ids: ReadonlySet<string>): void {
    this.#highlighted = new Set(ids);
    this.#applyMaterials();
    this.#requestRender();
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
    const vertical = (FIELD_OF_VIEW * Math.PI) / 180 / 2;
    const horizontal = Math.atan(Math.tan(vertical) * (this.#width / this.#height));
    const radius = Math.max(sphere.radius, MIN_DISTANCE);
    this.#target = sphere.center.clone();
    this.#distance = clampDistance(
      radius / Math.sin(Math.min(vertical, horizontal)) / SHOW_ALL_FILL,
    );
    this.#updateCamera();
  }

  content(): ModelViewportContent {
    const vector = (value: Vector3) => [value.x, value.y, value.z] as const;
    return {
      projection: "perspective",
      objectIds: this.#objects.children.map((object) => object.name),
      highlightedIds: this.#objects.children
        .map((object) => object.name)
        .filter((id) => this.#highlighted.has(id)),
      layers: this.#fills.map(({ mesh, layerIndex, color }) => ({
        entityId: mesh.parent?.name ?? "",
        layerIndex,
        color,
      })),
      camera: { position: vector(this.#camera.position), target: vector(this.#target) },
    };
  }

  /** Stops listening, frees the resources of three.js and removes the canvas. */
  dispose(): void {
    live.delete(this.#host);
    this.#listening.abort();
    this.#resizeObserver?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#clearObjects();
    this.#highlightMaterial.dispose();
    this.#edgeMaterial.dispose();
    this.#renderer?.dispose();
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
        }
        press.x = event.clientX;
        press.y = event.clientY;
        if (press.button === 0) {
          this.#orbit(dx, dy);
        } else {
          this.#pan(dx, dy);
        }
      },
      options,
    );
    const endPress = (event: PointerEvent) => {
      const press = this.#press;
      if (press?.pointerId === event.pointerId) {
        this.#press = null;
        this.#swallowClick = press.moved && press.button === 0;
      }
    };
    host.addEventListener("pointerup", endPress, options);
    host.addEventListener("pointercancel", endPress, options);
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

  /** The ID of the component under the pointer of `event`, the nearest; `null`: none. */
  #pick(event: MouseEvent): string | null {
    if (this.#width === 0 || this.#height === 0) {
      return null;
    }
    const box = this.#host.getBoundingClientRect();
    const device = new Vector2(
      ((event.clientX - box.left) / this.#width) * 2 - 1,
      1 - ((event.clientY - box.top) / this.#height) * 2,
    );
    this.#raycaster.setFromCamera(device, this.#camera);
    const [hit] = this.#raycaster.intersectObjects(
      this.#fills.map(({ mesh }) => mesh),
      false,
    );
    return hit?.object.parent?.name ?? null;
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
    });
  }

  /** Gives every mesh the material of its colour, or of the highlight. */
  #applyMaterials(): void {
    for (const { mesh, color } of this.#fills) {
      mesh.material = this.#highlighted.has(mesh.parent?.name ?? "")
        ? this.#highlightMaterial
        : this.#material(color);
    }
  }

  #material(color: string): MeshLambertMaterial {
    let material = this.#materials.get(color);
    if (material === undefined) {
      material = new MeshLambertMaterial({ color: new Color(color) });
      this.#materials.set(color, material);
    }
    return material;
  }

  #clearObjects(): void {
    for (const object of this.#objects.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
        }
      }
    }
    this.#objects.clear();
    this.#fills = [];
    for (const material of this.#materials.values()) {
      material.dispose();
    }
    this.#materials.clear();
  }
}

function clampDistance(distance: number): number {
  return Math.min(MAX_DISTANCE, Math.max(MIN_DISTANCE, distance));
}
