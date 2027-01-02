import { DataTexture, FloatType, RGBAFormat } from "three";

/** The row of what has none in a table: a line without gaps, a solid fill. */
export const SOLID = -1;

/**
 * Which entry stands in which row of a table a shader reads. An entry keeps its row as long as each
 * scene has it, so what a component that stays the same names keeps its meaning.
 */
export class TableRows<Entry> {
  /** What stands in each row; `null`: nothing any more. */
  #rows: ({ readonly name: string; readonly entry: Entry } | null)[] = [];
  #rowById = new Map<string, number>();

  /** The entry of each row; `null`: none. */
  get entries(): readonly (Entry | null)[] {
    return this.#rows.map((row) => row?.entry ?? null);
  }

  /**
   * Holds `entries`, those of a scene, instead of the ones before: each with its ID and, as text,
   * all that its row holds of it. Whether a row holds something else now.
   */
  set(entries: readonly { readonly id: string; readonly name: string; readonly entry: Entry }[]): boolean {
    const wanted = new Map(entries.map(({ name, entry }) => [name, entry]));
    const before = this.#rows;
    const rows = before.map((row) => (row !== null && wanted.has(row.name) ? row : null));
    const placed = new Map(rows.flatMap((row, index) => (row === null ? [] : [[row.name, index]])));
    for (const [name, entry] of wanted) {
      if (!placed.has(name)) {
        const free = rows.indexOf(null);
        const index = free < 0 ? rows.length : free;
        rows[index] = { name, entry };
        placed.set(name, index);
      }
    }
    this.#rows = rows;
    this.#rowById = new Map(entries.map(({ id, name }) => [id, placed.get(name)!]));
    return rows.length !== before.length || rows.some((row, index) => row !== before[index]);
  }

  /** The row of the entry with the ID `id`, `SOLID` for one that is not in the table. */
  rowOf(id: string): number {
    return this.#rowById.get(id) ?? SOLID;
  }
}

/** The texture of a table: `rows`, each a list of texels of up to four numbers, the rest zero. */
export function tableTexture(rows: readonly (readonly (readonly number[])[])[]): DataTexture {
  const width = Math.max(1, ...rows.map((texels) => texels.length));
  const height = Math.max(1, rows.length);
  const data = new Float32Array(width * height * 4);
  rows.forEach((texels, row) => {
    texels.forEach((texel, column) => data.set(texel, (row * width + column) * 4));
  });
  const texture = new DataTexture(data, width, height, RGBAFormat, FloatType);
  texture.needsUpdate = true;
  return texture;
}
