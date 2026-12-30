import { viewportScene } from "../src/viewport/Viewport";

/*
 * What the line buffer of the floor plan holds (#660), read as WebGL reads it: through the index,
 * from the attributes and the uniforms. The tests know three.js only by these shapes.
 */

interface Attribute {
  readonly array: ArrayLike<number>;
  readonly itemSize: number;
  /** Counts how often it was to be loaded anew. */
  readonly version: number;
  readonly updateRanges: { start: number; count: number }[];
  clearUpdateRanges(): void;
}

export interface LineMesh {
  readonly name: string;
  readonly visible: boolean;
  readonly renderOrder: number;
  readonly geometry: {
    readonly attributes: Readonly<Record<string, Attribute>>;
    readonly index: Attribute;
    readonly drawRange: { readonly count: number };
    addEventListener(type: "dispose", listener: () => void): void;
  };
  readonly material: {
    readonly uniforms: Readonly<Record<string, { value: unknown }>>;
  };
}

/** A straight piece as it is drawn. */
export interface DrawnPiece {
  readonly from: readonly [number, number];
  readonly to: readonly [number, number];
  /** The length of its line before it. */
  readonly run: number;
  readonly color: string;
  readonly opacity: number;
  readonly penWidth: number;
  /** The dashes of its Line Type, its lengths as in the scene; `null`: solid. */
  readonly pattern: readonly number[] | null;
}

interface Node {
  readonly name: string;
  readonly children: readonly unknown[];
  readonly matrix: { readonly elements: readonly number[] };
}

function groupOf(host: Element): Node {
  return (viewportScene(host) as unknown as Node).children.find(
    (child) => (child as Node).name === "planBuffers",
  ) as Node;
}

/** The mesh with the name `name` that draws a buffer of the storey. */
export function planMesh(host: Element, name: string): LineMesh {
  return planMeshes(host).find((mesh) => mesh.name === name)!;
}

/** All meshes that draw the buffers of the storey, those that draw nothing now too. */
export const planMeshes = (host: Element): LineMesh[] =>
  groupOf(host).children as readonly unknown[] as LineMesh[];

/** The mesh of all lines, or the one that draws the highlighted ones again. */
export const lineMesh = (host: Element, name: "lines" | "highlightedLines" = "lines"): LineMesh =>
  planMesh(host, name);

/** The project point the positions in the buffers are relative to. */
export function planOrigin(host: Element): [number, number] {
  const { elements } = groupOf(host).matrix;
  return [elements[12], elements[13]];
}

/** The pieces `mesh` draws, in the order it draws them, in project coordinates. */
export function drawnPieces(
  host: Element,
  name: "lines" | "highlightedLines" = "lines",
): DrawnPiece[] {
  const mesh = lineMesh(host, name);
  if (!mesh.visible) {
    return [];
  }
  const { attributes, index, drawRange } = mesh.geometry;
  const [originX, originY] = planOrigin(host);
  const at = (attribute: string, vertex: number): number[] => {
    const { array, itemSize } = attributes[attribute];
    return Array.from({ length: itemSize }, (_, item) => array[vertex * itemSize + item]);
  };
  return Array.from({ length: drawRange.count / 6 }, (_, piece): DrawnPiece => {
    const vertices = Array.from({ length: 6 }, (_, place) => index.array[piece * 6 + place]);
    const [start, end, left] = vertices;
    const point = (vertex: number): [number, number] => {
      const [x, y] = at("position", vertex);
      return [x + originX, y + originY];
    };
    // Two triangles on the four vertices of one piece, all with the same look.
    if (vertices.join() !== [start, end, left, start, left, start + 3].join() || start % 4 !== 0) {
      throw new Error(`Not a piece: ${vertices.join()}`);
    }
    const look = [...at("paint", start), ...at("pen", start)].join();
    if ([1, 2, 3].some((corner) => [...at("paint", start + corner), ...at("pen", start + corner)].join() !== look)) {
      throw new Error("The vertices of a piece differ.");
    }
    const [red, green, blue, alpha] = at("paint", start);
    const [penWidth, row] = at("pen", start);
    return {
      from: point(start),
      to: point(end),
      run: at("run", start)[0],
      color: `#${[red, green, blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`,
      opacity: alpha / 255,
      penWidth,
      pattern: row < 0 ? null : patternAt(mesh, row),
    };
  });
}

/** Row `row` of the table of Line Types: 1 for lengths on paper, then its dashes. */
function patternAt(mesh: LineMesh, row: number): number[] {
  const { data, width } = (
    mesh.material.uniforms.lineTypes.value as {
      readonly image: { readonly data: ArrayLike<number>; readonly width: number };
    }
  ).image;
  const texel = (column: number) =>
    [0, 1, 2, 3].map((part) => data[(row * width + column) * 4 + part]);
  const [count, period, paper] = texel(0);
  return [
    paper,
    period,
    ...Array.from({ length: count }, (_, dash) => texel(dash + 1).slice(0, 2)).flat(),
  ];
}
