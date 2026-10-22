import { useState } from "react";

import { WALL_METHODS, type WallMethod } from "./WallMethods";

/**
 * The palette of the Konstruktionsmethoden of the wall tool over the plan (toolbar
 * „Methode“): one button per method of {@link WALL_METHODS}, the chosen one pressed; a click
 * hands its method to `onChoose`. It stands beside `at`, the pointer in px from the top left
 * corner of the plan when it shows, and stays there while the pointer moves, so that it can
 * be reached; it catches no click beside its buttons.
 */
export function WallMethodPalette({
  method,
  onChoose,
  at,
}: {
  method: WallMethod;
  onChoose: (method: WallMethod) => void;
  at: { readonly left: number; readonly top: number } | null;
}) {
  // Where the pointer was when it showed.
  const [place] = useState(at);
  return (
    <div
      className="wall-method-palette"
      role="toolbar"
      aria-label="Methode"
      style={place === null ? undefined : { left: `${place.left}px`, top: `${place.top}px` }}
    >
      {WALL_METHODS.map((rule) => (
        <button
          key={rule.value}
          type="button"
          className="btn"
          title={`Methode: ${rule.label}`}
          aria-pressed={rule.value === method}
          onClick={() => onChoose(rule.value)}
        >
          {rule.label}
        </button>
      ))}
    </div>
  );
}
