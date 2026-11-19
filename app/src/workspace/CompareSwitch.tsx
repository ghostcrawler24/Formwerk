import "./CompareSwitch.css";

/**
 * The switch *Vergleich* of a view (#386), a part of its head ({@link ViewHead}): pressed
 * while the view is in the Compare Mode, `onToggle` switches it. Beside it, while it is on,
 * `caption` says what is compared with what.
 */
export function CompareSwitch({
  on,
  caption,
  onToggle,
}: {
  on: boolean;
  caption: string | null;
  onToggle: () => void;
}) {
  return (
    <span className="compare-switch" role="group" aria-label="Vergleich">
      <button
        type="button"
        className="btn"
        aria-pressed={on}
        title="Vergleich: färbt, was sich seit dem letzten Commit geändert hat"
        onClick={onToggle}
      >
        Vergleich
      </button>
      {caption !== null && <span className="compare-switch-caption">{caption}</span>}
    </span>
  );
}
