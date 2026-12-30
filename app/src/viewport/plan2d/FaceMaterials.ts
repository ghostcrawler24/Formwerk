import { Color, DoubleSide, MeshBasicMaterial, type ShaderMaterial } from "three";

import { planShader } from "./PlanShader";

const VERTEX_SHADER = /* glsl */ `
  attribute vec4 paint;

  flat varying vec4 vPaint;

  void main() {
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    vPaint = paint;
  }
`;

const FRAGMENT_SHADER = /* glsl */ `
  flat varying vec4 vPaint;

  void main() {
    gl_FragColor = vPaint;
  }
`;

/** How opaque the tint of a highlighted component is, 0 to 1. */
const TINT_OPACITY = 0.4;

/** The materials of the faces of one view that are of one colour. */
export class FaceMaterials {
  /** Draws each background in its look. */
  readonly drawn: ShaderMaterial = planShader(VERTEX_SHADER, FRAGMENT_SHADER, {});
  /** Tints the areas of highlighted components. */
  readonly highlighted: MeshBasicMaterial;

  constructor(highlightColour: string) {
    this.highlighted = new MeshBasicMaterial({
      color: new Color(highlightColour),
      opacity: TINT_OPACITY,
      transparent: true,
      depthTest: false,
      depthWrite: false,
      side: DoubleSide,
      forceSinglePass: true,
    });
  }

  dispose(): void {
    this.drawn.dispose();
    this.highlighted.dispose();
  }
}
