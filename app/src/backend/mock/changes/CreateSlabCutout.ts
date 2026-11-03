import type { NewSlabCutout, OutlinePoint, SceneSlab } from "../../BackendClient";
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
import { changedTo, invalid, type MockChange } from "../MockProject";
import { slabMesh, slabsOf } from "../Slabs";

/**
 * „Aussparung anlegen“ (#307) like the kernel (`slab_cutout.rs`): the ring goes into the
 * cut-outs of the slab as drawn; one that overlaps or touches cut-outs merges with them into
 * the place of the first, one that touches the outline is cut out of it (an indentation) and
 * takes the cut-outs it merged with along. A ring outside the slab, beyond its outline, one
 * that would take it away or cut it in pieces, and an arc anywhere are an error with the
 * kernel's text. The mesh of the slab is built anew without the hole, which no test compares.
 */
export function createSlabCutout({ slabId, ring }: NewSlabCutout): MockChange {
  return (state) => {
    const { project } = state;
    const slab = project.scenes.flatMap(slabsOf).find((candidate) => candidate.entityId === slabId);
    if (slab === undefined) {
      return invalid(`invalid change: ${slabId} is no slab`);
    }
    if (ring.some(({ point, bulge }) => ![...point, bulge].every(Number.isFinite))) {
      return invalid("invalid change: the points of the cut-out must be finite");
    }
    const drawn: Vertex[] = ring.map(({ point, bulge }) => ({ point, bulge }));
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
    const arcs = invalid(
      `invalid change: the cut-out or ${slabId} has an arc, and cut-outs with arcs cannot be made yet`,
    );
    const outline: Vertex[] = slab.outline.map(({ point, bulge }) => ({ point, bulge }));
    const cutouts: Vertex[][] = (slab.cutouts ?? []).map((cutout) =>
      cutout.map(({ point, bulge }) => ({ point, bulge })),
    );

    let merged = drawn;
    const absorbed: number[] = [];
    for (const [index, other] of cutouts.entries()) {
      const [lying, around] = [relation(merged, other), relation(other, merged)];
      if (lying === null || around === null) {
        return arcs;
      }
      if (lying.touches || lying.inside || around.inside) {
        const rings = union(merged, other);
        if (rings === null) {
          return arcs;
        }
        const one = oneRing(rings);
        if (one === null) {
          return invalid(
            `invalid change: the cut-out and cut-out ${index + 1} of ${slabId} would not make one cut-out: they touch in a point or enclose part of the slab`,
          );
        }
        merged = one;
        absorbed.push(index);
      }
    }

    const lying = relation(merged, outline);
    if (lying === null) {
      return arcs;
    }
    if (lying.outside) {
      return invalid(
        lying.inside
          ? `invalid change: the cut-out reaches beyond the outline of ${slabId}`
          : `invalid change: the cut-out lies outside ${slabId}`,
      );
    }
    let newOutline = outline;
    let newCutouts = cutouts;
    if (lying.touches) {
      const rest = difference(outline, merged);
      if (rest === null) {
        return arcs;
      }
      const pieces = rest.filter((piece) => signedArea(piece) > 0).length;
      if (pieces === 0) {
        return invalid(`invalid change: the cut-out would take away all of ${slabId}`);
      }
      if (pieces > 1) {
        return invalid(`invalid change: the cut-out would cut ${slabId} in pieces`);
      }
      const indented = oneRing(rest);
      if (indented === null) {
        return invalid(`invalid change: the cut-out touches the outline of ${slabId} in a point only`);
      }
      newOutline = like(indented, outline);
      newCutouts = cutouts.filter((_, index) => !absorbed.includes(index));
    } else if (absorbed.length > 0) {
      const [first] = absorbed;
      newCutouts = cutouts.flatMap((cutout, index) =>
        index === first ? [like(merged, cutout)] : absorbed.includes(index) ? [] : [cutout],
      );
    } else {
      newCutouts = [...cutouts, drawn];
    }

    const changed: SceneSlab = { ...slab, outline: stored(newOutline) };
    delete changed.cutouts;
    if (newCutouts.length > 0) {
      changed.cutouts = newCutouts.map(stored);
    }
    const scenes = project.scenes.map((scene) => ({
      ...scene,
      meshes: scene.meshes.map((mesh) => (mesh.entityId === slabId ? slabMesh(changed) : mesh)),
      slabs: scene.slabs?.map((candidate) => (candidate.entityId === slabId ? changed : candidate)),
    }));
    return changedTo({ ...state, project: { ...project, scenes } });
  };
}

/** The ring `ring` as the scene holds it. */
function stored(ring: readonly Vertex[]): OutlinePoint[] {
  return ring.map(({ point, bulge }) => ({ point: [point[0], point[1]], bulge }));
}

/** The one ring of `rings` if it runs counter-clockwise round an area and does not touch itself. */
function oneRing(rings: readonly Vertex[][]): Vertex[] | null {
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
function like(ring: readonly Vertex[], original: readonly Vertex[]): Vertex[] {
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
