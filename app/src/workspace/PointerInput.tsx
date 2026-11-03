import { useLayoutEffect, useRef, type KeyboardEvent } from "react";

import { CommitInput } from "../layout/CommitInput";
import type { TrackerField } from "./PointerField";
import { lengthSymbol, useUnits } from "./Units";
import type { PointerField } from "./WallTool";
import "./PointerInput.css";

/** The name of each field of the tracker, for screen readers and tests. */
const LABELS: Readonly<Record<TrackerField, string>> = {
  length: "Länge",
  angle: "Winkel",
  dx: "Δx",
  dy: "Δy",
  x: "X",
  y: "Y",
  dz: "Höhenunterschied",
  slope: "Gefälle",
  layer: "Schicht",
};

/** The unit symbol after the field `name`: ° for the angle, % for the slope, none for a layer. */
function unitOf(name: TrackerField, lengthUnit: string): string {
  return name === "angle" ? "°" : name === "slope" ? "%" : name === "layer" ? "" : lengthUnit;
}

/**
 * The tracker (Tracker, Eingabefeld am Zeiger) of `field` over the viewport, at `at` in px
 * from its top left corner, beside the pointer: one input for each field it offers, named
 * „Länge“, „Winkel“, „Δx“, „Δy“, „X“ and „Y“ (or „Höhenunterschied“ for „Erhöhen“, „Gefälle“
 * in % and „Schicht“ for „Gefälle“, #314),
 * lengths in the length unit of the project and the angle in degrees, the one with the focus focused. A field holds what is typed; one not
 * typed shows its live value as placeholder. Enter, Tab, Shift+Tab and Escape go to `field`;
 * Tab moves no focus of the page. A field marked invalid says so to screen readers. After the
 * fields stand its readouts (see {@link PointerField.readouts}), read-only inputs named by
 * them. A `readOnly` tracker focuses nothing and its fields take no keys.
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
  const readOnly = field.readOnly === true;
  useLayoutEffect(() => {
    if (!readOnly) {
      inputs.current[field.focus]?.focus();
    }
  }, [field.focus, readOnly]);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Tab") {
      event.preventDefault();
      field.onTab(event.shiftKey);
    }
  };

  return (
    <div
      className={readOnly ? "pointer-input pointer-input-read-only" : "pointer-input"}
      style={at === null ? undefined : { left: `${at.left}px`, top: `${at.top}px` }}
    >
      {field.fields.map((name) => (
        <label key={name}>
          <span className="pointer-input-name">{LABELS[name]}</span>
          <CommitInput
            ref={(input) => {
              inputs.current[name] = input;
            }}
            inputMode="decimal"
            aria-label={LABELS[name]}
            aria-invalid={field.invalid.has(name)}
            readOnly={readOnly}
            tabIndex={readOnly ? -1 : undefined}
            value={field.texts[name]}
            placeholder={field.live[name]}
            onChange={(event) => field.onChange(name, event.target.value)}
            onEnter={field.onEnter}
            onEscape={field.onEscape}
            onKeyDown={onKeyDown}
          />
          <span>{unitOf(name, lengthSymbol(units))}</span>
        </label>
      ))}
      {(field.readouts ?? []).map((readout) => (
        <label key={readout.name} className="pointer-input-readout">
          <span className="pointer-input-name">{readout.name}</span>
          <input
            className="field-input"
            type="text"
            aria-label={readout.name}
            readOnly
            tabIndex={-1}
            value={readout.text}
          />
          <span>{readout.unit}</span>
        </label>
      ))}
    </div>
  );
}
