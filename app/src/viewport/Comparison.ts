import {
  type ComponentOutline,
  type DrawnOutlines,
  outlinedComponents,
  type PlanOutlines,
} from "./PlanOutlines";
import type { ViewportMesh, ViewportPlanKey } from "./ViewportTypes";

/** What the state compared did to a component since the base of the Compare Mode (#386). */
export type ViewportCompareChange = "added" | "deleted" | "changed";

/** A component that differs from the base: its ID and what was done to it. */
export interface ViewportCompareMark {
  readonly entityId: string;
  readonly change: ViewportCompareChange;
}

/** The colours of the Compare Mode, CSS colours, e.g. `#0a64ff`. */
export interface ViewportCompareColours {
  /** What did not change: the whole plan but the marked components. */
  readonly unchanged: string;
  /** What was deleted, and the old state of what was changed, as the base has it. */
  readonly deleted: string;
  /** What was added, and the new state of what was changed. */
  readonly added: string;
  /** What was changed, drawn only in its new state unless old and new are overlaid (#394). */
  readonly changed: string;
}

/**
 * The Compare Mode of a floor plan (#386) as a view draws it: the plan in `colours` instead of
 * its pens, unchanged components in `unchanged`, added ones and the new state of changed ones
 * in `added`; what was deleted and the old state of what was changed come from the base,
 * `baseOutlines` with their `basePlanKeys`, drawn in `deleted` over the plan. Without
 * `changedAsOverlay` (#394) a changed component is drawn only in its new state, in `changed`.
 */
export interface ViewportComparison {
  readonly colours: ViewportCompareColours;
  /** Whether a changed component shows its old state over the new one (#394). */
  readonly changedAsOverlay: boolean;
  readonly marks: readonly ViewportCompareMark[];
  /** The outlines of these components in the base. */
  readonly baseOutlines: readonly ComponentOutline[];
  /** Their Plan Keys (#624) there, which name the triangles of the outlines (#662). */
  readonly basePlanKeys?: readonly ViewportPlanKey[] | null;
}

/**
 * The Compare Mode of the 3D view (#390): the model in `colours` instead of its Surfaces,
 * unchanged components in `unchanged`, added ones and the new state of changed ones in `added`;
 * what was deleted and the old state of what was changed come from the base, `baseMeshes`,
 * drawn translucent in `deleted` and never hit by a click. Without `changedAsOverlay` (#394)
 * a changed component is drawn only in its new state, in `changed`.
 */
export interface ViewportModelComparison {
  readonly colours: ViewportCompareColours;
  readonly changedAsOverlay: boolean;
  readonly marks: readonly ViewportCompareMark[];
  readonly baseMeshes: readonly ViewportMesh[];
}

/** What a view keeps of a comparison: how it colours, without what the base has. */
export type ComparisonColouring = Pick<
  ViewportModelComparison,
  "colours" | "changedAsOverlay" | "marks"
>;

/** The {@link ComparisonColouring} of `comparison`, a copy; `null` without one. */
export function comparisonColouring(
  comparison: ComparisonColouring | null,
): ComparisonColouring | null {
  if (comparison === null) {
    return null;
  }
  const { colours, changedAsOverlay, marks } = comparison;
  return structuredClone({ colours, changedAsOverlay, marks });
}

/** What a view draws of a comparison, as plain data, for tests. */
export interface ViewportComparisonContent {
  /** The marks as last set, in their order. */
  readonly marks: readonly ViewportCompareMark[];
  /** The IDs of the components drawn from the base, each once, in the order drawn. */
  readonly fromBase: readonly string[];
  /** The colour they are drawn in. */
  readonly baseColour: string;
}

/** How opaque the fill of a deleted component is: pale, so the plan under it shows. */
const DELETED_OPACITY = 0.25;

/**
 * What the Compare Mode draws from its base in a floor plan (#386), apart from the scene: the
 * outlines of what was deleted, filled pale, and of the old state of what was changed, in the
 * colour of deleted components. Nothing of it can be clicked, so a deleted component cannot be
 * selected or changed.
 */
export class ComparisonShapes {
  readonly #outlines: PlanOutlines;
  #comparison: ComparisonColouring | null = null;

  /** Draws into `outlines`. */
  constructor(outlines: PlanOutlines) {
    this.#outlines = outlines;
  }

  /** Draws `comparison` instead of the previous one; `null`: none. */
  set(comparison: ViewportComparison | null): void {
    this.#comparison = comparisonColouring(comparison);
    this.#outlines.show(comparison === null ? [] : baseOf(comparison));
  }

  /** What it draws, as plain data; `null` without a comparison. */
  content(): ViewportComparisonContent | null {
    const comparison = this.#comparison;
    return comparison === null
      ? null
      : {
          marks: comparison.marks.map((mark) => ({ ...mark })),
          fromBase: this.#outlines.components.map(({ entityId }) => entityId),
          baseColour: comparison.colours.deleted,
        };
  }
}

/** The components `comparison` draws from its base. */
function baseOf({
  colours,
  changedAsOverlay,
  marks,
  baseOutlines,
  basePlanKeys,
}: ViewportComparison): DrawnOutlines[] {
  const changes = new Map(marks.map(({ entityId, change }) => [entityId, change]));
  return outlinedComponents(baseOutlines, basePlanKeys).flatMap((component) => {
    const change = changes.get(component.entityId);
    // Only overlaid has a changed component its old state from the base (#394).
    if (change === undefined || (change === "changed" && !changedAsOverlay)) {
      return [];
    }
    const color = colours.deleted;
    return [
      {
        ...component,
        line: { color, opacity: 1, dashed: false },
        // The old state of a changed one leaves its new one seen.
        fill: change === "deleted" ? { color, opacity: DELETED_OPACITY } : null,
      },
    ];
  });
}
