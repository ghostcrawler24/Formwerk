import type { KeyCombination } from "../shortcuts/useShortcuts";
import type { ViewportHotspot, ViewportPointer } from "../viewport";

/** The hotspots of the kind `Kind`, e.g. `HotspotOf<"endpoint">`. */
export type HotspotOf<Kind extends ViewportHotspot["kind"]> = Extract<
  ViewportHotspot,
  { readonly kind: Kind }
>;

/** An action on a hotspot of the kind `Kind` of a selected component. */
export interface HotspotAction<Kind extends ViewportHotspot["kind"]> {
  /** Its name, as the Pet Palette shows it, e.g. „Verschieben“. */
  readonly name: string;
  /** The key combination that starts it, e.g. `"Ctrl+E"`; `null` without one. */
  readonly shortcut: KeyCombination | null;
  /**
   * Why the action is not possible on `hotspot` with the selection, e.g. „Nur eine Wand auf
   * einmal lässt sich versetzen.“; `null` if it is.
   */
  readonly refusal: (hotspot: HotspotOf<Kind>) => string | null;
  /** Starts the action on `hotspot`, from the click `pointer`. */
  readonly start: (pointer: ViewportPointer, hotspot: HotspotOf<Kind>) => void;
}

/**
 * The actions on each kind of hotspot of a selected component, the direct one first: on an
 * end point of a wall's axis „Ecke verschieben“, on its reference line between the ends a new
 * point there („Wand teilen“), on its body „Verschieben“. Like in ArchiCAD, the body moves and
 * the end points and the reference line manipulate; a click starts the first action directly
 * (see {@link startHotspotAction}), and the Pet Palette offers all of them at the hotspot (see
 * {@link offeredActions}). This one table, which `useTools` fills, holds the actions of every
 * kind, so that a new kind of hotspot cannot lack one; a new action on a kind is one more
 * entry at the end of its list.
 */
export type HotspotActions = {
  readonly [Kind in ViewportHotspot["kind"]]: readonly [
    HotspotAction<Kind>,
    ...HotspotAction<Kind>[],
  ];
};

/** An action offered on one hotspot, from one click: what the Pet Palette shows of it. */
export interface OfferedAction {
  readonly name: string;
  readonly shortcut: KeyCombination | null;
  /** Whether the action is possible on the hotspot with the selection. */
  readonly possible: boolean;
  /** Why it is not possible; `null` if it is. */
  readonly reason: string | null;
  /** Starts the action from the click on the hotspot; does nothing if it is not possible. */
  readonly start: () => void;
}

/** The actions of `actions` on `hotspot`, from the click `pointer`, the direct one first. */
export function offeredActions<Kind extends ViewportHotspot["kind"]>(
  actions: HotspotActions,
  pointer: ViewportPointer,
  hotspot: HotspotOf<Kind>,
): readonly [OfferedAction, ...OfferedAction[]] {
  const [first, ...others]: HotspotActions[Kind] = actions[hotspot.kind];
  const offered = (action: HotspotAction<Kind>): OfferedAction => {
    const reason = action.refusal(hotspot);
    return {
      name: action.name,
      shortcut: action.shortcut,
      possible: reason === null,
      reason,
      start: () => {
        if (reason === null) {
          action.start(pointer, hotspot);
        }
      },
    };
  };
  return [offered(first), ...others.map(offered)];
}

/**
 * Starts the first action of `actions` on `hotspot`, from the click `pointer`, unless it is
 * not possible there. Whether it started.
 */
export function startHotspotAction<Kind extends ViewportHotspot["kind"]>(
  actions: HotspotActions,
  pointer: ViewportPointer,
  hotspot: HotspotOf<Kind>,
): boolean {
  const [first] = offeredActions(actions, pointer, hotspot);
  first.start();
  return first.possible;
}

/**
 * The hotspot whose action a click on `hotspots` (as the viewport reports them, the most
 * specific first) starts with the selection `selection`: the first hotspot of a selected
 * component. None if the click hits no selected component, and none if it hits the body of
 * a component not selected but no selected body: the end points of a selected wall reach a
 * few pixels beyond its body, but there the body of another component, e.g. at an L corner,
 * is a click to select that one. Where the bodies of both overlap, the selected one wins.
 */
export function actedHotspot(
  hotspots: readonly ViewportHotspot[],
  selection: ReadonlySet<string>,
): ViewportHotspot | null {
  const bodies = hotspots.filter((hotspot) => hotspot.kind === "body");
  if (bodies.length > 0 && !bodies.some((body) => selection.has(body.entityId))) {
    return null;
  }
  return hotspots.find((hotspot) => selection.has(hotspot.entityId)) ?? null;
}
