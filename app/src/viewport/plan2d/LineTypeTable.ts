import type { DataTexture } from "three";

import type { ViewportLineType } from "../ViewportTypes";
import { SOLID, TableRows, tableTexture } from "./TableRows";

/**
 * The dashed Line Types in use as a small texture the line shader reads, a row for each. Its
 * first texel: how many dashes, the length of the pattern and 1 for lengths on paper (0: in the
 * model); then a texel per dash, where it starts and ends in the pattern. Lengths are those of
 * the Line Type, so another paper scale leaves the table as it is.
 */
export class LineTypeTable {
  /** The uniform of the texture. */
  readonly uniform: { value: DataTexture } = { value: tableTexture([]) };
  readonly #rows = new TableRows<ViewportLineType>();

  /** Holds `lineTypes`, those of a scene, instead of the ones before. */
  set(lineTypes: readonly ViewportLineType[]): void {
    const changed = this.#rows.set(
      lineTypes.filter(isDashed).map((entry) => ({
        id: entry.id,
        name: JSON.stringify([entry.scale, entry.dashes]),
        entry,
      })),
    );
    if (changed) {
      this.uniform.value.dispose();
      this.uniform.value = tableTexture(
        this.#rows.entries.map((entry) => (entry === null ? [] : texelsOf(entry))),
      );
    }
  }

  /** The row of the Line Type with the ID `id`, `SOLID` for one without gaps or none. */
  rowOf(id: string | null | undefined): number {
    return typeof id === "string" ? this.#rows.rowOf(id) : SOLID;
  }

  dispose(): void {
    this.uniform.value.dispose();
  }
}

/** Whether `lineType` has gaps; without lengths above zero it is drawn solid. */
function isDashed({ kind, dashes }: ViewportLineType): boolean {
  return (
    kind === "dashed" &&
    dashes.length > 0 &&
    dashes.every(({ dash, gap }) => [dash, gap].every((length) => length > 0 && length < Infinity))
  );
}

function texelsOf({ scale, dashes }: ViewportLineType): number[][] {
  let position = 0;
  const places = dashes.map(({ dash, gap }) => {
    const start = position;
    position += dash + gap;
    return [start, start + dash];
  });
  return [[dashes.length, position, scale === "paper" ? 1 : 0], ...places];
}
