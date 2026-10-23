import { useShortcuts, type KeyCombination, type Shortcuts } from "../shortcuts/useShortcuts";
import { WALL_SEGMENTS, type WallSegment } from "./WallMethods";

/**
 * The palette „Segment“ of a Polywand at `at` in px from the top left corner of the plan,
 * at its first point (#202): a row of the Segmentarten (see {@link WALL_SEGMENTS}), each
 * with its name and its shortcut, the one `chosen` pressed (`aria-pressed`). A click on an
 * entry, or its shortcut while the palette is open, chooses it for the next piece; the
 * shortcuts of the palette come before every other use of the same keys (see
 * {@link useShortcuts}). Like the Pet Palette it catches no click beside its entries and
 * takes no focus, so the pointer, the snap and the next point go on in the plan below it.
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

  return (
    <div
      className="segment-palette"
      role="toolbar"
      aria-label="Segment"
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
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
