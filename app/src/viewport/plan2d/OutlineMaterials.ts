import type { RawShaderMaterial } from "three";

import type { ViewportLineType } from "../ViewportTypes";
import { FaceMaterials } from "./FaceMaterials";
import { LineMaterials } from "./LineMaterials";
import type { PenUniforms } from "./PlanShader";

/** The dashes of what is deleted, in metres of the model. */
const DELETED: ViewportLineType = {
  id: "deleted",
  kind: "dashed",
  dashes: [{ dash: 0.15, gap: 0.1 }],
  scale: "model",
};

/** The materials of what a view draws beside its scene: the shaders of the plan with a table of their own. */
export class OutlineMaterials {
  readonly #lines: LineMaterials;
  readonly #fills = new FaceMaterials();

  /** With the pens of the view, but lines one pixel of the screen thin, not one CSS pixel. */
  constructor({ uniforms }: PenUniforms) {
    this.#lines = new LineMaterials({ uniforms: { ...uniforms, pixel: uniforms.devicePixel } });
    this.#lines.setLineTypes([DELETED]);
  }

  get lines(): RawShaderMaterial {
    return this.#lines.drawn;
  }

  get fills(): RawShaderMaterial {
    return this.#fills.drawn;
  }

  /** The row in the look of a line, dashed or solid. */
  rowOf(dashed: boolean): number {
    return this.#lines.rowOf(dashed ? DELETED.id : null);
  }

  dispose(): void {
    this.#lines.dispose();
    this.#fills.dispose();
  }
}
