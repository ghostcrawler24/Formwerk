import { hatchSegments, type HatchOrientation, type PlanSegment } from "../src/viewport/PlanGeometry";
import { planMesh, planOrigin, type LineMesh } from "./planLines";

/*
 * What the area buffer of the floor plan holds (#661), read as WebGL reads it: through the index,
 * from the attributes, the uniforms and the table of the hatch patterns.
 */

type Pair = readonly [number, number];

/** A family of hatch lines as the shader reads it: `line` of a pattern coordinate, whole on a line. */
interface DrawnFamily {
  readonly across: Pair;
  readonly shift: number;
}

/** A triangle as it is drawn; its corners in project coordinates. */
export interface DrawnTriangle {
  readonly corners: readonly Pair[];
  /** The coordinate of each corner in the pattern. */
  readonly hatch: readonly Pair[];
  /** The change of that coordinate per metre along x and along y. */
  readonly axes: readonly number[];
  readonly color: string;
  readonly opacity: number;
  readonly penWidth: number;
  /** The families of its pattern; `null`: a solid fill. */
  readonly families: readonly DrawnFamily[] | null;
}

/** The mesh of all solid fills and hatches of the storey. */
export const areaMesh = (host: Element): LineMesh => planMesh(host, "areas");

/** The triangles the mesh draws, in the order it draws them. */
export function drawnTriangles(host: Element): DrawnTriangle[] {
  const mesh = areaMesh(host);
  if (!mesh.visible) {
    return [];
  }
  const { attributes, index, drawRange } = mesh.geometry;
  const [originX, originY] = planOrigin(host);
  const at = (attribute: string, vertex: number): number[] => {
    const { array, itemSize } = attributes[attribute];
    return Array.from({ length: itemSize }, (_, item) => array[vertex * itemSize + item]);
  };
  return Array.from({ length: drawRange.count / 3 }, (_, triangle): DrawnTriangle => {
    const vertices = [0, 1, 2].map((corner) => index.array[triangle * 3 + corner]);
    const looks = vertices.map((vertex) =>
      ["paint", "pen", "axes"].flatMap((name) => at(name, vertex)).join(),
    );
    if (new Set(looks).size !== 1) {
      throw new Error("The vertices of a triangle differ.");
    }
    const [red, green, blue, alpha] = at("paint", vertices[0]);
    const [penWidth, row] = at("pen", vertices[0]);
    return {
      corners: vertices.map((vertex): Pair => {
        const [x, y] = at("position", vertex);
        return [x + originX, y + originY];
      }),
      hatch: vertices.map((vertex) => at("hatch", vertex) as unknown as Pair),
      axes: at("axes", vertices[0]),
      color: `#${[red, green, blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`,
      opacity: alpha / 255,
      penWidth,
      families: row < 0 ? null : familiesAt(mesh, row),
    };
  });
}

/** Row `row` of the table of hatch patterns. */
function familiesAt(mesh: LineMesh, row: number): DrawnFamily[] {
  const { data, width } = (
    mesh.material.uniforms.hatches.value as {
      readonly image: { readonly data: ArrayLike<number>; readonly width: number };
    }
  ).image;
  const texel = (column: number) => [0, 1, 2].map((part) => data[(row * width + column) * 4 + part]);
  return Array.from({ length: texel(0)[0] }, (_, family) => {
    const [x, y, shift] = texel(family + 1);
    return { across: [x, y], shift };
  });
}

/**
 * The pieces of the hatch lines in `polygon`, one that is drawn in project coordinates, worked out
 * from the numbers of its first triangle: where the shader finds a line, cut at the edges.
 */
export function drawnHatchLines(host: Element, polygon: readonly Pair[]): PlanSegment[] {
  const inside = drawnTriangles(host).find(({ corners }) =>
    corners.every(([x, y]) =>
      polygon.some(([atX, atY]) => Math.hypot(atX - x, atY - y) < 1e-4),
    ),
  );
  if (inside === undefined) {
    throw new Error("The area is not drawn.");
  }
  const { corners, hatch, axes, families } = inside;
  // Back from the pattern to the plan: the inverse of `axes`.
  const [ux, vx, uy, vy] = axes;
  const determinant = ux * vy - uy * vx;
  const xAxis: Pair = [vy / determinant, -vx / determinant];
  const yAxis: Pair = [-uy / determinant, ux / determinant];
  const orientation: HatchOrientation = {
    origin: [
      corners[0][0] - hatch[0][0] * xAxis[0] - hatch[0][1] * yAxis[0],
      corners[0][1] - hatch[0][0] * xAxis[1] - hatch[0][1] * yAxis[1],
    ],
    xAxis,
    yAxis,
  };
  return (families ?? []).flatMap(({ across: [x, y], shift }) => {
    const spacing = 1 / Math.hypot(x, y);
    const angle = (Math.atan2(-x, y) * 180) / Math.PI;
    return hatchSegments(polygon, angle, spacing, -shift * spacing, orientation);
  });
}
