import { vi } from "vitest";

/** What the stand-in of a `WebGLRenderer` was asked for, see {@link StandInWebGLRenderer}. */
export interface StandInRenderer {
  readonly domElement: HTMLCanvasElement;
  /** The scenes drawn, one after the other, each with the size of its part of the canvas. */
  readonly drawn: { readonly scene: unknown; readonly viewport: readonly number[] }[];
  /** How often the extension the shaders of the plan need was asked for. */
  samples: number;
  lost: boolean;
  disposed: boolean;
}

/**
 * All renderers three.js was asked for, in their order. jsdom has no WebGL: a test puts
 * {@link StandInWebGLRenderer} in the place of `WebGLRenderer` with `vi.mock("three", …)`.
 */
export const renderers: StandInRenderer[] = [];

/** Keeps the numbers a `WebGLRenderer` would hand to WebGL, and draws nothing. */
export class StandInWebGLRenderer implements StandInRenderer {
  readonly domElement: HTMLCanvasElement;
  readonly drawn: { scene: unknown; viewport: readonly number[] }[] = [];
  readonly info = { render: { calls: 1 } };
  readonly shadowMap = { enabled: false, type: 0 };
  toneMapping = 0;
  samples = 0;
  lost = false;
  disposed = false;
  #ratio = 1;
  #size = [0, 0];
  #viewport: readonly number[] = [];

  constructor({ canvas, antialias }: { canvas: HTMLCanvasElement; antialias: boolean }) {
    if (!antialias) {
      throw new Error("the shaders of the plan need MSAA");
    }
    this.domElement = canvas;
    // As three.js does: without it the browser never gives the context back.
    canvas.addEventListener("webglcontextlost", (event) => event.preventDefault());
    renderers.push(this);
  }

  getContext() {
    return {
      getExtension: (name: string) => {
        this.samples += name === "OES_sample_variables" ? 1 : 0;
        return null;
      },
      isContextLost: () => this.lost,
    };
  }

  getPixelRatio() {
    return this.#ratio;
  }

  setPixelRatio(ratio: number) {
    this.#ratio = ratio;
    this.setSize(this.#size[0], this.#size[1]);
  }

  setSize(width: number, height: number) {
    this.#size = [width, height];
    this.domElement.width = Math.floor(width * this.#ratio);
    this.domElement.height = Math.floor(height * this.#ratio);
  }

  setViewport(...viewport: number[]) {
    this.#viewport = viewport;
  }

  setScissor() {}
  setScissorTest() {}
  setClearColor() {}

  render(scene: unknown) {
    if (this.samples === 0) {
      throw new Error("drawn before the extension of the shaders was asked for");
    }
    this.drawn.push({ scene, viewport: this.#viewport });
  }

  dispose() {
    this.disposed = true;
  }
}

/** A picture copied from the canvas of the renderer into that of a view. */
export interface Copy {
  /** The canvas of the view. */
  readonly to: HTMLCanvasElement;
  readonly from: unknown;
  /** Left, top, width and height of the part copied. */
  readonly part: readonly number[];
}

/** Has every canvas take pictures, which jsdom cannot; gives those taken so far. */
export function watchCopies(): Copy[] {
  const copies: Copy[] = [];
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(function (
    this: HTMLCanvasElement,
  ) {
    const drawImage = (from: unknown, ...numbers: number[]) =>
      copies.push({ to: this, from, part: numbers.slice(0, 4) });
    return { drawImage } as unknown as null;
  });
  return copies;
}
