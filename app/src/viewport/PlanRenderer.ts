import { type Camera, type Color, type Scene, WebGLRenderer } from "three";

import { enableSamples } from "./plan2d";
import type { ViewportOptions } from "./ViewportTypes";

/** How long the browser may take to give a lost context back before the views say so. */
const LOST_PATIENCE_MILLISECONDS = 3_000;

/** A view the {@link PlanRenderer} draws for. */
export interface PlanPicture {
  /** The canvas of the view, which takes the picture; it has no WebGL of its own. */
  readonly canvas: HTMLCanvasElement;
  readonly background: Color;
  /** The pixels of the screen per CSS pixel now, see {@link onPixelRatioChange}. */
  readonly pixelRatio: number;
  /** Has the view draw at its next frame. */
  redraw(): void;
  /** The drawing stands still and the browser does not bring it back, or it is back. */
  setStill(still: boolean): void;
}

/**
 * Draws all floor plans with one WebGL context (#665, ADR 0024): buffers cannot be shared between
 * contexts, and a browser allows only a few. It draws on a canvas nobody sees, in the bottom left
 * corner, and copies the picture into the canvas of the view within the same frame, after which
 * the browser empties the canvas of WebGL. That canvas is as large as the largest view and only
 * grows.
 *
 * There is one as long as anybody {@link hold}s it.
 */
export class PlanRenderer {
  static #shared: PlanRenderer | null = null;

  #webgl: WebGLRenderer;
  #holders = 0;
  /** The size of the canvas in CSS pixels. */
  #width = 0;
  #height = 0;
  readonly #pictures = new Set<PlanPicture>();
  #patience: ReturnType<typeof setTimeout> | undefined;
  /** Whether the context is lost and did not come back in time. */
  #still = false;

  private constructor(webgl: WebGLRenderer) {
    this.#webgl = webgl;
    this.#watch(webgl);
  }

  /**
   * The renderer all floor plans share, until {@link release}; `null` if `choice` or the browser
   * has none, see {@link ViewportOptions.renderer}.
   */
  static hold(choice: ViewportOptions["renderer"]): PlanRenderer | null {
    if (choice === "none") {
      return null;
    }
    if (PlanRenderer.#shared === null) {
      const webgl = createRenderer(document.createElement("canvas"), choice);
      if (webgl === null) {
        return null;
      }
      PlanRenderer.#shared = new PlanRenderer(webgl);
    }
    PlanRenderer.#shared.#holders += 1;
    return PlanRenderer.#shared;
  }

  /** Gives it back, once per {@link hold}; the last one frees it. */
  release(): void {
    this.#holders -= 1;
    if (this.#holders === 0) {
      clearTimeout(this.#patience);
      this.#webgl.dispose();
      PlanRenderer.#shared = null;
    }
  }

  /** Tells `picture` from now on when it has to be drawn anew. */
  add(picture: PlanPicture): void {
    this.#pictures.add(picture);
    if (this.#still) {
      picture.setStill(true);
    }
  }

  remove(picture: PlanPicture): void {
    this.#pictures.delete(picture);
  }

  /**
   * Draws `scene` as `camera` sees it into `picture`, `width` × `height` CSS pixels large. Gives
   * how many draw calls that took; `null` while the context is lost: the view keeps its picture.
   */
  draw(
    scene: Scene,
    camera: Camera,
    { canvas, background, pixelRatio }: PlanPicture,
    { width, height }: { readonly width: number; readonly height: number },
  ): number | null {
    const webgl = this.#webgl;
    const [columns, rows] = [Math.floor(width * pixelRatio), Math.floor(height * pixelRatio)];
    if (columns === 0 || rows === 0 || webgl.getContext().isContextLost()) {
      return null;
    }
    // Another one only on another screen or with another scaling.
    if (webgl.getPixelRatio() !== pixelRatio) {
      webgl.setPixelRatio(pixelRatio);
    }
    if (width > this.#width || height > this.#height) {
      this.#width = Math.max(width, this.#width);
      this.#height = Math.max(height, this.#height);
      webgl.setSize(this.#width, this.#height, false);
    }
    webgl.setViewport(0, 0, width, height);
    webgl.setScissor(0, 0, width, height);
    webgl.setScissorTest(true);
    webgl.setClearColor(background);
    webgl.render(scene, camera);
    // Only now, as another size empties the canvas: until here the view shows its last picture.
    if (canvas.width !== columns || canvas.height !== rows) {
      canvas.width = columns;
      canvas.height = rows;
    }
    const source = webgl.domElement;
    canvas
      .getContext("2d", { alpha: false })
      ?.drawImage(source, 0, source.height - rows, columns, rows, 0, 0, columns, rows);
    return webgl.info.render.calls;
  }

  /**
   * Draws with a new context instead of the lost one. The buffers and textures are loaded into it
   * from memory as they are drawn, nothing is built. Without a new context all stays as it is.
   */
  renew(): void {
    const webgl = createRenderer(document.createElement("canvas"), "webgl");
    if (webgl === null) {
      return;
    }
    this.#webgl.dispose();
    this.#webgl = webgl;
    [this.#width, this.#height] = [0, 0];
    this.#watch(webgl);
    this.#resume();
  }

  /** Follows the context of `webgl`, after three.js, which keeps the browser from giving it up. */
  #watch(webgl: WebGLRenderer): void {
    const canvas = webgl.domElement;
    canvas.addEventListener("webglcontextlost", () => {
      if (webgl === this.#webgl && this.#holders > 0) {
        clearTimeout(this.#patience);
        this.#patience = setTimeout(() => this.#setStill(true), LOST_PATIENCE_MILLISECONDS);
      }
    });
    canvas.addEventListener("webglcontextrestored", () => {
      if (webgl === this.#webgl && this.#holders > 0) {
        // It went with the context.
        enableSamples(webgl);
        this.#resume();
      }
    });
  }

  /** After the context is back: every view draws its picture anew. */
  #resume(): void {
    clearTimeout(this.#patience);
    this.#setStill(false);
    this.#pictures.forEach((picture) => picture.redraw());
  }

  #setStill(still: boolean): void {
    if (still !== this.#still) {
      this.#still = still;
      this.#pictures.forEach((picture) => picture.setStill(still));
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
    enableSamples(webgl);
    return webgl;
  } catch (error) {
    // Without a picture the viewport still reports clicks and the pointer.
    console.error("The viewport cannot draw: WebGL 2 is not available.", error);
    return null;
  }
}
