/** The paper scales „Maßstab“ offers, 1:n by n, as in Archicad (#193). */
const PAPER_SCALES: readonly number[] = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000];

/** The paper scale 1:`scale` as the UI writes it, e.g. „1:50“ or „1:12,5“. */
export function paperScaleText(scale: number): string {
  return `1:${scale.toLocaleString("de-DE", { useGrouping: false, maximumFractionDigits: 6 })}`;
}

/**
 * The options of a choice „Maßstab“ that stands at 1:`scale`: the usual scales, and `scale` in
 * its place among them if it is none of these, e.g. 1:75 of a Saved View (#580).
 */
export function paperScaleOptions(
  scale: number,
): readonly { readonly value: string; readonly label: string }[] {
  const offered = PAPER_SCALES.includes(scale)
    ? PAPER_SCALES
    : [...PAPER_SCALES, scale].sort((a, b) => a - b);
  return offered.map((offer) => ({ value: String(offer), label: paperScaleText(offer) }));
}
