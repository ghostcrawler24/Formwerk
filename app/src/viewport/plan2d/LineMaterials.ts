import { Color, type RawShaderMaterial, Vector4 } from "three";

import type { ViewportLineType } from "../ViewportTypes";
import { LineTypeTable } from "./LineTypeTable";
import { PEN_WIDTH, type PenUniforms, planShader, samplesAlong } from "./PlanShader";

/*
 * The shader of the lines (ADR 0024). No test runs it: `cornerOf` and `inDash` below are the same
 * formulas in TypeScript, held against the arithmetic of `PlanGeometry` by the tests. Whoever
 * changes one changes the other.
 */

/**
 * Lengths up to this, in metres, are rounding, not a piece of a dash: far above the error of f32
 * at run lengths up to a kilometre, far below what anyone sees.
 */
const DASH_TOLERANCE = 1e-4;

const VERTEX_SHADER = /* glsl */ `
  in vec4 direction; // unit vector along the piece, end (-1, 1), side (-1, 1)
  in vec2 run; // length of the line before the piece, length of the piece
  ${PEN_WIDTH}

  out float vAlong; // from the start of the piece
  flat out vec4 vPaint;
  flat out vec4 vPiece; // run, length, half the width, row of the Line Type
  flat out vec2 vStep; // along the piece per pixel of the screen to the right and up

  void main() {
    float halfWidth = halfPenWidth();
    vec2 across = vec2(-direction.y, direction.x);
    vec2 offset = (direction.xy * direction.z + across * direction.w) * halfWidth;
    // Moved outwards only where the camera is near zero: beside the distance to the origin,
    // half a thin line would be lost in the rounding.
    vec4 corner = modelViewMatrix * vec4(position, 1.0);
    corner.xyz += mat3(modelViewMatrix) * vec3(offset, 0.0);
    gl_Position = projectionMatrix * corner;

    vAlong = direction.z < 0.0 ? -halfWidth : run.y + halfWidth;
    vPaint = paint;
    vPiece = vec4(run, halfWidth, pen.y);
    vStep = normalize((modelViewMatrix * vec4(direction.xy, 0.0, 0.0)).xy) * devicePixel;
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  uniform highp sampler2D lineTypes;
  uniform float paper;
  uniform vec4 highlight; // a colour instead of that of the line where its alpha is 1

  in float vAlong;
  flat in vec4 vPaint;
  flat in vec4 vPiece;
  flat in vec2 vStep;

  // Whether a dash reaches the place along. Each dash is cut at the ends of the piece first and
  // then lengthened by half the width: so one within that distance has to lie in the piece.
  bool inDash(float along, float run, float size, float halfWidth, int row) {
    vec4 head = texelFetch(lineTypes, ivec2(0, row), 0);
    float unit = head.z > 0.5 ? paper : 1.0;
    float period = head.y * unit;
    float margin = min(${DASH_TOLERANCE}, 0.5 * size);
    float low = clamp(along - halfWidth, margin, size - margin);
    float high = clamp(along + halfWidth, margin, size - margin);
    float from = mod(mod(run, period) + low, period);
    float to = from + high - low;
    for (int index = 1; index <= int(head.x); index++) {
      vec2 dash = texelFetch(lineTypes, ivec2(index, row), 0).xy * unit;
      if ((from <= dash.y && to >= dash.x) || to >= dash.x + period) {
        return true;
      }
    }
    return false;
  }

  void main() {
    bvec4 covered = bvec4(true);
    if (vPiece.w >= 0.0) {
      vec4 samples = vAlong + ${samplesAlong(0)} * vStep.x + ${samplesAlong(1)} * vStep.y;
      for (int index = 0; index < 4; index++) {
        float along = clamp(samples[index], -vPiece.z, vPiece.y + vPiece.z);
        covered[index] = inDash(along, vPiece.x, vPiece.y, vPiece.z, int(vPiece.w));
      }
    }
    drawSamples(mix(vPaint.rgb, highlight.rgb, highlight.a), vPaint.a, covered);
  }
`;

/** The materials of the lines of one view. */
export class LineMaterials {
  /** Draws each line in its look. */
  readonly drawn: RawShaderMaterial;
  /** Draws each line in the colour of the highlight. */
  readonly highlighted: RawShaderMaterial;
  readonly #lineTypes = new LineTypeTable();

  /** Without a `highlightColour`, for lines nothing highlights, that material is never drawn. */
  constructor({ uniforms }: Pick<PenUniforms, "uniforms">, highlightColour = "#000000") {
    // Both materials hold the very same values, but for the highlight.
    const material = (highlight: Vector4) =>
      planShader(VERTEX_SHADER, FRAGMENT_SHADER, {
        ...uniforms,
        lineTypes: this.#lineTypes.uniform,
        highlight: { value: highlight },
      });
    const { r, g, b } = srgbOf(highlightColour);
    this.drawn = material(new Vector4(0, 0, 0, 0));
    this.highlighted = material(new Vector4(r, g, b, 1));
  }

  /** Takes the Line Types of a scene instead of those before, see {@link LineTypeTable}. */
  setLineTypes(lineTypes: readonly ViewportLineType[]): void {
    this.#lineTypes.set(lineTypes);
  }

  /** The row in a look that stands for the Line Type with the ID `id`. */
  rowOf(id: string | null | undefined): number {
    return this.#lineTypes.rowOf(id);
  }

  dispose(): void {
    this.drawn.dispose();
    this.highlighted.dispose();
    this.#lineTypes.dispose();
  }
}

/** The colour `colour` as the shader hands it out, in sRGB. */
function srgbOf(colour: string): { r: number; g: number; b: number } {
  const hex = new Color(colour).getHex();
  return { r: ((hex >> 16) & 255) / 255, g: ((hex >> 8) & 255) / 255, b: (hex & 255) / 255 };
}

/** Where the vertex shader puts a vertex at `position` with the attribute `direction`. */
export function cornerOf(
  [x, y]: readonly [number, number],
  [alongX, alongY, end, side]: readonly [number, number, number, number],
  width: number,
): [number, number] {
  const half = width / 2;
  return [
    x + (alongX * end - alongY * side) * half,
    y + (alongY * end + alongX * side) * half,
  ];
}

/**
 * `inDash` of the fragment shader: whether a dash of `pattern`, its lengths in metres, is drawn
 * at the place `along` a piece of `size` metres, `run` metres after the start of its line.
 */
export function inDash(
  along: number,
  run: number,
  size: number,
  width: number,
  pattern: readonly { readonly dash: number; readonly gap: number }[],
): boolean {
  const mod = (value: number, by: number) => value - by * Math.floor(value / by);
  const clamp = (value: number, least: number, most: number) =>
    Math.min(Math.max(value, least), most);
  const half = width / 2;
  const period = pattern.reduce((sum, { dash, gap }) => sum + dash + gap, 0);
  const margin = Math.min(DASH_TOLERANCE, size / 2);
  const low = clamp(along - half, margin, size - margin);
  const high = clamp(along + half, margin, size - margin);
  const from = mod(mod(run, period) + low, period);
  const to = from + high - low;
  let start = 0;
  return pattern.some(({ dash, gap }) => {
    const [first, last] = [start, start + dash];
    start += dash + gap;
    return (from <= last && to >= first) || to >= first + period;
  });
}
