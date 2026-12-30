import { DataTexture, FloatType, RGBAFormat } from "three";

import type { ViewportLineType } from "../ViewportTypes";

/** The row of a line without gaps. */
export const SOLID = -1;

/**
 * The dashed Line Types in use as a small texture the line shader reads, a row for each. Its
 * first texel: how many dashes, the length of the pattern and 1 for lengths on paper (0: in the
 * model); then a texel per dash, where it starts and ends in the pattern. Lengths are those of
 * the Line Type, so another paper scale leaves the table as it is.
 *
 * A Line Type keeps its row as long as each scene has it, so the lines of a component that stays
 * the same keep theirs.
 */
export class LineTypeTable {
  /** The uniform of the texture. */
  readonly uniform: { value: DataTexture } = { value: textureOf([]) };
  /** What stands in each row; `null`: nothing any more. */
  #rows: (string | null)[] = [];
  #rowById = new Map<string, number>();

  /** Holds `lineTypes`, those of a scene, instead of the ones before. */
  set(lineTypes: readonly ViewportLineType[]): void {
    const dashed = lineTypes.filter(isDashed);
    const wanted = new Map(dashed.map((type) => [nameOf(type), type]));
    const rows = this.#rows.map((row) => (row !== null && wanted.has(row) ? row : null));
    for (const name of wanted.keys()) {
      if (!rows.includes(name)) {
        const free = rows.indexOf(null);
        rows[free < 0 ? rows.length : free] = name;
      }
    }
    this.#rowById = new Map(dashed.map((type) => [type.id, rows.indexOf(nameOf(type))]));
    if (rows.length !== this.#rows.length || rows.some((row, index) => row !== this.#rows[index])) {
      this.#rows = rows;
      this.uniform.value.dispose();
      this.uniform.value = textureOf(rows.map((row) => (row === null ? null : wanted.get(row)!)));
    }
  }

  /** The row of the Line Type with the ID `id`, `SOLID` for one without gaps or none. */
  rowOf(id: string | null | undefined): number {
    return typeof id === "string" ? (this.#rowById.get(id) ?? SOLID) : SOLID;
  }

  dispose(): void {
    this.uniform.value.dispose();
  }
}

/** All that a row holds of `lineType`, as text. */
const nameOf = ({ scale, dashes }: ViewportLineType): string => JSON.stringify([scale, dashes]);

/** Whether `lineType` has gaps; without lengths above zero it is drawn solid. */
function isDashed({ kind, dashes }: ViewportLineType): boolean {
  return (
    kind === "dashed" &&
    dashes.length > 0 &&
    dashes.every(({ dash, gap }) => [dash, gap].every((length) => length > 0 && length < Infinity))
  );
}

function textureOf(rows: readonly (ViewportLineType | null)[]): DataTexture {
  const width = 1 + Math.max(0, ...rows.map((row) => row?.dashes.length ?? 0));
  const height = Math.max(1, rows.length);
  const data = new Float32Array(width * height * 4);
  rows.forEach((row, index) => {
    if (row === null) {
      return;
    }
    const first = index * width * 4;
    let position = 0;
    row.dashes.forEach(({ dash, gap }, place) => {
      data.set([position, position + dash], first + (place + 1) * 4);
      position += dash + gap;
    });
    data.set([row.dashes.length, position, row.scale === "paper" ? 1 : 0], first);
  });
  const texture = new DataTexture(data, width, height, RGBAFormat, FloatType);
  texture.needsUpdate = true;
  return texture;
}
