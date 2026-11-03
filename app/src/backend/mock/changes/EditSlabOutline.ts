import type { SlabOutlineEdit } from "../../BackendClient";
import { crossesItself, enclosesArea, relation, type Vertex } from "../../../plan/Polygon";
import { editedRing } from "../../../plan/SlabOutline";
import { invalid, type MockChange } from "../MockProject";
import { slabsOf } from "../Slabs";
import { indentation, placeCutout, verticesOf, withRings } from "./CreateSlabCutout";
import { combinePolygon, drawnPolygon } from "./EditSlabPolygon";

/**
 * „Umriss bearbeiten“ (#309) like the kernel (`slab_edit.rs`): the operation done to the
 * outline or a cut-out of the slab (see {@link editedRing}), then normalised like a new
 * cut-out: an edited cut-out merges with those it overlaps or touches, and becomes an
 * indentation of the outline where it touches it or reaches beyond it; an edited outline that
 * touches or crosses a cut-out takes it in as an indentation. A ring, point or edge the slab
 * lacks, deleting one of the last three points, a ring without area or crossing itself, and
 * what „Aussparung anlegen“ refuses are an error with the kernel's text.
 */
export function editSlabOutline({ slabId, ring, operation }: SlabOutlineEdit): MockChange {
  return (state) => {
    const slab = state.project.scenes
      .flatMap(slabsOf)
      .find((candidate) => candidate.entityId === slabId);
    if (slab === undefined) {
      return invalid(`invalid change: ${slabId} is no slab`);
    }
    const outline = verticesOf(slab.outline);
    const cutouts = (slab.cutouts ?? []).map(verticesOf);
    if (operation.kind === "addPolygon" || operation.kind === "subtractPolygon") {
      const drawn = drawnPolygon(operation.ring);
      if (typeof drawn === "string") {
        return invalid(drawn);
      }
      const combined = combinePolygon(
        slabId,
        ring.kind === "outline" ? null : ring.index,
        outline,
        cutouts,
        drawn,
        operation.kind === "addPolygon" ? "add" : "subtract",
      );
      return typeof combined === "string"
        ? invalid(combined)
        : withRings(state, slab, combined.outline ?? outline, combined.cutouts);
    }
    const edited = ring.kind === "outline" ? outline : cutouts[ring.index];
    if (edited === undefined) {
      return invalid(
        `invalid change: ${slabId} has no cut-out ${ring.kind === "cutout" ? ring.index + 1 : 0}`,
      );
    }
    const what =
      ring.kind === "outline" ? `the outline of ${slabId}` : `cut-out ${ring.index + 1} of ${slabId}`;
    const where = ring.kind === "outline" ? "its outline" : `its cut-out ${ring.index + 1}`;
    const point = operation.kind === "insertPoint" ? operation.point : operation.kind === "movePoint" ? operation.to : null;
    if (point !== null && !point.every(Number.isFinite)) {
      return invalid(`invalid change: the point must be finite, not (${point[0]}, ${point[1]})`);
    }
    if (operation.kind === "deletePoint" && operation.index < edited.length && edited.length <= 3) {
      return invalid(`invalid change: at least 3 points must stay in ${what}`);
    }
    const changed = editedRing(edited, operation);
    if (changed === null) {
      return invalid(
        operation.kind === "insertPoint"
          ? `invalid change: ${slabId} has no edge ${operation.edge} in ${where}`
          : `invalid change: ${slabId} has no point ${operation.index} in ${where}`,
      );
    }
    if (!enclosesArea(changed)) {
      return invalid(`invalid change: ${what} would enclose no area`);
    }
    if (crossesItself(changed)) {
      return invalid(`invalid change: ${what} would cross itself`);
    }

    if (ring.kind === "outline") {
      const fitted = fitCutouts(slabId, changed, cutouts);
      return typeof fitted === "string"
        ? invalid(fitted)
        : withRings(state, slab, fitted.outline, fitted.cutouts);
    }
    const others = cutouts.filter((_, index) => index !== ring.index);
    const placed = placeCutout(slabId, outline, others, changed, ring.index, "indents");
    return typeof placed === "string"
      ? invalid(placed)
      : withRings(state, slab, placed.outline ?? outline, placed.cutouts);
  };
}

/**
 * The new outline `outline` of the slab `slabId` with `cutouts` fitted in, like the kernel
 * (`fit_cutouts`): a cut-out that the outline touches or crosses is cut out of it and goes; the
 * kernel's text of the error for one wholly outside.
 */
export function fitCutouts(
  slabId: string,
  outline: Vertex[],
  cutouts: readonly Vertex[][],
): { outline: Vertex[]; cutouts: Vertex[][] } | string {
  let fitted = outline;
  const kept: Vertex[][] = [];
  for (const [index, cutout] of cutouts.entries()) {
    const lying = relation(cutout, fitted);
    if (lying.outside && !lying.inside) {
      return `invalid change: cut-out ${index + 1} would lie outside the outline of ${slabId}`;
    }
    if (lying.touches || lying.outside) {
      const indented = indentation(slabId, fitted, cutout);
      if (typeof indented === "string") {
        return indented;
      }
      fitted = indented;
    } else {
      kept.push(cutout);
    }
  }
  return { outline: fitted, cutouts: kept };
}
