import type { Protrusion } from "../backend/BackendClient";
import "./ProtrusionNote.css";

/** The words of the directions in which an opening reaches beyond its wall, in their order. */
const DIRECTION_WORDS: Record<Protrusion, string> = {
  top: "oben",
  bottom: "unten",
  start: "Anfang",
  end: "Ende",
};

/**
 * The small note of the settings dialog that a window or door reaches beyond its wall (ADR
 * 0018), e.g. „ragt aus der Wand heraus (oben, Ende)“, with the button „In Wand einpassen“,
 * which calls `onFit`; without `onFit` it has no button (only to look at, #472). A derived value of the opening, no Validation Error or Warning: it stands
 * only here, not in the panel „Prüfung“, the counters or the plan.
 */
export function ProtrusionNote({
  directions,
  disabled,
  onFit,
}: {
  directions: readonly Protrusion[];
  disabled: boolean;
  onFit?: () => void;
}) {
  return (
    <p className="protrusion-note" role="status">
      <span>{`ragt aus der Wand heraus (${directions.map((direction) => DIRECTION_WORDS[direction]).join(", ")})`}</span>
      {onFit === undefined ? null : (
        <button type="button" className="btn" disabled={disabled} onClick={onFit}>
          In Wand einpassen
        </button>
      )}
    </p>
  );
}
