import type { OutlinePoint } from "../../BackendClient";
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
import { like, placeCutout, verticesOf } from "./CreateSlabCutout";
import { fitCutouts } from "./EditSlabOutline";

/**
 * „Polygon addieren“ and „Polygon abziehen“ (#310) like the kernel (`slab_polygon.rs`): the
 * operations of „Umriss bearbeiten“ that unite a drawn polygon with a ring or take it away,
 * arcs included. On the outline the polygon is added to or taken from the slab, which is the
 * outline without its cut-outs: added, it widens the outline and closes the cut-outs it
 * covers, in part or wholly; taken, it narrows the outline, and wholly inside it makes a
 * cut-out (merging with those it overlaps). On a cut-out the polygon is added to or taken
 * from the hole.
 */
export type Combine = "add" | "subtract";

/** The rings and the error text of the kernel if the polygon is no sound ring. */
export function drawnPolygon(points: readonly OutlinePoint[]): Vertex[] | string {
  if (points.some(({ point, bulge }) => ![...point, bulge].every(Number.isFinite))) {
    return "invalid change: the points of the polygon must be finite";
  }
  const drawn = verticesOf(points);
  const arc = drawn.some(({ bulge }) => bulge !== 0);
  if (drawn.length < 3 && !(drawn.length === 2 && arc)) {
    return "invalid change: the polygon must have at least 3 points";
  }
  if (!enclosesArea(drawn)) {
    return "invalid change: the polygon must enclose an area";
  }
  if (crossesItself(drawn)) {
    return "invalid change: the polygon crosses itself";
  }
  return drawn;
}

type Rings = { outline: Vertex[] | null; cutouts: Vertex[][] };

/**
 * The cut-outs `cutouts` of the slab `slabId` with the outline `outline` after the polygon
 * `drawn` is added to or taken from `ring` (`null` the outline, else the index of the
 * cut-out), and the new outline if it changes. The kernel's text of the error otherwise.
 */
export function combinePolygon(
  slabId: string,
  ring: number | null,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  drawn: Vertex[],
  how: Combine,
): Rings | string {
  if (ring === null) {
    return how === "add"
      ? addToOutline(slabId, outline, cutouts, drawn)
      : subtractFromOutline(slabId, outline, cutouts, drawn);
  }
  if (ring >= cutouts.length) {
    return `invalid change: ${slabId} has no cut-out ${ring + 1}`;
  }
  return onCutout(slabId, outline, cutouts, ring, drawn, how);
}

/** The rings that run counter-clockwise round an area, and the holes in them turned the same way. */
function outersAndHoles(rings: Vertex[][]): [Vertex[][], Vertex[][]] {
  return [
    rings.filter((ring) => signedArea(ring) > 0),
    rings.filter((ring) => signedArea(ring) <= 0).map((hole) => reversed(hole)),
  ];
}

/** Whether `a` and `b` have no area in common: apart, or touching along a line or in a point. */
function apart(a: readonly Vertex[], b: readonly Vertex[]): boolean {
  const [ab, ba] = [relation(a, b), relation(b, a)];
  return !ab.inside && !ba.inside && (ab.outside || ba.outside);
}

/** `placeCutout` at the end of `cutouts`, `here` taking the new outline if the ring made one. */
function placeAtEnd(
  slabId: string,
  here: { outline: Vertex[]; changed: boolean },
  cutouts: Vertex[][],
  ring: Vertex[],
): Vertex[][] | string {
  const placed = placeCutout(slabId, here.outline, cutouts, ring, cutouts.length, "indents");
  if (typeof placed === "string") {
    return placed;
  }
  if (placed.outline !== null) {
    here.outline = placed.outline;
    here.changed = true;
  }
  return placed.cutouts;
}

function addToOutline(
  slabId: string,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  drawn: Vertex[],
): Rings | string {
  const [outers, holes] = outersAndHoles(union(outline, drawn));
  if (outers.length !== 1) {
    return `invalid change: the polygon would not join the outline of ${slabId}: it lies apart from it or touches it in a point`;
  }
  if (crossesItself(outers[0])) {
    return `invalid change: the polygon would make the outline of ${slabId} touch itself in a point`;
  }
  // Only an outline the polygon reaches beyond changes.
  const widened = relation(drawn, outline).outside;
  const here = {
    outline: widened ? like(outers[0], outline) : [...outline],
    changed: widened,
  };
  let placed: Vertex[][] = [];
  for (const [index, cutout] of cutouts.entries()) {
    if (apart(cutout, drawn)) {
      placed.push(cutout);
      continue;
    }
    const [rest, islands] = outersAndHoles(difference(cutout, drawn));
    if (islands.length > 0) {
      return `invalid change: the polygon would leave an island of ${slabId} inside cut-out ${index + 1}`;
    }
    for (const piece of rest) {
      const next = placeAtEnd(slabId, here, placed, like(piece, cutout));
      if (typeof next === "string") {
        return next;
      }
      placed = next;
    }
  }
  // What the union enclosed outside the slab is a cut-out.
  for (const hole of holes) {
    const next = placeAtEnd(slabId, here, placed, hole);
    if (typeof next === "string") {
      return next;
    }
    placed = next;
  }
  return { outline: here.changed ? here.outline : null, cutouts: placed };
}

function subtractFromOutline(
  slabId: string,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  drawn: Vertex[],
): Rings | string {
  if (apart(outline, drawn)) {
    return `invalid change: the polygon lies outside ${slabId}`;
  }
  const lying = relation(drawn, outline);
  if (!lying.outside && !lying.touches && lying.inside) {
    // Wholly inside: a cut-out like one drawn there, merging with those it meets.
    return placeCutout(slabId, outline, cutouts, drawn, cutouts.length, "indents");
  }
  const [outers, holes] = outersAndHoles(difference(outline, drawn));
  if (outers.length === 0) {
    return `invalid change: the polygon would take away all of ${slabId}`;
  }
  if (outers.length > 1) {
    return `invalid change: the polygon would cut ${slabId} in pieces`;
  }
  if (crossesItself(outers[0])) {
    return `invalid change: the polygon would make the outline of ${slabId} touch itself in a point`;
  }
  const narrowed = like(outers[0], outline);
  // A cut-out the polygon covers wholly goes with the part of the slab it took away.
  const rest = cutouts.filter((cutout) => {
    const where = relation(cutout, narrowed);
    return !(where.outside && !where.inside);
  });
  const fitted = fitCutouts(slabId, narrowed, rest);
  if (typeof fitted === "string") {
    return fitted;
  }
  const here = { outline: fitted.outline, changed: true };
  let placed = fitted.cutouts;
  for (const hole of holes) {
    const next = placeAtEnd(slabId, here, placed, hole);
    if (typeof next === "string") {
      return next;
    }
    placed = next;
  }
  return { outline: here.outline, cutouts: placed };
}

function onCutout(
  slabId: string,
  outline: readonly Vertex[],
  cutouts: readonly Vertex[][],
  index: number,
  drawn: Vertex[],
  how: Combine,
): Rings | string {
  const number = index + 1;
  const cutout = cutouts[index];
  if (how === "subtract" && apart(cutout, drawn)) {
    return `invalid change: the polygon lies outside cut-out ${number} of ${slabId}`;
  }
  const [outers, islands] = outersAndHoles(
    how === "add" ? union(cutout, drawn) : difference(cutout, drawn),
  );
  if (islands.length > 0) {
    return `invalid change: the polygon would leave an island of ${slabId} inside cut-out ${number}`;
  }
  if (outers.length === 0) {
    return `invalid change: the polygon would take away all of cut-out ${number} of ${slabId}`;
  }
  if (how === "add" && outers.length > 1) {
    return `invalid change: the polygon would not join cut-out ${number} of ${slabId}: it lies apart from it or touches it in a point`;
  }
  const here = { outline: [...outline], changed: false };
  let placed = cutouts.filter((_, at) => at !== index);
  for (const [offset, piece] of outers.entries()) {
    const next = placeCutout(slabId, here.outline, placed, like(piece, cutout), index + offset, "indents");
    if (typeof next === "string") {
      return next;
    }
    if (next.outline !== null) {
      here.outline = next.outline;
      here.changed = true;
    }
    placed = next.cutouts;
  }
  return { outline: here.changed ? here.outline : null, cutouts: placed };
}
