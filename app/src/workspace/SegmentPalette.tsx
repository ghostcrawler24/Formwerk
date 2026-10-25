import { useLayoutEffect, useRef, useState } from "react";

import { useShortcuts, type KeyCombination, type Shortcuts } from "../shortcuts/useShortcuts";
import { WALL_SEGMENTS, type WallSegment } from "./WallMethods";
import "./SegmentPalette.css";

/**
 * The palette „Segment“ of a Polywand at `at` in px from the top left corner of its plan,
 * at its first point (#202): a row of the Segmentarten (see {@link WALL_SEGMENTS}), each
 * with its name and its shortcut, the one `chosen` pressed (`aria-pressed`). A click on an
 * entry, or its shortcut while the palette is open, chooses it for the next piece; the
 * shortcuts of the palette come before every other use of the same keys (see
 * {@link useShortcuts}). Like the Pet Palette it catches no click beside its entries and
 * takes no focus, so the pointer, the snap and the next point go on in the plan below it.
 *
 * It stands 12 px above and left of `at`, away from where the next point is clicked; where
 * the plan has no room for it there, right of and below `at`, and with room on neither side
 * at the edge of the plan, so it stays within the plan and can be clicked (US 23).
 */
export function SegmentPalette({
  chosen,
  onChoose,
  at,
}: {
  chosen: WallSegment;
  onChoose: (segment: WallSegment) => void;
  at: { readonly left: number; readonly top: number } | null;
}) {
  const shortcuts: Partial<Record<KeyCombination, () => void>> = {};
  for (const rule of WALL_SEGMENTS) {
    shortcuts[rule.shortcut] = () => onChoose(rule.value);
  }
  useShortcuts(shortcuts as Shortcuts, { overriding: true });

  const element = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    const palette = element.current;
    const plan = palette?.parentElement;
    if (palette == null || plan == null) {
      return;
    }
    // Without a click, e.g. after a typed point, at the middle of the plan.
    const point = at ?? { left: plan.clientWidth / 2, top: plan.clientHeight / 2 };
    setPlace({
      left: within(point.left, palette.offsetWidth, plan.clientWidth),
      top: within(point.top, palette.offsetHeight, plan.clientHeight),
    });
  }, [at]);

  return (
    <div
      ref={element}
      className="segment-palette"
      role="toolbar"
      aria-label="Segment"
      style={place === null ? undefined : { left: `${place.left}px`, top: `${place.top}px` }}
    >
      {WALL_SEGMENTS.map((rule) => (
        <button
          key={rule.value}
          type="button"
          className="btn"
          aria-label={rule.label}
          aria-pressed={rule.value === chosen}
          aria-keyshortcuts={rule.shortcut}
          title={`${rule.label} (${rule.shortcut})`}
          // A click on an entry leaves the focus where it is, e.g. for typing a length.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onChoose(rule.value)}
        >
          {rule.label}
          <kbd className="segment-palette-shortcut">{rule.shortcut}</kbd>
        </button>
      ))}
    </div>
  );
}

/** Distance of the palette from the point it stands at, in px. */
const GAP = 12;

/**
 * Where the palette `size` px long stands along one axis of the plan `room` px long, for the
 * point at `at`: before it, else after it, else at the start of the plan.
 */
function within(at: number, size: number, room: number): number {
  const before = at - GAP - size;
  if (before >= 0) {
    return before;
  }
  const after = at + GAP;
  return after + size <= room ? after : Math.max(0, Math.min(before, room - size));
}
