import { DoubleSide, type IUniform, ShaderMaterial } from "three";

import type { ViewportLineWeight } from "../ViewportTypes";

/** What the widths of pens follow. */
export interface PenView {
  readonly pixelsPerMetre: number;
  /** Pixels of the screen per CSS pixel. */
  readonly pixelRatio: number;
  /** The paper scale 1:n. */
  readonly paperScale: number;
  readonly lineWeight: ViewportLineWeight;
}

/** The values of a view all shaders of the plan share; the zoom and the paper scale are in them. */
export class PenUniforms {
  readonly uniforms = {
    /** Metres per CSS pixel, which no line is thinner than, and per pixel of the screen. */
    pixel: { value: 1 },
    devicePixel: { value: 1 },
    /** Metres in the model per millimetre on paper. */
    paper: { value: 0.1 },
    thin: { value: false },
  };

  set({ pixelsPerMetre, pixelRatio, paperScale, lineWeight }: PenView): void {
    this.uniforms.pixel.value = 1 / pixelsPerMetre;
    this.uniforms.devicePixel.value = 1 / (pixelsPerMetre * pixelRatio);
    this.uniforms.paper.value = paperScale / 1000;
    this.uniforms.thin.value = lineWeight === "thin";
  }
}

/** For a vertex shader: the {@link PenUniforms}, the look and half the width of the pen in metres. */
export const PEN_WIDTH = /* glsl */ `
  attribute vec4 paint;
  attribute vec2 pen; // mm on paper, row of the table

  uniform float pixel;
  uniform float devicePixel;
  uniform float paper;
  uniform bool thin;

  float halfPenWidth() {
    return 0.5 * max(thin ? 0.0 : pen.x * paper, pixel);
  }
`;

/**
 * Where MSAA samples a pixel four times, from its middle, in pixels to the right and up. It smooths
 * the edges of the triangles, but not what only a fragment shader knows, e.g. the ends of dashes:
 * that has to look at the same places itself.
 */
export const SAMPLES = [
  [-0.125, -0.375],
  [0.375, -0.125],
  [-0.375, 0.125],
  [0.125, 0.375],
] as const;

/** The horizontal (0) or vertical (1) places of {@link SAMPLES} as a `vec4`. */
export const samplesAlong = (axis: 0 | 1): string =>
  `vec4(${SAMPLES.map((sample) => sample[axis]).join(", ")})`;

/** A material of the plan: everything lies in one plane, drawn in the order of the index. */
export function planShader(
  vertexShader: string,
  fragmentShader: string,
  uniforms: Record<string, IUniform>,
): ShaderMaterial {
  return new ShaderMaterial({
    vertexShader,
    fragmentShader,
    uniforms,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    side: DoubleSide,
    // Otherwise three.js draws a transparent, two-sided material twice.
    forceSinglePass: true,
  });
}
