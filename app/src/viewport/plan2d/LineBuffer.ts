import { BufferGeometry, Group, Mesh, Sphere } from "three";

import type { PlanCoordinates } from "../PlanGeometry";
import type { LineMaterials } from "./LineMaterials";
import {
  drawnPieces,
  geometryOn,
  INDICES,
  type LineAttributes,
  lineAttributes,
  type LineLook,
  type Pieces,
  TRIANGLES,
  uploadPieces,
  VERTICES,
  writeLook,
  writePieces,
} from "./LineVertices";
import { Ranges } from "./Ranges";

/** The least room of a buffer, in pieces; below it, gaps are not worth a thought. */
const MIN_CAPACITY = 1024;
/** The room of a new buffer for each piece it holds. */
const GROWTH = 1.5;
/** The share of gaps above which the buffer is built anew without them. */
const MAX_GAPS = 1 / 3;
/** How far the middle of the plan may move from the origin before that follows, in metres. */
const MAX_ORIGIN_DISTANCE = 250;

/** The lines of a component, which share a range of the buffer. */
export interface LineBlock {
  readonly lines: readonly { readonly pieces: Pieces; look: LineLook }[];
}

/** The line at `line` in `block`. */
export interface LinePlace {
  readonly block: LineBlock;
  readonly line: number;
}

/** What was written over in place, for the `DrawCount`; its `userData` of a mesh names it. */
export interface RangeWrites {
  /** Ranges written whole. */
  written: number;
  /** Ranges of which only the look was written. */
  painted: number;
}

/** Where a block lies: the first piece of each of its lines and the one after the last. */
type Placed = readonly number[];

/**
 * All lines of a storey in one buffer (#660, ADR 0024): one draw call, and one more for those
 * highlighted, drawn again over everything of the plan.
 *
 * A block keeps its range as long as it is shown, so a change writes only the ranges of new
 * blocks. The order in which lines are drawn is in the index alone, wherever their vertices lie;
 * nothing points at a gap. Positions are relative to a common origin near the middle of the plan,
 * which the matrix of {@link group} carries, so that f32 is exact enough.
 */
export class LineBuffer {
  /** The meshes `lines` and `highlightedLines`, for the scene of three.js. */
  readonly group = new Group();
  readonly #drawn: Mesh;
  readonly #highlighted: Mesh;
  readonly #writes: RangeWrites = { written: 0, painted: 0 };
  /** `null` while there is nothing to draw. */
  #attributes: LineAttributes | null = null;
  #ranges = new Ranges(0);
  #origin: PlanCoordinates | null = null;
  readonly #placed = new Map<LineBlock, Placed>();
  #order: readonly LinePlace[] = [];
  #highlightedBlocks: ReadonlySet<LineBlock> = new Set();

  /** Draws with `materials`, the lines at `order` and the highlighted ones at `highlightOrder`. */
  constructor(materials: LineMaterials, order: number, highlightOrder: number) {
    const meshOf = (name: string, role: string, material: LineMaterials["drawn"], at: number) => {
      const mesh = new Mesh(undefined, material);
      mesh.name = name;
      mesh.userData.role = role;
      mesh.renderOrder = at;
      mesh.matrixAutoUpdate = false;
      mesh.visible = false;
      // It is as large as the plan, and three.js would measure the gaps too.
      mesh.frustumCulled = false;
      return mesh;
    };
    this.#drawn = meshOf("lines", "line", materials.drawn, order);
    this.#drawn.userData.writes = this.#writes;
    this.#highlighted = meshOf(
      "highlightedLines",
      "highlight",
      materials.highlighted,
      highlightOrder,
    );
    this.group.name = "planLines";
    this.group.matrixAutoUpdate = false;
    this.group.add(this.#drawn, this.#highlighted);
  }

  /**
   * Shows the lines of `order`, all lines of `blocks`, one over the other in this order; `middle`
   * is the middle of the plan. A block shown before keeps its range and must be the same but for
   * its looks, see {@link paint}.
   */
  show(
    blocks: readonly LineBlock[],
    order: readonly LinePlace[],
    middle: PlanCoordinates,
  ): void {
    const shown = new Set(blocks);
    for (const [block, places] of this.#placed) {
      if (!shown.has(block)) {
        this.#ranges.give(places[0], sizeOf(places));
        this.#placed.delete(block);
      }
    }
    if (!this.#follows(middle) || !this.#add(blocks) || this.#hasTooManyGaps()) {
      this.#rebuild(blocks, middle);
    }
    this.#order = order;
    this.#writeIndex(this.#drawn, order);
    this.#writeHighlight();
  }

  /** Writes the looks of `block` after they changed; one not shown yet {@link show} writes. */
  paint(block: LineBlock): void {
    const places = this.#placed.get(block);
    if (places === undefined || this.#attributes === null) {
      return;
    }
    this.#writeLooks(this.#attributes, block, places);
    uploadPieces(this.#attributes, places[0], sizeOf(places), "look");
    this.#writes.painted += 1;
  }

  /** Highlights the lines of `blocks`, as far as they are shown, instead of those before. */
  highlight(blocks: ReadonlySet<LineBlock>): void {
    this.#highlightedBlocks = blocks;
    this.#writeHighlight();
  }

  /** Shows nothing and frees the buffer. */
  clear(): void {
    this.#free();
    this.#placed.clear();
    this.#order = [];
    this.#highlightedBlocks = new Set();
    this.#origin = null;
    this.#ranges = new Ranges(0);
  }

  /** Whether the origin is near enough to `middle`. */
  #follows(middle: PlanCoordinates): boolean {
    return (
      this.#origin !== null &&
      Math.hypot(middle[0] - this.#origin[0], middle[1] - this.#origin[1]) <= MAX_ORIGIN_DISTANCE
    );
  }

  /** Writes those of `blocks` that have no range yet; `false` if there is no room for them. */
  #add(blocks: readonly LineBlock[]): boolean {
    const added: [LineBlock, Placed][] = [];
    for (const block of blocks) {
      if (!this.#placed.has(block)) {
        const sizes = block.lines.map(({ pieces }) => drawnPieces(pieces));
        const start = this.#ranges.take(sizes.reduce((sum, size) => sum + size, 0));
        if (start === null) {
          return false;
        }
        const places = [start];
        sizes.forEach((size, line) => places.push(places[line] + size));
        added.push([block, places]);
      }
    }
    for (const [block, places] of added) {
      this.#placed.set(block, places);
      if (this.#attributes !== null && sizeOf(places) > 0) {
        for (const [line, { pieces }] of block.lines.entries()) {
          writePieces(this.#attributes, places[line], pieces, this.#origin!);
        }
        this.#writeLooks(this.#attributes, block, places);
        uploadPieces(this.#attributes, places[0], sizeOf(places), "all");
        this.#writes.written += 1;
      }
    }
    return true;
  }

  #hasTooManyGaps(): boolean {
    const { end, free } = this.#ranges;
    return end > MIN_CAPACITY && free > end * MAX_GAPS;
  }

  /** Builds the buffer anew with `blocks` alone, without gaps and with room to grow. */
  #rebuild(blocks: readonly LineBlock[], middle: PlanCoordinates): void {
    this.#free();
    this.#placed.clear();
    if (!this.#follows(middle)) {
      this.#origin = [Math.round(middle[0]), Math.round(middle[1])];
      this.group.matrix.makeTranslation(this.#origin[0], this.#origin[1], 0);
      this.group.matrixWorldNeedsUpdate = true;
    }
    const pieces = blocks
      .flatMap(({ lines }) => lines)
      .reduce((sum, line) => sum + drawnPieces(line.pieces), 0);
    const capacity = Math.max(MIN_CAPACITY, Math.ceil(pieces * GROWTH));
    this.#ranges = new Ranges(capacity);
    // three.js cannot enlarge a buffer: these are new ones, for both meshes at once.
    this.#attributes = lineAttributes(capacity);
    for (const mesh of this.#meshes()) {
      mesh.geometry = geometryOn(this.#attributes, capacity);
      // For sorting three.js asks for its middle, which in one plane says nothing.
      mesh.geometry.boundingSphere = new Sphere();
    }
    this.#add(blocks);
  }

  #writeLooks(attributes: LineAttributes, { lines }: LineBlock, places: Placed): void {
    lines.forEach(({ look }, line) => {
      writeLook(attributes, places[line], places[line + 1] - places[line], look);
    });
  }

  #writeHighlight(): void {
    this.#writeIndex(
      this.#highlighted,
      this.#order.filter(({ block }) => this.#highlightedBlocks.has(block)),
    );
  }

  /** Has `mesh` draw the lines of `order` in this order; only what differs is loaded anew. */
  #writeIndex(mesh: Mesh, order: readonly LinePlace[]): void {
    const { index } = mesh.geometry;
    if (index === null) {
      return;
    }
    const { array } = index;
    let [place, first, last] = [0, Infinity, -1];
    for (const { block, line } of order) {
      const places = this.#placed.get(block)!;
      for (let piece = places[line]; piece < places[line + 1]; piece += 1) {
        for (let corner = 0; corner < INDICES; corner += 1) {
          const vertex = piece * VERTICES + TRIANGLES[corner];
          if (array[place] !== vertex) {
            array[place] = vertex;
            first = Math.min(first, place);
            last = place;
          }
          place += 1;
        }
      }
    }
    if (last >= 0) {
      index.addUpdateRange(first, last - first + 1);
      index.needsUpdate = true;
    }
    mesh.geometry.setDrawRange(0, place);
    mesh.visible = place > 0;
  }

  /**
   * Frees the buffers. Both geometries go at once: disposing one alone would free the attributes
   * under the other.
   */
  #free(): void {
    for (const mesh of this.#meshes()) {
      mesh.geometry.dispose();
      mesh.geometry = new BufferGeometry();
      mesh.visible = false;
    }
    this.#attributes = null;
  }

  #meshes(): Mesh[] {
    return [this.#drawn, this.#highlighted];
  }
}

const sizeOf = (places: Placed): number => places[places.length - 1] - places[0];
