import type { SceneOpening } from "../backend/BackendClient";
import type { SnapKind } from "../viewport";

/**
 * The snaps of windows and doors along their wall (#340), for the tool *Fenster*, the tool
 * *Tür* and the Edit Action „Entlang der Wand verschieben“: the centre of the opening snaps to
 * the middle of the wall (`openingCentre`), to the same gap to a neighbouring opening as there
 * is elsewhere in the wall (`openingGap`), to the edge of a neighbour, the gap 0
 * (`openingEdge`), and to the line of an edge of a neighbour, in a flush (`openingFlush`).
 * Pure functions of distances along the wall, in metres.
 */

/** How near the centre must come to a snap for it to snap there, in metres. */
export const OPENING_SNAP_METRES = 0.1;

/** The distance a tracker of an opening measures from: the start of the wall or a neighbour. */
export type OpeningReference =
  | { readonly kind: "wallStart" }
  | { readonly kind: "neighbour"; readonly entityId: string; readonly side: "before" | "after" };

/** The start of the wall: what the tracker measures from where nothing is snapped. */
export const FROM_WALL_START: OpeningReference = { kind: "wallStart" };

/** A snap found: its kind and the text of its marker, e.g. „Gleicher Abstand 0.50 m“. */
export interface OpeningSnapFound {
  readonly kind: Extract<SnapKind, `opening${string}`>;
  readonly text: string;
  /** The place of the marker along the wall. */
  readonly along: number;
}

/** What {@link snapOpening} finds. */
export interface OpeningSnapResult {
  /** The centre along the wall, snapped, or the given one. */
  readonly centre: number;
  /** The snap; `null` where the centre stays. */
  readonly snap: OpeningSnapFound | null;
  /** What the tracker measures its distance from; it follows the snap. */
  readonly reference: OpeningReference;
}

/** The bottom and the top edge of an opening above the floor of its wall. */
export interface OpeningEdges {
  readonly bottom: number;
  readonly top: number;
}

/** What {@link snapOpening} is given. */
export interface OpeningSnapInput {
  /** The centre of the opening along the wall, where the pointer is. */
  readonly centre: number;
  readonly width: number;
  /**
   * Its edges with its centre at `centre`; a flush only counts at another height than the
   * neighbour's, and not where the edges are not known (`null`).
   */
  readonly edgesAt: (centre: number) => OpeningEdges | null;
  readonly wallLength: number;
  /** The other openings of the wall; not the one being moved. */
  readonly neighbours: readonly SceneOpening[];
  readonly tolerance?: number;
}

/** A place the centre could snap to. */
interface Candidate {
  readonly centre: number;
  readonly snap: OpeningSnapFound;
  readonly reference: OpeningReference;
}

/**
 * Snaps the centre of an opening of `width` to the nearest of the middle of the wall, the gaps
 * the neighbours leave, their edges and their flushes within the tolerance; at equal
 * distance the first of that order. Without one the centre and the start of the wall stay.
 */
export function snapOpening(input: OpeningSnapInput): OpeningSnapResult {
  const { centre, tolerance = OPENING_SNAP_METRES } = input;
  let best: Candidate | null = null;
  for (const candidate of candidates(input)) {
    const distance = Math.abs(candidate.centre - centre);
    if (distance <= tolerance && (best === null || distance < Math.abs(best.centre - centre) - 1e-9)) {
      best = candidate;
    }
  }
  return best === null
    ? { centre, snap: null, reference: FROM_WALL_START }
    : { centre: best.centre, snap: best.snap, reference: best.reference };
}

function candidates({
  width,
  edgesAt,
  wallLength,
  neighbours,
}: OpeningSnapInput): Candidate[] {
  const half = width / 2;
  const sorted = [...neighbours].sort((a, b) => a.centerDistance - b.centerDistance);
  const found: Candidate[] = [
    {
      centre: wallLength / 2,
      snap: { kind: "openingCentre", text: "Wandmitte", along: wallLength / 2 },
      reference: FROM_WALL_START,
    },
  ];

  // The gaps there are: from the start of the wall to the first opening, between the openings
  // in a row, from the last to the end of the wall.
  const edges = sorted.map((opening) => ({
    left: opening.centerDistance - opening.width / 2,
    right: opening.centerDistance + opening.width / 2,
  }));
  const gaps: number[] = [];
  let end = 0;
  for (const { left, right } of edges) {
    gaps.push(left - end);
    end = Math.max(end, right);
  }
  gaps.push(wallLength - end);
  const positive = gaps.map(roundToMillimetre).filter((gap) => gap > 0);

  sorted.forEach((opening, index) => {
    const { left, right } = edges[index];
    for (const gap of [0, ...positive]) {
      const sides = [
        { side: "after", centre: right + gap + half, edge: right + gap },
        { side: "before", centre: left - gap - half, edge: left - gap },
      ] as const;
      for (const { side, centre, edge } of sides) {
        found.push({
          centre,
          snap: {
            kind: gap === 0 ? "openingEdge" : "openingGap",
            text:
              gap === 0
                ? `An Kante von ${opening.entityId}`
                : `Gleicher Abstand ${gap.toFixed(2)} m`,
            along: edge,
          },
          reference: { kind: "neighbour", entityId: opening.entityId, side },
        });
      }
    }
  });

  // A flush: an edge of the opening on the line of an edge of a neighbour at another height
  // (at the same height that is no flush but an overlap).
  sorted.forEach((opening, index) => {
    const { left, right } = edges[index];
    for (const centre of [left + half, right - half]) {
      const own = edgesAt(centre);
      if (own === null || sameHeight(own, opening)) {
        continue;
      }
      found.push({
        centre,
        snap: { kind: "openingFlush", text: `Flucht mit ${opening.entityId}`, along: centre },
        reference: FROM_WALL_START,
      });
    }
  });
  return found;
}

/** Whether two openings with the edges `a` and `b` have a height in common, by more than 1e-9 m. */
export function sameHeight(a: OpeningEdges, b: OpeningEdges): boolean {
  return a.bottom < b.top - 1e-9 && b.bottom < a.top - 1e-9;
}

/**
 * The distance the tracker shows for an opening of `width` at `centre`, with its anchor point
 * `anchor` (left edge, centre, right edge): from the start of the wall to the anchor point, or,
 * from a neighbour, the gap between that neighbour and the nearer edge. `null` if the neighbour
 * is not among `neighbours`.
 */
export function distanceShown(
  centre: number,
  width: number,
  anchor: "left" | "center" | "right",
  reference: OpeningReference,
  neighbours: readonly SceneOpening[],
): number | null {
  if (reference.kind === "wallStart") {
    return roundToMillimetre(anchor === "left" ? centre - width / 2 : anchor === "right" ? centre + width / 2 : centre);
  }
  const neighbour = neighbours.find(({ entityId }) => entityId === reference.entityId);
  if (neighbour === undefined) {
    return null;
  }
  return roundToMillimetre(
    reference.side === "after"
      ? centre - width / 2 - (neighbour.centerDistance + neighbour.width / 2)
      : neighbour.centerDistance - neighbour.width / 2 - (centre + width / 2),
  );
}

/**
 * The centre of an opening of `width` when the tracker's `typed` distance is measured from
 * `reference`: from the start of the wall to the anchor point, or the gap to a neighbour. `null`
 * if the neighbour is not among `neighbours`.
 */
export function centreForDistance(
  typed: number,
  width: number,
  anchor: "left" | "center" | "right",
  reference: OpeningReference,
  neighbours: readonly SceneOpening[],
): number | null {
  if (reference.kind === "wallStart") {
    return anchor === "left" ? typed + width / 2 : anchor === "right" ? typed - width / 2 : typed;
  }
  const neighbour = neighbours.find(({ entityId }) => entityId === reference.entityId);
  if (neighbour === undefined) {
    return null;
  }
  return reference.side === "after"
    ? neighbour.centerDistance + neighbour.width / 2 + typed + width / 2
    : neighbour.centerDistance - neighbour.width / 2 - typed - width / 2;
}

/** `metres` rounded to the millimetre, without a negative zero. */
function roundToMillimetre(metres: number): number {
  return Math.round(metres * 1000) / 1000 + 0;
}
