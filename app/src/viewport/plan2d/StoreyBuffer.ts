import {
  BufferAttribute,
  BufferGeometry,
  DynamicDrawUsage,
  type Material,
  Mesh,
  Sphere,
} from "three";

import type { PlanCoordinates } from "../PlanGeometry";
import type { PlanSource } from "./PlanOrigin";
import { Ranges } from "./Ranges";
import { srgbBytesOf } from "./Srgb";

/** The least room of a buffer, in places; below it, gaps are not worth a thought. */
const MIN_CAPACITY = 1024;
/** The room of a new buffer for each place it holds. */
const GROWTH = 1.5;
/** The share of gaps above which the buffer is built anew without them. */
const MAX_GAPS = 1 / 3;

/** How something in a buffer is drawn. */
export interface Look {
  /** A CSS colour. */
  readonly color: string;
  /** 0 to 1. */
  readonly opacity: number;
  /** The width of its pen, in millimetres on paper. */
  readonly penWidth: number;
  /** Its row in the table of its shader, of Line Types or hatch patterns, or `SOLID`. */
  readonly row: number;
}

/** Something a component draws in a buffer, e.g. a line or an area. */
export interface BufferItem {
  /** Left out where the {@link BufferLayout} has no look. */
  look?: Look;
}

/** What a component draws in a buffer; it shares a range. */
export interface Block<Item extends BufferItem> {
  readonly items: readonly Item[];
}

/** The item at `item` in `block`. */
export interface Place<Item extends BufferItem> {
  readonly block: Block<Item>;
  readonly item: number;
}

export type Attributes<Name extends string> = Readonly<Record<Name, BufferAttribute>>;

/** The attributes of the look: colour and opacity; width of the pen and row of the table. */
type LookName = "paint" | "pen";

/**
 * How the items of a role lie in a buffer. Their geometry never depends on the pen, the paper scale
 * or the zoom; a range is handed out in places of {@link vertices} vertices each.
 */
export interface BufferLayout<Item extends BufferItem, Name extends string> {
  /** The attributes of the geometry and how many numbers each has per vertex. */
  readonly geometry: Readonly<Record<Name, number>>;
  /** The attributes of the look its materials read. */
  readonly look: readonly LookName[];
  /** The vertices of a place. */
  readonly vertices: number;
  /** How many places `item` takes. */
  placesOf(item: Item): number;
  /** How many indices draw `item`, three per triangle. */
  indicesOf(item: Item): number;
  /** The index at `at` among those of `item`, counted from its first vertex. */
  indexAt(item: Item, at: number): number;
  /** Writes the geometry of `item` from the vertex `first` on, relative to `origin`. */
  write(attributes: Attributes<Name>, first: number, item: Item, origin: PlanCoordinates): void;
}

/**
 * What a buffer of the floor plan draws: the backgrounds of the cut areas, all solid fills and
 * hatches (`"fill"`), all lines, and over them, of the highlighted components alone, the areas a
 * click hits (`"pick"`) and the lines again (`"highlight"`).
 */
export type PlanRole = "background" | "fill" | "line" | "pick" | "highlight";

/** How a mesh draws a buffer. */
export interface BufferMesh {
  readonly name: string;
  /** What it counts under, see `DrawCount`. */
  readonly role: PlanRole;
  readonly material: Material;
  /** Its render order. */
  readonly order: number;
}

/** What was written over in place, for the `DrawCount`; its `userData` of a mesh names it. */
export interface RangeWrites {
  /** Ranges written whole. */
  written: number;
  /** Ranges of which only the look was written. */
  painted: number;
}

/** The attributes of a buffer; of the look only those its layout names. */
type Written<Name extends string> = Attributes<Name> & Partial<Attributes<LookName>>;

/** Where a block lies: the first place of each of its items and the one after the last. */
type Placed = readonly number[];

/**
 * All that a role draws of a storey in one buffer (ADR 0024): one draw call, and one more for what
 * is highlighted, drawn over everything of the plan with an index of its own. So a highlight leaves
 * the drawing as it is.
 *
 * A block keeps its range as long as it is shown, so a change writes only the ranges of new
 * blocks. The order in which items are drawn, and whether they are, is in the index alone, wherever
 * their vertices lie; nothing points at a gap. Positions are relative to the origin of its
 * {@link PlanSource}.
 */
export class StoreyBuffer<Item extends BufferItem, Name extends string> {
  readonly #layout: BufferLayout<Item, Name>;
  readonly #source: PlanSource;
  readonly #drawn: Mesh | null;
  readonly #highlighted: Mesh | null;
  readonly #writes: RangeWrites = { written: 0, painted: 0 };
  /** `null` while there is nothing to draw. */
  #attributes: Written<Name> | null = null;
  #ranges = new Ranges(0);
  /** How many indices the geometries have room for. */
  #indices = 0;
  /** The origin all of it is written relative to. */
  #writtenFrom: PlanCoordinates | null = null;
  readonly #placed = new Map<Block<Item>, Placed>();
  #order: readonly Place<Item>[] = [];
  #highlightedBlocks: ReadonlySet<Block<Item>> = new Set();

  /**
   * Draws all as `drawn` and what is highlighted as `highlighted`, either only if given, in the
   * group of `source`.
   */
  constructor(
    layout: BufferLayout<Item, Name>,
    source: PlanSource,
    { drawn, highlighted }: { readonly drawn?: BufferMesh; readonly highlighted?: BufferMesh },
  ) {
    const meshOf = (of: BufferMesh | undefined): Mesh | null => {
      if (of === undefined) {
        return null;
      }
      const { name, role, material, order } = of;
      const mesh = new Mesh(undefined, material);
      mesh.name = name;
      mesh.userData.role = role;
      mesh.renderOrder = order;
      mesh.matrixAutoUpdate = false;
      mesh.visible = false;
      // It is as large as the plan, and three.js would measure the gaps too.
      mesh.frustumCulled = false;
      source.group.add(mesh);
      return mesh;
    };
    this.#layout = layout;
    this.#source = source;
    this.#drawn = meshOf(drawn);
    this.#highlighted = meshOf(highlighted);
    // The buffer counts once, though two meshes draw it.
    const [counted] = this.#meshes();
    counted.userData.writes = this.#writes;
  }

  /**
   * Shows the items of `order`, all of them of `blocks`, one over the other in this order. An item
   * `order` leaves out is not drawn, but stays in the buffer. A block shown before keeps its range
   * and must be the same but for its looks, see {@link paint}.
   */
  show(blocks: readonly Block<Item>[], order: readonly Place<Item>[]): void {
    const shown = new Set(blocks);
    for (const [block, places] of this.#placed) {
      if (!shown.has(block)) {
        this.#ranges.give(places[0], sizeOf(places));
        this.#placed.delete(block);
      }
    }
    const indices = order.reduce(
      (sum, { block, item }) => sum + this.#layout.indicesOf(block.items[item]),
      0,
    );
    if (
      this.#writtenFrom !== this.#source.at ||
      indices > this.#indices ||
      !this.#add(blocks) ||
      this.#hasTooManyGaps()
    ) {
      this.#rebuild(blocks, indices);
    }
    this.#order = order;
    this.#writeIndex(this.#drawn, order);
    this.#writeHighlight();
  }

  /** Writes the looks of `block` after they changed; one not shown yet {@link show} writes. */
  paint(block: Block<Item>): void {
    const places = this.#placed.get(block);
    if (places === undefined || this.#attributes === null || sizeOf(places) === 0) {
      return;
    }
    this.#writeLooks(this.#attributes, block, places);
    this.#upload(this.#layout.look, places);
    this.#writes.painted += 1;
  }

  /** Highlights the items of `blocks`, as far as they are shown, instead of those before. */
  highlight(blocks: ReadonlySet<Block<Item>>): void {
    this.#highlightedBlocks = blocks;
    this.#writeHighlight();
  }

  /** Shows nothing and frees the buffer. */
  clear(): void {
    this.#free();
    this.#placed.clear();
    this.#order = [];
    this.#highlightedBlocks = new Set();
    this.#writtenFrom = null;
    this.#ranges = new Ranges(0);
    this.#indices = 0;
  }

  /** Writes those of `blocks` that have no range yet; `false` if there is no room for them. */
  #add(blocks: readonly Block<Item>[]): boolean {
    const added: [Block<Item>, Placed][] = [];
    for (const block of blocks) {
      if (!this.#placed.has(block)) {
        const sizes = block.items.map((item) => this.#layout.placesOf(item));
        const start = this.#ranges.take(sizes.reduce((sum, size) => sum + size, 0));
        if (start === null) {
          return false;
        }
        const places = [start];
        sizes.forEach((size, item) => places.push(places[item] + size));
        added.push([block, places]);
      }
    }
    for (const [block, places] of added) {
      this.#placed.set(block, places);
      if (this.#attributes !== null && sizeOf(places) > 0) {
        for (const [index, item] of block.items.entries()) {
          const first = places[index] * this.#layout.vertices;
          this.#layout.write(this.#attributes, first, item, this.#source.at);
        }
        this.#writeLooks(this.#attributes, block, places);
        this.#upload(Object.keys(this.#attributes) as (Name | LookName)[], places);
        this.#writes.written += 1;
      }
    }
    return true;
  }

  #hasTooManyGaps(): boolean {
    const { end, free } = this.#ranges;
    return end > MIN_CAPACITY && free > end * MAX_GAPS;
  }

  /**
   * Builds the buffer anew with `blocks` alone, which `indices` indices draw, without gaps and with
   * room to grow.
   */
  #rebuild(blocks: readonly Block<Item>[], indices: number): void {
    this.#free();
    this.#placed.clear();
    this.#writtenFrom = this.#source.at;
    const places = blocks
      .flatMap(({ items }) => items)
      .reduce((sum, item) => sum + this.#layout.placesOf(item), 0);
    const roomFor = (count: number) => Math.max(MIN_CAPACITY, Math.ceil(count * GROWTH));
    this.#ranges = new Ranges(roomFor(places));
    this.#indices = roomFor(indices);
    // three.js cannot enlarge a buffer: these are new ones, for all meshes at once.
    this.#attributes = attributesOf(this.#layout, roomFor(places));
    for (const mesh of this.#meshes()) {
      mesh.geometry = geometryOn(this.#attributes, this.#indices);
    }
    this.#add(blocks);
  }

  #writeLooks(
    { paint, pen }: Partial<Attributes<LookName>>,
    { items }: Block<Item>,
    places: Placed,
  ): void {
    const { vertices } = this.#layout;
    items.forEach(({ look }, item) => {
      if (look === undefined) {
        return;
      }
      // sRGB in and out: the shader hands the bytes on as they are.
      const rgba = [...srgbBytesOf(look.color), Math.round(look.opacity * 255)];
      for (
        let vertex = places[item] * vertices;
        vertex < places[item + 1] * vertices;
        vertex += 1
      ) {
        paint?.array.set(rgba, vertex * 4);
        pen?.setXY(vertex, look.penWidth, look.row);
      }
    });
  }

  /** Has the next frame load the attributes `names` at `places` anew. */
  #upload(names: readonly (Name | LookName)[], places: Placed): void {
    for (const name of names) {
      const attribute: BufferAttribute = this.#attributes![name]!;
      const size = this.#layout.vertices * attribute.itemSize;
      attribute.addUpdateRange(places[0] * size, sizeOf(places) * size);
      attribute.needsUpdate = true;
    }
  }

  #writeHighlight(): void {
    if (this.#highlighted !== null) {
      this.#writeIndex(
        this.#highlighted,
        this.#order.filter(({ block }) => this.#highlightedBlocks.has(block)),
      );
    }
  }

  /** Has `mesh` draw the items of `order` in this order; only what differs is loaded anew. */
  #writeIndex(mesh: Mesh | null, order: readonly Place<Item>[]): void {
    const index = mesh?.geometry.index ?? null;
    if (mesh === null || index === null) {
      return;
    }
    const { array } = index;
    let [place, first, last] = [0, Infinity, -1];
    for (const { block, item: number } of order) {
      const item = block.items[number];
      const start = this.#placed.get(block)![number] * this.#layout.vertices;
      const count = this.#layout.indicesOf(item);
      for (let at = 0; at < count; at += 1) {
        const vertex = start + this.#layout.indexAt(item, at);
        if (array[place] !== vertex) {
          array[place] = vertex;
          first = Math.min(first, place);
          last = place;
        }
        place += 1;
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
   * Frees the buffers. All geometries go at once: disposing one alone would free the attributes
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
    return [this.#drawn, this.#highlighted].filter((mesh) => mesh !== null);
  }
}

const sizeOf = (places: Placed): number => places[places.length - 1] - places[0];

/** Attributes of `layout` and of the look with room for `capacity` places. */
function attributesOf<Item extends BufferItem, Name extends string>(
  { geometry, look, vertices }: BufferLayout<Item, Name>,
  capacity: number,
): Written<Name> {
  const count = capacity * vertices;
  const numbers = Object.entries<number>(geometry).map(([name, itemSize]) => [
    name,
    new BufferAttribute(new Float32Array(count * itemSize), itemSize),
  ]);
  const looks = look.map((name) => [
    name,
    name === "paint"
      ? new BufferAttribute(new Uint8Array(count * 4), 4, true)
      : new BufferAttribute(new Float32Array(count * 2), 2),
  ]);
  const attributes = Object.fromEntries([...numbers, ...looks]) as Written<Name>;
  for (const attribute of Object.values<BufferAttribute>(attributes)) {
    attribute.setUsage(DynamicDrawUsage);
  }
  return attributes;
}

/** A geometry on `attributes` with an index of its own, with room for `indices`. */
function geometryOn(
  attributes: Readonly<Record<string, BufferAttribute>>,
  indices: number,
): BufferGeometry {
  const geometry = new BufferGeometry();
  for (const [name, attribute] of Object.entries(attributes)) {
    geometry.setAttribute(name, attribute);
  }
  const index = new BufferAttribute(new Uint32Array(indices), 1);
  index.setUsage(DynamicDrawUsage);
  // For sorting three.js asks for its middle, which in one plane says nothing.
  geometry.boundingSphere = new Sphere();
  return geometry.setIndex(index);
}
