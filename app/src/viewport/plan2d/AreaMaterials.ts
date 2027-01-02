import type { RawShaderMaterial } from "three";

import type { ViewportHatchPattern } from "../ViewportTypes";
import { HatchTable, type HatchView } from "./HatchTable";
import { PEN_WIDTH, type PenUniforms, planShader, SAMPLES, samplesAlong } from "./PlanShader";

/*
 * The shader of the solid fills and hatches (ADR 0024). No test runs it: `hatchOpacity` below is
 * the same formula in TypeScript, as the opacity of the whole pixel, held against `hatchSegments` by the tests. Whoever changes one
 * changes the other.
 */

const VERTEX_SHADER = /* glsl */ `
  in vec2 hatch; // coordinate in the pattern
  in vec4 axes; // its change per metre along x and along y
  ${PEN_WIDTH}

  out vec2 vHatch;
  flat out vec4 vPaint;
  flat out vec2 vPen; // half the width in pixels of the screen, row of the pattern
  flat out vec4 vStep; // change of vHatch per pixel of the screen to the right and up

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

  in vec2 vHatch;
  flat in vec4 vPaint;
  flat in vec2 vPen;
  flat in vec4 vStep;

  // How many lines of the hatch in row lie over each sample, of all families.
  vec4 hatchLayers(int row) {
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
    return layers;
  }

  void main() {
    vec4 layers = vPen.y < 0.0 ? vec4(1.0) : hatchLayers(int(vPen.y));
    bvec4 covered = greaterThan(layers, vec4(0.0));
    // With less than full opacity the lines show through each other. A pixel has one opacity: the
    // mean of its covered samples.
    vec4 opacity = 1.0 - pow(vec4(1.0 - vPaint.a), max(layers, 1.0));
    float mean = dot(opacity, vec4(covered)) / max(dot(vec4(covered), vec4(1.0)), 1.0);
    drawSamples(vPaint.rgb, mean, covered);
  }
`;

/** The material of the solid fills and hatches of one view. */
export class AreaMaterials {
  readonly drawn: RawShaderMaterial;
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
 * What the fragment shader draws where the screen lies along x and y: how much a pixel shows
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
