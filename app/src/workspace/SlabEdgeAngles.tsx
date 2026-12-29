import type { EdgeAngleSetting, OutlinePoint, OutlineRing, SceneSlab } from "../backend/BackendClient";
import { MAX_EDGE_ANGLE } from "../plan/EdgeAngles";
import { parseNumber } from "./Units";
import "./ParameterList.css";

/*
 * Der Abschnitt *Kanten* im Einstellungsdialog der Decke (#322): je Kante des Umrisses und jeder
 * Aussparung eine Zeile mit dem Kantenwinkel in Grad (#313); leer = senkrecht, -80° bis 80°, ein
 * Bogen ohne Feld. Die Werte pro Kante passen nicht in die Parameterliste der Decke (sie käme
 * sonst in die Werkzeug-Voreinstellungen, in Pipette/Spritze und in `AGENTS.md`), darum gehört
 * der Abschnitt nur zum Dialog einer einzelnen Decke. OK schreibt die geänderten Winkel über
 * „Umriss bearbeiten“ mit `setEdgeAngles` als einen Undo-Schritt „Kantenwinkel setzen“.
 */

/** One edge of a ring of the slab, the row of the section. */
export interface EdgeRow {
  /** Names the row in {@link EdgeTexts}, e.g. `outline:1` or `cutout0:2`. */
  readonly key: string;
  readonly ring: OutlineRing;
  /** The edge, from 0. */
  readonly edge: number;
  /** *Kante n* or *Aussparung k, Kante n*, from 1. */
  readonly name: string;
  /** An arc has no angle of its own. */
  readonly arc: boolean;
  /** The angle the edge has in degrees, none for an upright one. */
  readonly angle: number | null;
}

/** What the fields hold, by {@link EdgeRow.key}. */
export type EdgeTexts = Readonly<Record<string, string>>;

/** The rows of the edges of the outline and then of each cut-out of `slab`. */
export function edgeRows(slab: SceneSlab): EdgeRow[] {
  const rows = (ring: OutlineRing, points: readonly OutlinePoint[], prefix: string, key: string): EdgeRow[] =>
    points.map((point, edge) => ({
      key: `${key}:${edge}`,
      ring,
      edge,
      name: `${prefix}Kante ${edge + 1}`,
      arc: point.bulge !== 0,
      angle: point.edgeAngle ?? null,
    }));
  return [
    ...rows({ kind: "outline" }, slab.outline, "", "outline"),
    ...(slab.cutouts ?? []).flatMap((cutout, index) =>
      rows({ kind: "cutout", index }, cutout, `Aussparung ${index + 1}, `, `cutout${index}`),
    ),
  ];
}

/** The texts the fields start with: the angle of each straight edge, empty for an upright one. */
export function initialEdgeTexts(rows: readonly EdgeRow[]): EdgeTexts {
  return Object.fromEntries(rows.filter(({ arc }) => !arc).map((row) => [row.key, row.angle === null ? "" : String(row.angle)]));
}

/** The angle typed in the field of `row`: `null` for none (upright), `undefined` if it is invalid. */
function typedAngle(row: EdgeRow, texts: EdgeTexts): number | null | undefined {
  const text = (texts[row.key] ?? "").trim();
  if (text === "") {
    return null;
  }
  const angle = parseNumber(text);
  return angle === null || Math.abs(angle) > MAX_EDGE_ANGLE ? undefined : angle === 0 ? null : angle;
}

/** Whether the field of `row` holds no number from -80 to 80 (empty is valid). */
export function isInvalidAngle(row: EdgeRow, texts: EdgeTexts): boolean {
  return !row.arc && typedAngle(row, texts) === undefined;
}

/**
 * The angles OK sends: one per straight edge whose angle differs from what it had, in the order
 * of the rows; `null` if a field holds no valid angle.
 */
export function changedAngles(rows: readonly EdgeRow[], texts: EdgeTexts): EdgeAngleSetting[] | null {
  const changed: EdgeAngleSetting[] = [];
  for (const row of rows.filter(({ arc }) => !arc)) {
    const angle = typedAngle(row, texts);
    if (angle === undefined) {
      return null;
    }
    if (angle !== (row.angle === 0 ? null : row.angle)) {
      changed.push({ ring: row.ring, edge: row.edge, angle });
    }
  }
  return changed;
}

/**
 * The section *Kanten*: a row per edge of `rows` with its field, `texts` kept by the caller;
 * with `readOnly` only to look at (#472).
 */
export function SlabEdgeAngles({
  rows,
  texts,
  readOnly = false,
  onEdit,
}: {
  rows: readonly EdgeRow[];
  texts: EdgeTexts;
  readOnly?: boolean;
  onEdit: (key: string, text: string) => void;
}) {
  return (
    <div className="parameter-list">
      <fieldset className="parameter-group">
        <legend>Kanten</legend>
        {rows.map((row) =>
          row.arc ? (
            <div key={row.key} className="parameter-field">
              <span>{row.name}</span>
              <span>Bogen, senkrecht</span>
            </div>
          ) : (
            <label key={row.key} className="parameter-field">
              <span>{`${row.name} (°)`}</span>
              <input
                className="field-input"
                type="text"
                inputMode="decimal"
                readOnly={readOnly}
                aria-label={`${row.name} (°)`}
                aria-invalid={isInvalidAngle(row, texts)}
                placeholder="senkrecht"
                value={texts[row.key] ?? ""}
                onChange={(event) => onEdit(row.key, event.target.value)}
              />
            </label>
          ),
        )}
      </fieldset>
    </div>
  );
}
