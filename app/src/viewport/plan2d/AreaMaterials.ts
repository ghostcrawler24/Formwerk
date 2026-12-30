import type { ShaderMaterial } from "three";

import type { ViewportHatchPattern } from "../ViewportTypes";
import { HatchTable, type HatchView } from "./HatchTable";
import { PEN_WIDTH, type PenUniforms, planShader, SAMPLES, samplesAlong } from "./PlanShader";

/*
 * The shader of the solid fills and hatches (ADR 0024). No test runs it: `hatchOpacity` below is
 * the same formula in TypeScript, held against `hatchSegments` by the tests. Whoever changes one
 * changes the other.
 */

const VERTEX_SHADER = /* glsl */ `
  attribute vec2 hatch; // coordinate in the pattern
  attribute vec4 axes; // its change per metre along x and along y
  ${PEN_WIDTH}

  varying vec2 vHatch;
  flat varying vec4 vPaint;
  flat varying vec2 vPen; // half the width in pixels of the screen, row of the pattern
  flat varying vec4 vStep; // change of vHatch per pixel of the screen to the right and up

  void main() {
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);

    vHatch = hatch;
    vPaint = paint;
    vPen = vec2(halfPenWidth() / devicePixel, pen.y);
    // From the axes, not as a derivative of vHatch: beside the distance to where the pattern
    // starts, the step of a pixel would be lost in the rounding when zoomed in.
    mat2 turned = transpose(mat2(modelViewMatrix)) * devicePixel;
    vStep = vec4(mat2(axes) * turned[0], mat2(axes) * turned[1]);
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  uniform highp sampler2D hatches;

  varying vec2 vHatch;
  flat varying vec4 vPaint;
  flat varying vec2 vPen;
  flat varying vec4 vStep;

  // The opacity of the hatch in row at the pixel. At each sample it counts the lines that lie over
  // it, of all families: with less than full opacity they show through each other.
  float hatchOpacity(int row) {
    int families = int(texelFetch(hatches, ivec2(0, row), 0).x);
    vec4 layers = vec4(0.0);
    for (int index = 1; index <= families; index++) {
      vec3 family = texelFetch(hatches, ivec2(index, row), 0).xyz;
      vec2 change = vec2(dot(family.xy, vStep.xy), dot(family.xy, vStep.zw));
      float halfWidth = vPen.x * length(change);
      // Whole numbers are lines.
      vec4 at = dot(family.xy, vHatch) + family.z
        + ${samplesAlong(0)} * change.x + ${samplesAlong(1)} * change.y;
      layers += floor(at + halfWidth) - ceil(at - halfWidth) + 1.0;
    }
    // The power of 0 to 0 is undefined.
    vec4 through = mix(pow(vec4(1.0 - vPaint.a), max(layers, 1.0)), vec4(1.0), equal(layers, vec4(0.0)));
    return 1.0 - dot(through, vec4(0.25));
  }

  void main() {
    float opacity = vPen.y < 0.0 ? vPaint.a : hatchOpacity(int(vPen.y));
    if (opacity == 0.0) {
      discard;
    }
    gl_FragColor = vec4(vPaint.rgb, opacity);
  }
`;

/** The material of the solid fills and hatches of one view. */
export class AreaMaterials {
  readonly drawn: ShaderMaterial;
  readonly #hatches = new HatchTable();

  constructor({ uniforms }: PenUniforms) {
    this.drawn = planShader(VERTEX_SHADER, FRAGMENT_SHADER, {
      ...uniforms,
      hatches: this.#hatches.uniform,
    });
  }

  /** Takes the patterns of a scene instead of those before, see {@link HatchTable}. */
  setPatterns(patterns: readonly ViewportHatchPattern[]): void {
    this.#hatches.set(patterns);
  }

  /** Another paper scale or origin changes only the table. */
  setView(view: HatchView): void {
    this.#hatches.setView(view);
  }

  /** The row in a look that stands for the pattern with the ID `id` in a hatch that is `global`. */
  rowOf(id: string, global: boolean): number {
    return this.#hatches.rowOf(id, global);
  }

  dispose(): void {
    this.drawn.dispose();
    this.#hatches.dispose();
  }
}

/**
 * `hatchOpacity` of the fragment shader where the screen lies along x and y: how much a pixel shows
 * of a hatch whose lines are `width` metres wide, drawn with `opacity`. The middle of the pixel is
 * at `coordinate` in the pattern, which changes by `axes` per metre; a pixel is `pixel` metres.
 */
export function hatchOpacity(
  coordinate: readonly [number, number],
  axes: readonly number[],
  families: readonly { readonly across: readonly [number, number]; readonly shift: number }[],
  { width, pixel, opacity }: { width: number; pixel: number; opacity: number },
): number {
  const through = SAMPLES.map(([right, up]) => {
    const layers = families.reduce((sum, { across: [u, v], shift }) => {
      const change = [u * axes[0] + v * axes[1], u * axes[2] + v * axes[3]];
      const half = (width / 2) * Math.hypot(change[0], change[1]);
      const middle = u * coordinate[0] + v * coordinate[1] + shift;
      const at = middle + (right * change[0] + up * change[1]) * pixel;
      return sum + Math.floor(at + half) - Math.ceil(at - half) + 1;
    }, 0);
    return (1 - opacity) ** layers;
  });
  return 1 - through.reduce((sum, share) => sum + share, 0) / SAMPLES.length;
}
