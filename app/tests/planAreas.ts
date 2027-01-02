import { hatchSegments, type HatchOrientation, type PlanSegment } from "../src/viewport/PlanGeometry";
import type { ViewportPlanTriangles } from "../src/viewport";
import { isDrawn, planMesh, planOrigin, type LineMesh, type PlanSourceName } from "./planLines";

/*
 * What the buffers of the faces of the floor plan hold (#661, #663), read as WebGL reads them:
 * through the index, from the attributes, the uniforms and the table of the hatch patterns.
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
  if (!isDrawn(host, mesh, "planBuffers")) {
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

/** A triangle of a face in one colour as it is drawn; its corners in project coordinates. */
export interface DrawnFace {
  readonly corners: readonly Pair[];
  readonly color: string;
  readonly opacity: number;
}

/**
 * The triangles of all backgrounds, of the tint of what is highlighted or of the fills of another
 * `source` than the storey, in the order drawn.
 */
export function drawnFaces(
  host: Element,
  name: "backgrounds" | "highlightedAreas" | "fills",
  source: PlanSourceName = "planBuffers",
): DrawnFace[] {
  const mesh = planMesh(host, name, source);
  if (!isDrawn(host, mesh, source)) {
    return [];
  }
  const { geometry, material } = mesh;
  const { position, paint } = geometry.attributes;
  const [originX, originY] = planOrigin(host, source);
  const tint = material as unknown as {
    readonly color: { getHexString(): string };
    readonly opacity: number;
  };
  return Array.from({ length: geometry.drawRange.count / 3 }, (_, triangle): DrawnFace => {
    const vertices = [0, 1, 2].map((corner) => geometry.index.array[triangle * 3 + corner]);
    const looks = vertices.map((vertex) => {
      if (paint === undefined) {
        return { color: `#${tint.color.getHexString()}`, opacity: tint.opacity };
      }
      const [red, green, blue, alpha] = [0, 1, 2, 3].map((part) => paint.array[vertex * 4 + part]);
      const hex = [red, green, blue].map((part) => part.toString(16).padStart(2, "0"));
      return { color: `#${hex.join("")}`, opacity: alpha / 255 };
    });
    if (new Set(looks.map((look) => JSON.stringify(look))).size !== 1) {
      throw new Error("The vertices of a triangle differ.");
    }
    return {
      corners: vertices.map((vertex): Pair => [
        position.array[vertex * 3] + originX,
        position.array[vertex * 3 + 1] + originY,
      ]),
      ...looks[0],
    };
  });
}

/** The area `triangles` cover together, if they do not lie on each other. */
export const areaOfTriangles = (
  triangles: readonly { readonly corners: readonly Pair[] }[],
): number =>
  triangles.reduce((sum, { corners: [a, b, c] }) => {
    const doubled = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    return sum + Math.abs(doubled) / 2;
  }, 0);

/** Whether `point` lies in one of `triangles`. */
export const covers = (
  triangles: readonly { readonly corners: readonly Pair[] }[],
  [x, y]: Pair,
): boolean =>
  triangles.some(({ corners }) => {
    const sides = corners.map(([ax, ay], corner) => {
      const [bx, by] = corners[(corner + 1) % 3];
      return (bx - ax) * (y - ay) - (by - ay) * (x - ax);
    });
    return sides.every((side) => side >= 0) || sides.every((side) => side <= 0);
  });

/**
 * The convex polygons of a component as the backend gives them (#662): f32 from an anchor on, each
 * a fan around its second corner; `areas`: what is left of the outlines without their cut-outs. The viewport itself cuts a rectangle along the other diagonal.
 */
export function backendTriangles(
  fills: readonly (readonly Pair[])[],
  outlines: readonly (readonly Pair[])[],
  areas?: readonly (readonly Pair[])[],
): ViewportPlanTriangles {
  const anchor = outlines[0][0];
  const positions: number[] = [];
  const indices: number[] = [];
  const polygonOf = (points: readonly Pair[]) => {
    const [firstVertex, start] = [positions.length / 2, indices.length];
    points.forEach(([x, y]) => positions.push(x - anchor[0], y - anchor[1]));
    for (let corner = 2; corner < points.length; corner += 1) {
      const next = (corner + 1) % points.length;
      indices.push(firstVertex + 1, firstVertex + corner, firstVertex + next);
    }
    return { firstVertex, vertexCount: points.length, start, count: indices.length - start };
  };
  const drawn = { fills: fills.map(polygonOf), outlines: outlines.map(polygonOf) };
  return {
    anchor,
    ...drawn,
    areas: areas?.map(polygonOf) ?? drawn.outlines,
    positions: Float32Array.from(positions),
    indices: Uint32Array.from(indices),
  };
}
