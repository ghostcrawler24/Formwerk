import { DoubleSide, GLSL3, type IUniform, RawShaderMaterial, type WebGLRenderer } from "three";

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
    /** Metres per CSS pixel, which no line of the scene is thinner than, and per pixel of the screen. */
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
  in vec4 paint;
  in vec2 pen; // mm on paper, row of the table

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

const VERTEX_HEAD = /* glsl */ `
  precision highp float;
  precision highp int;

  uniform mat4 projectionMatrix;
  uniform mat4 modelViewMatrix;
  in vec3 position;
`;

/*
 * `drawSamples` draws only the samples of the pixel that are covered, in the order of SAMPLES, as
 * the edge of a triangle does. As an opacity of the whole pixel the same share would mix with what
 * lies at the other samples, e.g. the line along a wall with its hatch: a pixel both cover together
 * would come out darker than it is. Without the extension or without MSAA only that is left.
 */
const FRAGMENT_HEAD = /* glsl */ `
  #extension GL_OES_sample_variables : enable
  precision highp float;
  precision highp int;

  out vec4 pixelColour;

  void drawSamples(vec3 colour, float opacity, bvec4 covered) {
    if (!any(covered)) {
      discard;
    }
    float share = dot(vec4(covered), vec4(0.25));
  #ifdef GL_OES_sample_variables
    if (gl_NumSamples == 4) {
      ivec4 bits = ivec4(covered) * ivec4(1, 2, 4, 8);
      gl_SampleMask[0] = bits.x + bits.y + bits.z + bits.w;
      share = 1.0;
    } else {
      gl_SampleMask[0] = ~0;
    }
  #endif
    pixelColour = vec4(colour, opacity * share);
  }
`;

/** Makes what `drawSamples` needs known to the shaders of `renderer`; before its first frame. */
export function enableSamples(renderer: WebGLRenderer): void {
  renderer.getContext().getExtension("OES_sample_variables");
}

/** A material of the plan: everything lies in one plane, drawn in the order of the index. */
export function planShader(
  vertexShader: string,
  fragmentShader: string,
  uniforms: Record<string, IUniform>,
): RawShaderMaterial {
  // Raw, as three.js puts its own lines before those of any other, but #extension comes first.
  return new RawShaderMaterial({
    glslVersion: GLSL3,
    vertexShader: VERTEX_HEAD + vertexShader,
    fragmentShader: FRAGMENT_HEAD + fragmentShader,
    uniforms,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    side: DoubleSide,
    // Otherwise three.js draws a transparent, two-sided material twice.
    forceSinglePass: true,
  });
}
