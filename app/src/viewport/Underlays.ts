import { type DrawnOutlines, outlinedComponents, type PlanOutlines } from "./PlanOutlines";
import type { ViewportContent, ViewportOverlay, ViewportUnderlay } from "./ViewportTypes";

/** How opaque the lines of the underlay are: pale beside the scene. */
const UNDERLAY_OPACITY = 0.5;
/** How opaque the lines of an overlaid branch are: thin lines like a tracing. */
const OVERLAY_OPACITY = 0.85;

/** The outlines of `underlay` as thin pale lines in the colour `color`. */
export function underlayOutlines(
  { outlines, planKeys }: ViewportUnderlay,
  color: string,
): DrawnOutlines[] {
  return outlinedComponents(outlines, planKeys).map((component) => ({
    ...component,
    line: { color, opacity: UNDERLAY_OPACITY, dashed: false },
    fill: null,
  }));
}

/**
 * The overlaid branches of a view (#392), one over the other in their order: the outlines of each
 * as thin lines in its colour, all of them in the same buffer.
 */
export class OverlayShapes {
  readonly #outlines: PlanOutlines;
  readonly #cssColour: (colour: string) => string;
  #content: ViewportContent["overlays"] = [];

  /** Draws into `outlines`; `cssColour` gives the colour behind that of an overlay. */
  constructor(outlines: PlanOutlines, cssColour: (colour: string) => string) {
    this.#outlines = outlines;
    this.#cssColour = cssColour;
  }

  /** Shows `overlays` instead of the previous ones. */
  set(overlays: readonly ViewportOverlay[]): void {
    const drawn = overlays.map(({ id, colour, outlines, planKeys }) => {
      const line = { color: this.#cssColour(colour), opacity: OVERLAY_OPACITY, dashed: false };
      return outlinedComponents(outlines, planKeys).map(
        (component): DrawnOutlines => ({
          ...component,
          // The same component may lie in several branches.
          id: JSON.stringify([id, component.id]),
          line,
          fill: null,
        }),
      );
    });
    this.#content = overlays.map(({ id, colour }, index) => ({
      id,
      colour,
      entityIds: drawn[index].map(({ entityId }) => entityId),
    }));
    this.#outlines.show(drawn.flat());
  }

  /** The branches as last set, in their order. */
  content(): ViewportContent["overlays"] {
    return this.#content;
  }
}
