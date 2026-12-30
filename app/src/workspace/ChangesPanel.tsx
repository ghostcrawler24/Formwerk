import type { CompareModelScene } from "../backend/BackendClient";
import { compareCaption, type Compared } from "./CompareMode";
import { ChangeRow } from "./GitWorkingChanges";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import "./ChangesPanel.css";

/** ID of the panel „Änderungen“, there while a view is in the Compare Mode (#386). */
export const CHANGES_PANEL = "changes";
export const CHANGES_TITLE = "Änderungen";

/**
 * The panel „Änderungen“ beside a view in the Compare Mode (#386): what it compares, „Working
 * Changes gegen Commit a1b2c3d“, and below one row per component and its changed parameters,
 * as the Working Changes show them (see {@link ChangeRow}). It shows `comparison`, which the
 * workspace gives: that of the view shown, a floor plan or a 3D view, on the current branch or
 * fixed on another one (#390, #394); while the view shown does not compare, that of the first
 * view in the Compare Mode. A click on a row of a component that is there selects it in the view
 * shown and moves the view to it; the rows of the components selected there are marked, so a
 * click on a coloured component in the plan marks its row.
 */
export function ChangesPanel({
  comparison,
  targets,
}: {
  comparison: (CompareModelScene & Compared) | null;
  targets: SelectionTargets;
}) {
  const target = useCurrentSelectionTarget(targets);
  const show = (entityId: string) => {
    target?.select([entityId], "replace");
    target?.reveal?.([entityId]);
  };
  return (
    <div className="changes-panel">
      <p className="changes-caption">{compareCaption(comparison)}</p>
      {comparison === null ? null : comparison.changes.length === 0 ? (
        <p className="changes-caption">Keine Änderungen.</p>
      ) : (
        <ul className="git-changes" aria-label="Änderungen">
          {comparison.changes.map((entry) => (
            <ChangeRow
              key={entry.entityId}
              entry={entry}
              onShow={show}
              marked={target?.ids.has(entry.entityId) ?? false}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
