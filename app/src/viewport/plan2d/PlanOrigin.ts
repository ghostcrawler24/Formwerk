import { Group } from "three";

import type { PlanCoordinates } from "../PlanGeometry";

/** How far the middle of the plan may move from the origin before that follows, in metres. */
const MAX_DISTANCE = 250;

/** Buffers of one source, e.g. the scene or the underlay: what draws them, and their origin. */
export interface PlanSource {
  /** What draws the buffers, for the scene of three.js; its matrix carries the origin. */
  readonly group: Group;
  /** The very same point until it moves; then every buffer has to be written anew. */
  readonly at: PlanCoordinates;
}

/**
 * The project point all buffers of a storey count from (ADR 0024): whole metres near the middle of
 * the plan, so that f32 is exact enough. The scene, the underlay, the overlaid branches and what a
 * comparison, a merge or a proposal draws share it, each as a {@link PlanSource}.
 */
export class PlanOrigin {
  readonly #groups: Group[] = [];
  readonly #followers: (() => void)[] = [];
  #at: PlanCoordinates = [0, 0];
  /** Whether it was chosen for a plan. */
  #chosen = false;
  /** Whether the scene draws anything, which it then lies near. */
  #led = false;

  /** The source with the name `name`, a new one with every call. */
  source(name: string): PlanSource {
    const group = new Group();
    group.name = name;
    group.matrixAutoUpdate = false;
    this.#groups.push(group);
    const at = () => this.#at;
    return {
      group,
      get at() {
        return at();
      },
    };
  }

  /** Has `follower` called whenever it moved, to write its buffers anew. */
  onMove(follower: () => void): void {
    this.#followers.push(follower);
  }

  /**
   * Moves to `middle`, that of the scene, if it is too far away or was not chosen for a plan yet;
   * `null`: the scene draws nothing.
   */
  follow(middle: PlanCoordinates | null): void {
    this.#led = middle !== null;
    this.#moveTo(middle);
  }

  /** Follows `middle`, that of something beside the scene, as long as the scene draws nothing. */
  followWithoutScene(middle: PlanCoordinates | null): void {
    if (!this.#led) {
      this.#moveTo(middle);
    }
  }

  #moveTo(middle: PlanCoordinates | null): void {
    if (
      middle === null ||
      (this.#chosen &&
        Math.hypot(middle[0] - this.#at[0], middle[1] - this.#at[1]) <= MAX_DISTANCE)
    ) {
      return;
    }
    this.#chosen = true;
    this.#at = [Math.round(middle[0]), Math.round(middle[1])];
    for (const group of this.#groups) {
      group.matrix.makeTranslation(this.#at[0], this.#at[1], 0);
      group.matrixWorldNeedsUpdate = true;
    }
    this.#followers.forEach((follower) => follower());
  }
}

/** The middle of the box around all points of `lines`; `null` without a point. */
export function middleOf(lines: Iterable<readonly PlanCoordinates[]>): PlanCoordinates | null {
  let [left, bottom, right, top] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const points of lines) {
    for (const [x, y] of points) {
      left = Math.min(left, x);
      right = Math.max(right, x);
      bottom = Math.min(bottom, y);
      top = Math.max(top, y);
    }
  }
  return left <= right ? [(left + right) / 2, (bottom + top) / 2] : null;
}
