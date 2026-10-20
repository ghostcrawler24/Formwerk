import { useLayoutEffect, useRef, type KeyboardEvent } from "react";

import { lengthSymbol, useUnits } from "./Units";
import type { PointerField } from "./WallTool";

/**
 * The Eingabefeld am Zeiger of `field` over the viewport, at `at` in px from its top left
 * corner, beside the pointer: a field for the length in the length unit of the project and
 * one for the angle in degrees, the one with the focus focused. Enter, Tab and Escape go to
 * `field`; Tab moves no focus of the page. A field marked invalid says so to screen readers.
 */
export function PointerInput({
  field,
  at,
}: {
  field: PointerField;
  at: { readonly left: number; readonly top: number } | null;
}) {
  const units = useUnits();
  const length = useRef<HTMLInputElement>(null);
  const angle = useRef<HTMLInputElement>(null);
  useLayoutEffect(() => {
    (field.focus === "length" ? length : angle).current?.focus();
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
      field.onTab();
    }
  };

  return (
    <div
      className="pointer-input"
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
    >
      <label>
        <input
          ref={length}
          className="field-input"
          type="text"
          inputMode="decimal"
          aria-label="Länge"
          aria-invalid={field.invalid.length}
          value={field.length}
          onChange={(event) => field.onLengthChange(event.target.value)}
          onKeyDown={onKeyDown}
        />
        <span>{lengthSymbol(units)}</span>
      </label>
      <label>
        <input
          ref={angle}
          className="field-input"
          type="text"
          inputMode="decimal"
          aria-label="Winkel"
          aria-invalid={field.invalid.angle}
          value={field.angle}
          onChange={(event) => field.onAngleChange(event.target.value)}
          onKeyDown={onKeyDown}
        />
        <span>°</span>
      </label>
    </div>
  );
}
