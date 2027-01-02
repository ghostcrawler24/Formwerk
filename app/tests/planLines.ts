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
  readonly visible: boolean;
  readonly children: readonly unknown[];
  readonly matrix: { readonly elements: readonly number[] };
}

/**
 * What draws buffers in the floor plan: the storey itself, or beside it the underlay, the overlaid
 * branches, the preview of the AI, the marks of a merge and the base of a comparison (#664).
 */
export type PlanSourceName =
  | "planBuffers"
  | "underlay"
  | "overlays"
  | "proposed"
  | "marks"
  | "comparison";

function groupOf(host: Element, source: PlanSourceName): Node {
  return (viewportScene(host) as unknown as Node).children.find(
    (child) => (child as Node).name === source,
  ) as Node;
}

/** The mesh with the name `name` that draws a buffer of the storey, or of another `source`. */
export function planMesh(
  host: Element,
  name: string,
  source: PlanSourceName = "planBuffers",
): LineMesh {
  return planMeshes(host, source).find((mesh) => mesh.name === name)!;
}

/** All meshes that draw the buffers of a source, those that draw nothing now too. */
export const planMeshes = (host: Element, source: PlanSourceName = "planBuffers"): LineMesh[] =>
  groupOf(host, source).children as readonly unknown[] as LineMesh[];

/** All {@link PlanSourceName}s. */
const SOURCES: readonly string[] = [
  "planBuffers",
  "underlay",
  "overlays",
  "proposed",
  "marks",
  "comparison",
] satisfies PlanSourceName[];

/**
 * The visible meshes of all sources in the order in which three.js draws them: by the render
 * order of the group, then of the mesh, then by age. All of them are transparent and in one plane.
 */
export function drawnSources(host: Element): string[] {
  const { children } = viewportScene(host) as unknown as { readonly children: readonly unknown[] };
  type Sorted = Node & LineMesh & { readonly id: number };
  return (children as readonly Sorted[])
    .filter(({ name }) => SOURCES.includes(name))
    .filter(({ visible }) => visible)
    .flatMap((group) =>
      (group.children as readonly Sorted[])
        .filter(({ visible }) => visible)
        .map((mesh) => ({
          name: `${group.name} ${mesh.name}`,
          keys: [group.renderOrder, mesh.renderOrder, mesh.id],
        })),
    )
    .sort((one, other) => {
      const differs = one.keys.findIndex((key, index) => key !== other.keys[index]);
      return one.keys[differs] - other.keys[differs];
    })
    .map(({ name }) => name);
}

/** Whether `mesh` of `source` is drawn: a source that is switched off keeps its meshes. */
export const isDrawn = (host: Element, mesh: LineMesh, source: PlanSourceName): boolean =>
  mesh.visible && groupOf(host, source).visible;

/** The mesh of all lines, or the one that draws the highlighted ones again. */
export const lineMesh = (host: Element, name: "lines" | "highlightedLines" = "lines"): LineMesh =>
  planMesh(host, name);

/** The project point the positions in the buffers of a source are relative to. */
export function planOrigin(
  host: Element,
  source: PlanSourceName = "planBuffers",
): [number, number] {
  const { elements } = groupOf(host, source).matrix;
  return [elements[12], elements[13]];
}

/** The pieces `mesh` draws, in the order it draws them, in project coordinates. */
export function drawnPieces(
  host: Element,
  name: "lines" | "highlightedLines" = "lines",
  source: PlanSourceName = "planBuffers",
): DrawnPiece[] {
  const mesh = planMesh(host, name, source);
  if (!isDrawn(host, mesh, source)) {
    return [];
  }
  const { attributes, index, drawRange } = mesh.geometry;
  const [originX, originY] = planOrigin(host, source);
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
