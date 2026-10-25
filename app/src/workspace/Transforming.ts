import type { Transformation } from "../backend/BackendClient";
import type { Copying } from "./Copying";
import { rowOf, type Multiplication, type Row } from "./Multiplying";

/**
 * The end of an Edit Action of „Auswahl“ that transforms the components `subjects`
 * („Verschieben“, „Drehen“, „Spiegeln“, „Erhöhen“) by `transformation`, the same for each:
 *
 * - after the dialog „Multiplizieren“ (`multiplication`), the Edit Action ends (`end`) and the
 *   row the dialog sets goes to `multiplyRow` (see {@link rowOf});
 * - with a copy per click (Strg+Alt, see `Copying.ts`), the Edit Action stays on, only its
 *   tracker closes (`keepOn`), and a copy goes to the backend;
 * - with one copy (Strg), the Edit Action ends and the copy goes to the backend;
 * - otherwise the Edit Action ends and `transform` transforms the components themselves.
 *
 * A transformation that changes nothing (`changes` false, e.g. a rotation by 0°) sends
 * nothing; the Edit Action ends or stays on all the same. An Edit Action without „Kopie mit
 * Strg“ has no `copying`.
 */
export function endTransformation({
  transformation,
  subjects,
  changes,
  multiplication,
  copying,
  multiplyRow,
  end,
  keepOn,
  transform,
}: {
  transformation: Transformation;
  subjects: readonly string[];
  changes: boolean;
  multiplication: Multiplication | null;
  copying: Copying | null;
  multiplyRow: (entityIds: readonly string[], row: Row) => Promise<void>;
  end: () => void;
  keepOn: () => void;
  transform: () => Promise<void>;
}): void {
  if (multiplication !== null) {
    end();
    if (changes) {
      void multiplyRow(subjects, rowOf(multiplication, transformation));
    }
    return;
  }
  if (copying?.kind === "several") {
    keepOn();
    if (changes) {
      void copying.copy(subjects, transformation);
    }
    return;
  }
  const copy = copying?.kind === "one" ? copying : null;
  end();
  if (changes) {
    void (copy === null ? transform() : copy.copy(subjects, transformation));
  }
}
