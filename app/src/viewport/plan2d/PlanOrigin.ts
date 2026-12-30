import { Group } from "three";

import type { PlanCoordinates } from "../PlanGeometry";

/** How far the middle of the plan may move from the origin before that follows, in metres. */
const MAX_DISTANCE = 250;

/**
 * The project point all buffers of a storey count from (ADR 0024): whole metres near the middle of
 * the plan, so that f32 is exact enough. The matrix of {@link group} carries it.
 */
export class PlanOrigin {
  /** What draws the buffers, for the scene of three.js. */
  readonly group = new Group();
  #at: PlanCoordinates = [0, 0];
  /** Whether it was chosen for a plan. */
  #chosen = false;

  constructor() {
    this.group.name = "planBuffers";
    this.group.matrixAutoUpdate = false;
  }

  /** The very same point until it moves; then every buffer has to be written anew. */
  get at(): PlanCoordinates {
    return this.#at;
  }

  /** Moves to `middle`, that of the plan, if it is too far away or was not chosen for a plan yet. */
  follow(middle: PlanCoordinates): void {
    const distance = Math.hypot(middle[0] - this.#at[0], middle[1] - this.#at[1]);
    if (!this.#chosen || distance > MAX_DISTANCE) {
      this.#chosen = true;
      this.#at = [Math.round(middle[0]), Math.round(middle[1])];
      this.group.matrix.makeTranslation(this.#at[0], this.#at[1], 0);
      this.group.matrixWorldNeedsUpdate = true;
    }
  }

  /** Forgets the plan: the next one chooses anew. */
  clear(): void {
    this.#chosen = false;
  }
}
