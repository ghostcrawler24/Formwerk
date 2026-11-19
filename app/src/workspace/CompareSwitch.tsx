import type { ReactNode } from "react";

import "./CompareSwitch.css";

/**
 * The switch *Vergleich* of a view (#386), a part of its head ({@link ViewHead}): pressed
 * while the view is in the Compare Mode, `onToggle` switches it. Beside it, while it is on,
 * `caption` says what is compared with what, and `children` follow, e.g. the choice of the
 * base (#394, {@link CompareChoice}).
 */
export function CompareSwitch({
  on,
  caption,
  onToggle,
  children,
}: {
  on: boolean;
  caption: string | null;
  onToggle: () => void;
  children?: ReactNode;
}) {
  return (
    <span className="compare-switch" role="group" aria-label="Vergleich">
      <button
        type="button"
        className="btn"
        aria-pressed={on}
        title="Vergleich: färbt, was sich gegenüber der Basis geändert hat"
        onClick={onToggle}
      >
        Vergleich
      </button>
      {caption !== null && <span className="compare-switch-caption">{caption}</span>}
      {on && children}
    </span>
  );
}
