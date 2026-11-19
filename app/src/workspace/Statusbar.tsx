import { Fragment, type ReactNode } from "react";

import { useStatus, useStatusChoices } from "../layout/contract";
import "./Statusbar.css";

/** Between two values of a measurement in the status bar. */
const VALUE_SEPARATOR = " · ";

/**
 * The status bar: the coordinates of the pointer, the choices offered by the view shown
 * (e.g. its paper scale „Maßstab“, #193), the zoom of the view („392 %“), length
 * and angle of what is being drawn (Live-Anzeige, empty otherwise), the values of a
 * measurement, the hint text and the counters, as other components write them through the
 * layout contract. A field nobody writes shows what the status bar shows by itself: the
 * placeholders of the template, „x — · y —“ and „Bereit.“, no scale, no measurement, and
 * for the counters `counters`, the Validation
 * Errors and Warnings of the open project. Each value of a measurement is a button that
 * copies its number to the clipboard (see {@link copyValue}). At the end stands `branch`, the
 * current Model Branch (#360), if given.
 */
export function Statusbar({ counters, branch }: { counters: string; branch?: ReactNode }) {
  const status = useStatus();
  const choices = useStatusChoices();
  return (
    <div className="statusbar">
      <span className="statusbar-coordinates">{status.coordinates ?? "x — · y —"}</span>
      {choices.map((choice) => (
        <select
          key={choice.label}
          className="statusbar-choice"
          aria-label={choice.label}
          title={choice.title}
          value={choice.value}
          onChange={(event) => choice.onChoose(event.target.value)}
        >
          {choice.options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      ))}
      {status.zoom !== null && (
        <span className="statusbar-zoom" aria-label="Zoom" title="Zoom">
          {status.zoom}
        </span>
      )}
      <span className="statusbar-live" aria-label="Länge und Winkel">
        {status.live ?? ""}
      </span>
      {status.measurement !== null && (
        <span className="statusbar-measurement">
          {status.measurement.split(VALUE_SEPARATOR).map((value, index) => (
            <Fragment key={index}>
              {index > 0 && VALUE_SEPARATOR}
              <button
                type="button"
                className="statusbar-value"
                title="Kopieren"
                onClick={() => copyValue(value)}
              >
                {value}
              </button>
            </Fragment>
          ))}
        </span>
      )}
      <span className="statusbar-hint">{status.hint ?? "Bereit."}</span>
      <span className="statusbar-counters">{status.counters ?? counters}</span>
      {branch}
    </div>
  );
}

/**
 * Copies the number of the value `value` of a measurement to the clipboard of the browser,
 * as written, in the unit of the project and without its name or symbol, so that it can be
 * typed into a field: „3.00“ of „Δx 3.00“, „53.1“ of „53.1°“.
 */
function copyValue(value: string): void {
  const number = /-?\d+(\.\d+)?/.exec(value)?.[0];
  if (number !== undefined) {
    void navigator.clipboard?.writeText(number);
  }
}
