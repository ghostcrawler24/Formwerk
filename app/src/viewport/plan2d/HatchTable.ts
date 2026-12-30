import type { DataTexture } from "three";

import { hatchLength, type PlanCoordinates } from "../PlanGeometry";
import type { ViewportHatchPattern } from "../ViewportTypes";
import { SOLID, TableRows, tableTexture } from "./TableRows";

/** What the lengths in the table follow. */
export interface HatchView {
  /** The paper scale 1:n. */
  readonly paperScale: number;
  /** The origin of the storey. */
  readonly origin: PlanCoordinates;
}

/**
 * The hatch patterns in use as a small texture the area shader reads. A row for each: how many line
 * families it has, then a texel per family. With its first two numbers, `across`, and the third,
 * `shift`, the lines of the family are where `dot(across, coordinate) + shift` is whole.
 *
 * Each pattern has two rows. In the first the coordinate counts from the origin of the hatch, in
 * the second from the origin of the storey, for a hatch at the project origin: what lies between
 * both is in the shift, worked out in f64 (ADR 0024).
 */
export class HatchTable {
  /** The uniform of the texture. */
  readonly uniform: { value: DataTexture } = { value: tableTexture([]) };
  readonly #rows = new TableRows<ViewportHatchPattern>();
  #view: HatchView = { paperScale: 1, origin: [0, 0] };

  /** Holds `patterns`, those of a scene, instead of the ones before. */
  set(patterns: readonly ViewportHatchPattern[]): void {
    const changed = this.#rows.set(
      patterns
        .filter(({ kind }) => kind === "lines")
        .map((entry) => ({
          id: entry.id,
          name: JSON.stringify([entry.scale, entry.lines]),
          entry,
        })),
    );
    if (changed) {
      this.#write();
    }
  }

  /** Works out the lengths for `view`; the areas stay as they are. */
  setView(view: HatchView): void {
    const { paperScale, origin } = this.#view;
    if (paperScale !== view.paperScale || origin !== view.origin) {
      this.#view = view;
      this.#write();
    }
  }

  /** The row of the pattern with the ID `id` in a hatch that is `global`; `SOLID`: a solid fill. */
  rowOf(id: string, global: boolean): number {
    const row = this.#rows.rowOf(id);
    return row === SOLID ? SOLID : 2 * row + (global ? 1 : 0);
  }

  dispose(): void {
    this.uniform.value.dispose();
  }

  #write(): void {
    const { paperScale, origin } = this.#view;
    this.uniform.value.dispose();
    this.uniform.value = tableTexture(
      this.#rows.entries.flatMap((pattern) =>
        pattern === null
          ? [[], []]
          : [texelsOf(pattern, paperScale, [0, 0]), texelsOf(pattern, paperScale, origin)],
      ),
    );
  }
}

/** The row of `pattern` where the coordinate counts from the point `from` of the pattern. */
function texelsOf(
  { lines, scale }: ViewportHatchPattern,
  paperScale: number,
  from: PlanCoordinates,
): number[][] {
  const families = lines
    .map(({ angle, spacing, offset }) => ({
      radians: (angle * Math.PI) / 180,
      spacing: hatchLength(spacing, scale, paperScale),
      offset: hatchLength(offset, scale, paperScale),
    }))
    .filter(({ spacing }) => spacing > 0 && spacing < Infinity)
    .map(({ radians, spacing, offset }) => {
      const across = [-Math.sin(radians) / spacing, Math.cos(radians) / spacing];
      const shift = across[0] * from[0] + across[1] * from[1] - offset / spacing;
      return [...across, shift - Math.floor(shift)];
    });
  return [[families.length], ...families];
}
