import type { NewSlabCutout, OutlinePoint, SceneSlab } from "../../BackendClient";
import { anglesAlong, withAngles } from "../../../plan/EdgeAngles";
import { PLANE_TOLERANCE } from "../../../plan/Plane";
import {
  crossesItself,
  difference,
  enclosesArea,
  relation,
  reversed,
  signedArea,
  union,
  type Vertex,
} from "../../../plan/Polygon";
import { roundCoordinate } from "../../../plan/WallPlan";
import {
  changedTo,
  invalid,
  type MockChange,
  type MockOutcome,
  type MockProjectState,
} from "../MockProject";
import { slabMesh, slabsOf } from "../Slabs";

/**
 * „Aussparung anlegen“ (#307) like the kernel (`slab_cutout.rs`): the ring goes into the
 * cut-outs of the slab as drawn; one that overlaps or touches cut-outs merges with them into
 * the place of the first, one that touches the outline is cut out of it (an indentation) and
 * takes the cut-outs it merged with along; arcs are cut exactly (#308). A ring outside the
 * slab, beyond its outline, and one that would take it away or cut it in pieces are an error
 * with the kernel's text. The mesh of the slab is built anew without the hole, which no test
 * compares.
 */
export function createSlabCutout({ slabId, ring }: NewSlabCutout): MockChange {
  return (state) => {
    const slab = state.project.scenes.flatMap(slabsOf).find((candidate) => candidate.entityId === slabId);
    if (slab === undefined) {
      return invalid(`invalid change: ${slabId} is no slab`);
    }
    if (ring.some(({ point, bulge }) => ![...point, bulge].every(Number.isFinite))) {
      return invalid("invalid change: the points of the cut-out must be finite");
    }
    const drawn = verticesOf(ring);
    const arc = drawn.some(({ bulge }) => bulge !== 0);
    if (drawn.length < 3 && !(drawn.length === 2 && arc)) {
      return invalid("invalid change: the cut-out must have at least 3 points");
    }
    if (!enclosesArea(drawn)) {
      return invalid("invalid change: the cut-out must enclose an area");
    }
    if (crossesItself(drawn)) {
      return invalid("invalid change: the cut-out crosses itself");
    }
    const outline = verticesOf(slab.outline);
    const cutouts = (slab.cutouts ?? []).map(verticesOf);
    const placed = placeCutout(slabId, outline, cutouts, drawn, cutouts.length, "refused");
    if (typeof placed === "string") {
      return invalid(placed);
    }
    return withRings(state, slab, placed.outline ?? outline, placed.cutouts);
  };
}

/** The ring `ring` of a slab of the scene as a ring of the plan math. */
export function verticesOf(ring: readonly OutlinePoint[]): Vertex[] {
  return ring.map(({ point, bulge }) => ({ point, bulge }));
}

/**
 * What becomes of a cut-out that reaches beyond the outline, like the kernel's `Beyond`:
 * „Aussparung anlegen“ refuses it, „Umriss bearbeiten“ cuts it out of the outline.
 */
export type Beyond = "refused" | "indents";

/**
 * `ring` placed as the cut-out at `at` among `cutouts` (the others) of the slab `slabId` with
 * `outline`, like the kernel (`place_cutout` in `slab_cutout.rs`): a ring that overlaps or
 * touches cut-outs merges with them into the place of the first of it and them; one that
 * touches the outline, or reaches beyond it with `"indents"`, is cut out of it (`outline`
 * the indentation) and the cut-outs it merged with go. The kernel's text of the error if
 * it is refused.
 */
export function placeCutout(
  slabId: string,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  ring: Vertex[],
  at: number,
  beyond: Beyond,
): { outline: Vertex[] | null; cutouts: Vertex[][] } | string {
  let merged = ring;
  const absorbed: number[] = [];
  for (const [index, other] of cutouts.entries()) {
    const [lying, around] = [relation(merged, other), relation(other, merged)];
    if (lying.touches || lying.inside || around.inside) {
      const one = oneRing(union(merged, other));
      if (one === null) {
        // The number the cut-out has in the record, the ring at `at` counted.
        const number = index + 1 + (index >= at ? 1 : 0);
        return `invalid change: the cut-out and cut-out ${number} of ${slabId} would not make one cut-out: they touch in a point or enclose part of the slab`;
      }
      merged = one;
      absorbed.push(index);
    }
  }

  const lying = relation(merged, outline);
  if (lying.outside && (!lying.inside || beyond === "refused")) {
    return lying.inside
      ? `invalid change: the cut-out reaches beyond the outline of ${slabId}`
      : `invalid change: the cut-out lies outside ${slabId}`;
  }
  if (lying.touches || lying.outside) {
    const indented = indentation(slabId, outline, merged);
    if (typeof indented === "string") {
      return indented;
    }
    return {
      outline: indented,
      cutouts: cutouts.filter((_, index) => !absorbed.includes(index)),
    };
  }
  if (absorbed.length === 0) {
    return { outline: null, cutouts: [...cutouts.slice(0, at), ring, ...cutouts.slice(at)] };
  }
  const [first] = absorbed;
  const place = Math.min(first, at);
  const placed = like(merged, first < at ? cutouts[first] : ring);
  const kept = cutouts.filter((_, index) => !absorbed.includes(index));
  // Before the first absorbed and the place of the ring no cut-out went.
  return { outline: null, cutouts: [...kept.slice(0, place), placed, ...kept.slice(place)] };
}

/**
 * `outline` of the slab `slabId` with `ring`, which touches it or reaches beyond it, cut out
 * of it, like the kernel (`indentation`): running like the outline from its first point. The
 * kernel's text of the error if it would take the slab away, cut it in pieces or touch it in
 * a point only.
 */
export function indentation(
  slabId: string,
  outline: readonly Vertex[],
  ring: readonly Vertex[],
): Vertex[] | string {
  const rest = difference(outline, ring);
  const pieces = rest.filter((piece) => signedArea(piece) > 0).length;
  if (pieces === 0) {
    return `invalid change: the cut-out would take away all of ${slabId}`;
  }
  if (pieces > 1) {
    return `invalid change: the cut-out would cut ${slabId} in pieces`;
  }
  const indented = oneRing(rest);
  if (indented === null) {
    return `invalid change: the cut-out touches the outline of ${slabId} in a point only`;
  }
  return like(indented, outline);
}

/**
 * The project `state` with the slab `slab` of its scenes given `outline` and `cutouts` (none:
 * the field goes), its mesh built anew without the holes, which no test compares. Each piece
 * keeps the edge angle of the first piece it lies along among `edited` and then the rings the
 * slab had, like the kernel's `write_rings_after` (#313).
 */
export function withRings(
  state: MockProjectState,
  slab: SceneSlab,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  edited: readonly (readonly OutlinePoint[])[] = [],
): MockOutcome {
  const { project } = state;
  // Each piece keeps the edge angle of the piece it lies along, first among `edited` (#313).
  const sources = [...edited, slab.outline, ...(slab.cutouts ?? [])];
  const stored = (ring: readonly Vertex[]) => withAngles(ring, anglesAlong(ring, sources));
  const changed: SceneSlab = { ...slab, outline: stored(outline) };
  delete changed.cutouts;
  if (cutouts.length > 0) {
    changed.cutouts = cutouts.map(stored);
  }
  const scenes = project.scenes.map((scene) => ({
    ...scene,
    meshes: scene.meshes.map((mesh) =>
      mesh.entityId === slab.entityId ? slabMesh(changed) : mesh,
    ),
    slabs: scene.slabs?.map((candidate) =>
      candidate.entityId === slab.entityId ? changed : candidate,
    ),
  }));
  return changedTo({ ...state, project: { ...project, scenes } });
}

/** The one ring of `rings` if it runs counter-clockwise round an area and does not touch itself. */
export function oneRing(rings: readonly Vertex[][]): Vertex[] | null {
  if (rings.length !== 1) {
    return null;
  }
  const [ring] = rings;
  return signedArea(ring) > 0 && !crossesItself(ring) ? ring : null;
}

/**
 * The ring `ring`, a result of the plan math, running the way `original` runs and starting at
 * its first point if it has that point, its coordinates rounded to 1e-9 m, like the kernel.
 */
export function like(ring: readonly Vertex[], original: readonly Vertex[]): Vertex[] {
  let turned =
    signedArea(ring) < 0 === signedArea(original) < 0 ? [...ring] : reversed(ring);
  const first = original[0];
  const start =
    first === undefined
      ? -1
      : turned.findIndex(
          ({ point }) => Math.hypot(point[0] - first.point[0], point[1] - first.point[1]) <= PLANE_TOLERANCE,
        );
  if (start > 0) {
    turned = [...turned.slice(start), ...turned.slice(0, start)];
  }
  return turned.map(({ point, bulge }) => ({
    point: [roundCoordinate(point[0]), roundCoordinate(point[1])],
    bulge,
  }));
}
