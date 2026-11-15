import type { EdgeAngleSetting, SceneSlab, SlabOutlineEdit } from "../../BackendClient";
import { editedPoints, MAX_EDGE_ANGLE } from "../../../plan/EdgeAngles";
import { crossesItself, enclosesArea, relation, signedArea, type Vertex } from "../../../plan/Polygon";
import { invalid, type MockChange, type MockOutcome, type MockProjectState } from "../MockProject";
import { slabsOf } from "../Slabs";
import { indentation, placeCutout, verticesOf, withRings } from "./CreateSlabCutout";
import { combinePolygon, drawnPolygon } from "./EditSlabPolygon";

/**
 * „Umriss bearbeiten“ (#309) like the kernel (`slab_edit.rs`): the operation done to the
 * outline or a cut-out of the slab (see {@link editedRing}), then normalised like a new
 * cut-out: an edited cut-out merges with those it overlaps or touches, and becomes an
 * indentation of the outline where it touches it or reaches beyond it; an edited outline that
 * touches or crosses a cut-out takes it in as an indentation. A ring, point or edge the slab
 * lacks, deleting one of the last three points, a ring without area or crossing itself (an
 * offset ring also turned round), an arc an offset would make vanish, a bend through a point on
 * the line of the edge beyond its ends, an edge angle beyond ±80° or at an arc (#313), and what
 * „Aussparung anlegen“ refuses are an error with the kernel's text. The edge angles stay with
 * their pieces (see `editedPoints`, `withRings`).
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
    if (operation.kind === "setEdgeAngles") {
      return setEdgeAngles(state, slab, operation.angles);
    }
    const points = ring.kind === "outline" ? slab.outline : slab.cutouts?.[ring.index];
    const edited = ring.kind === "outline" ? outline : cutouts[ring.index];
    if (edited === undefined || points === undefined) {
      return invalid(
        `invalid change: ${slabId} has no cut-out ${ring.kind === "cutout" ? ring.index + 1 : 0}`,
      );
    }
    const what =
      ring.kind === "outline" ? `the outline of ${slabId}` : `cut-out ${ring.index + 1} of ${slabId}`;
    const where = ring.kind === "outline" ? "its outline" : `its cut-out ${ring.index + 1}`;
    const point =
      operation.kind === "insertPoint"
        ? operation.point
        : operation.kind === "movePoint"
          ? operation.to
          : operation.kind === "curveEdge"
            ? operation.through
            : null;
    if (point !== null && !point.every(Number.isFinite)) {
      return invalid(`invalid change: the point must be finite, not (${point[0]}, ${point[1]})`);
    }
    const offset = operation.kind === "offsetEdge" || operation.kind === "offsetAll";
    if (offset && !Number.isFinite(operation.distance)) {
      return invalid(`invalid change: the distance must be finite, not ${operation.distance}`);
    }
    if (
      (operation.kind === "offsetEdge" || operation.kind === "curveEdge" || operation.kind === "setEdgeAngle") &&
      operation.edge >= edited.length
    ) {
      return invalid(`invalid change: ${slabId} has no edge ${operation.edge} in ${where}`);
    }
    if (operation.kind === "setEdgeAngle") {
      if (!(Math.abs(operation.angle) <= MAX_EDGE_ANGLE)) {
        return invalid(
          `invalid change: the edge angle must lie between -${MAX_EDGE_ANGLE}° and ${MAX_EDGE_ANGLE}°, not ${operation.angle}°`,
        );
      }
      if (edited[operation.edge].bulge !== 0) {
        return invalid(`invalid change: edge ${operation.edge} of ${what} is an arc: only a straight edge leans`);
      }
    }
    if (operation.kind === "deletePoint" && operation.index < edited.length && edited.length <= 3) {
      return invalid(`invalid change: at least 3 points must stay in ${what}`);
    }
    const angled = editedPoints(points, operation);
    if (angled === null) {
      switch (operation.kind) {
        case "insertPoint":
          return invalid(`invalid change: ${slabId} has no edge ${operation.edge} in ${where}`);
        case "movePoint":
        case "deletePoint":
          return invalid(`invalid change: ${slabId} has no point ${operation.index} in ${where}`);
        case "offsetEdge":
        case "offsetAll":
          return invalid(
            `invalid change: ${what} cannot be offset by ${operation.distance} m: an arc would shrink to nothing`,
          );
        case "curveEdge":
          return invalid(
            `invalid change: no arc of edge ${operation.edge} in ${what} runs through ` +
              `(${operation.through[0]}, ${operation.through[1]}): it lies on the line of the edge, ` +
              "but not between its ends",
          );
        case "setEdgeAngle":
          return invalid(`invalid change: ${slabId} has no edge ${operation.edge} in ${where}`);
      }
    }
    const changed = verticesOf(angled);
    if (!enclosesArea(changed)) {
      return invalid(`invalid change: ${what} would enclose no area`);
    }
    // An offset that pulls a ring through itself turns it round without its pieces meeting.
    const turned = offset && (signedArea(changed) < 0) !== (signedArea(edited) < 0);
    if (turned || crossesItself(changed)) {
      return invalid(`invalid change: ${what} would cross itself`);
    }

    if (ring.kind === "outline") {
      const fitted = fitCutouts(slabId, changed, cutouts);
      return typeof fitted === "string"
        ? invalid(fitted)
        : withRings(state, slab, fitted.outline, fitted.cutouts, [angled]);
    }
    const others = cutouts.filter((_, index) => index !== ring.index);
    const placed = placeCutout(slabId, outline, others, changed, ring.index, "indents");
    return typeof placed === "string"
      ? invalid(placed)
      : withRings(state, slab, placed.outline ?? outline, placed.cutouts, [angled]);
  };
}

/**
 * „Kantenwinkel setzen“ for several edges of the outline and the cut-outs of `slab` at once
 * (#322), like the kernel: all `angles` are set or none (an edge or cut-out the slab lacks, an
 * angle beyond ±80° or at an arc is an error); no angle makes the edge upright.
 */
function setEdgeAngles(
  state: MockProjectState,
  slab: SceneSlab,
  angles: readonly EdgeAngleSetting[],
): MockOutcome {
  const slabId = slab.entityId;
  const outline = slab.outline.map((point) => ({ ...point }));
  const cutouts = (slab.cutouts ?? []).map((cutout) => cutout.map((point) => ({ ...point })));
  for (const { ring, edge, angle } of angles) {
    const points = ring.kind === "outline" ? outline : cutouts[ring.index];
    if (points === undefined) {
      return invalid(`invalid change: ${slabId} has no cut-out ${ring.kind === "cutout" ? ring.index + 1 : 0}`);
    }
    const what =
      ring.kind === "outline" ? `the outline of ${slabId}` : `cut-out ${ring.index + 1} of ${slabId}`;
    const where = ring.kind === "outline" ? "its outline" : `its cut-out ${ring.index + 1}`;
    if (edge >= points.length) {
      return invalid(`invalid change: ${slabId} has no edge ${edge} in ${where}`);
    }
    const degrees = angle ?? 0;
    if (!(Math.abs(degrees) <= MAX_EDGE_ANGLE)) {
      return invalid(
        `invalid change: the edge angle must lie between -${MAX_EDGE_ANGLE}° and ${MAX_EDGE_ANGLE}°, not ${degrees}°`,
      );
    }
    if (points[edge].bulge !== 0) {
      return invalid(`invalid change: edge ${edge} of ${what} is an arc: only a straight edge leans`);
    }
    if (degrees === 0) {
      delete points[edge].edgeAngle;
    } else {
      points[edge].edgeAngle = degrees;
    }
  }
  return withRings(state, slab, verticesOf(outline), cutouts.map(verticesOf), [outline, ...cutouts]);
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
