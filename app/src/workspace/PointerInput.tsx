import { useLayoutEffect, useRef, type KeyboardEvent } from "react";

import type { TrackerField } from "./PointerField";
import { lengthSymbol, useUnits } from "./Units";
import type { PointerField } from "./WallTool";

/** The name of each field of the tracker, for screen readers and tests. */
const LABELS: Readonly<Record<TrackerField, string>> = {
  length: "Länge",
  angle: "Winkel",
  dx: "Δx",
  dy: "Δy",
  x: "X",
  y: "Y",
};

/**
 * The tracker (Tracker, Eingabefeld am Zeiger) of `field` over the viewport, at `at` in px
 * from its top left corner, beside the pointer: one input for each field it offers, named
 * „Länge“, „Winkel“, „Δx“, „Δy“, „X“ and „Y“, lengths in the length unit of the project and
 * the angle in degrees, the one with the focus focused. A field holds what is typed; one not
 * typed shows its live value as placeholder. Enter, Tab, Shift+Tab and Escape go to `field`;
 * Tab moves no focus of the page. A field marked invalid says so to screen readers.
 */
export function PointerInput({
  field,
  at,
}: {
  field: PointerField;
  at: { readonly left: number; readonly top: number } | null;
}) {
  const units = useUnits();
  const inputs = useRef<Partial<Record<TrackerField, HTMLInputElement | null>>>({});
  useLayoutEffect(() => {
    inputs.current[field.focus]?.focus();
  }, [field.focus]);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault();
      field.onEnter();
    } else if (event.key === "Escape") {
      event.preventDefault();
      field.onEscape();
    } else if (event.key === "Tab") {
      event.preventDefault();
      field.onTab(event.shiftKey);
    }
  };

  return (
    <div
      className="pointer-input"
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
    >
      {field.fields.map((name) => (
        <label key={name}>
          <span className="pointer-input-name">{LABELS[name]}</span>
          <input
            ref={(input) => {
              inputs.current[name] = input;
            }}
            className="field-input"
            type="text"
            inputMode="decimal"
            aria-label={LABELS[name]}
            aria-invalid={field.invalid.has(name)}
            value={field.texts[name]}
            placeholder={field.live[name]}
            onChange={(event) => field.onChange(name, event.target.value)}
            onKeyDown={onKeyDown}
          />
          <span>{name === "angle" ? "°" : lengthSymbol(units)}</span>
        </label>
      ))}
    </div>
  );
}
