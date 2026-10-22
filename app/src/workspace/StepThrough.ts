import { useMemo, useState } from "react";

import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape } from "../viewport";

/** Stepping through the components under the pointer with Tab, as {@link useStepThrough} has it. */
export interface StepThrough {
  /** The ID of the component Tab highlighted, which the next click takes; `null` without one. */
  readonly stepped: string | null;
  /** Its outline, in place; none without one. */
  readonly preview: readonly PreviewShape[];
  /**
   * What the hint text says, e.g. „wall-001 hervorgehoben (2 von 3): Klick wählt, Tab das
   * nächste.“; `null` without a highlighted component.
   */
  readonly hint: string | null;
  /** Takes the IDs of the components under the pointer, as the viewport reports them on a move. */
  readonly onHover: (entityIds: readonly string[]) => void;
  /** Drops the highlighted component, e.g. once a click took it. Whether there was one. */
  readonly clear: () => boolean;
}

const NO_PREVIEW: readonly PreviewShape[] = [];

/**
 * Durchschalten mit Tab, as in Archicad: while `active`, Tab highlights the next of the
 * components under the pointer, the topmost first, round and round. The first Tab goes on
 * from the topmost, which a click hits anyway, to the one below it; with one component under
 * the pointer it highlights that one, beside every one nothing. Moving onto other components
 * drops the highlight, and so do `active` going off and {@link StepThrough.clear}, e.g. with
 * Escape. Tab never does anything else here, e.g.
 * it moves no focus; in an input field it is left alone (see {@link useShortcuts}).
 */
export function useStepThrough({ active }: { active: boolean }): StepThrough {
  const [under, setUnder] = useState<readonly string[]>([]);
  // The place in `under` of the highlighted component; `null` without one.
  const [index, setIndex] = useState<number | null>(null);
  if (!active && index !== null) {
    setIndex(null);
  }
  const stepped = active && index !== null ? (under[index] ?? null) : null;
  useShortcuts({
    Tab: () => {
      if (active && under.length > 0) {
        setIndex((current) => ((current ?? 0) + 1) % under.length);
      }
    },
  });
  const preview = useMemo(
    (): readonly PreviewShape[] =>
      stepped === null
        ? NO_PREVIEW
        : [{ kind: "outlines", entityIds: [stepped], offset: { x: 0, y: 0 } }],
    [stepped],
  );

  return {
    stepped,
    preview,
    hint:
      stepped === null || index === null
        ? null
        : `${stepped} hervorgehoben (${index + 1} von ${under.length}): ` +
          "Klick wählt, Tab das nächste.",
    onHover: (entityIds) => {
      setUnder(entityIds);
      setIndex(null);
    },
    clear: () => {
      setIndex(null);
      return stepped !== null;
    },
  };
}
