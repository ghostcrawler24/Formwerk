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
  return `Auf main wurde gleichzeitig gearbeitet. Deine noch nicht gepushten Objekte haben neue Nummern: ${pairsText(moved)}.`;
}

/**
 * The text of the band for the objects that `arrived` in `main` when the project was opened
 * (#544): „Beim Öffnen sind Objekte aus einem Branch in main angekommen. Sie haben neue Nummern:
 * wall~DV-7f3k9q → wall-015.“, shortened like {@link movedText}.
 */
export function arrivedText(arrived: readonly MovedId[]): string {
  return `Beim Öffnen sind Objekte aus einem Branch in main angekommen. Sie haben neue Nummern: ${pairsText(arrived)}.`;
}

/** „wall-016 → wall-017, …“, beyond five „und N weitere“. */
function pairsText(ids: readonly MovedId[]): string {
  const pairs = ids
    .slice(0, NAMED)
    .map(({ from, to }) => `${from} → ${to}`)
    .join(", ");
  const more = ids.length > NAMED ? ` und ${ids.length - NAMED} weitere` : "";
  return `${pairs}${more}`;
}

/**
 * The band in the panel „Git“ after a Pull on `main` in which the own, not pushed objects moved
 * up to the next free numbers (#463, ADR 0019), and after an opening in which objects arrived in
 * `main` (#544): its `text` names them ({@link movedText}, {@link arrivedText}) until „Hinweis
 * schließen“ (`onClose`).
 */
export function MovedBand({ text, onClose }: { text: string; onClose: () => void }) {
  return (
    <div className="moved-band" role="note" aria-label="Neue Nummern">
      <span className="moved-band-text">{text}</span>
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
