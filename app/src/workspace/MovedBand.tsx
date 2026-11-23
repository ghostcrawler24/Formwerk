import type { MovedId } from "../backend/BackendClient";
import { SymbolButton } from "../layout/SymbolButton";
import "./MovedBand.css";

/** How many moved objects the band names; the rest is „und N weitere“. */
const NAMED = 5;

/**
 * The text of the band for `moved`: „Auf main wurde gleichzeitig gearbeitet. Deine noch nicht
 * gepushten Objekte haben neue Nummern: wall-016 → wall-017.“, a pair per object, beyond five
 * „und N weitere“ (Spec #453).
 */
export function movedText(moved: readonly MovedId[]): string {
  const pairs = moved
    .slice(0, NAMED)
    .map(({ from, to }) => `${from} → ${to}`)
    .join(", ");
  const more = moved.length > NAMED ? ` und ${moved.length - NAMED} weitere` : "";
  return `Auf main wurde gleichzeitig gearbeitet. Deine noch nicht gepushten Objekte haben neue Nummern: ${pairs}${more}.`;
}

/**
 * The band in the panel „Git“ after a Pull on `main` in which the own, not pushed objects moved
 * up to the next free numbers (#463, ADR 0019): it names them ({@link movedText}) until „Hinweis
 * schließen“ (`onClose`).
 */
export function MovedBand({ moved, onClose }: { moved: readonly MovedId[]; onClose: () => void }) {
  return (
    <div className="moved-band" role="note" aria-label="Neue Nummern">
      <span className="moved-band-text">{movedText(moved)}</span>
      <SymbolButton
        icon="close"
        name="Hinweis schließen"
        size={16}
        className="moved-band-close"
        onClick={onClose}
      />
    </div>
  );
}
