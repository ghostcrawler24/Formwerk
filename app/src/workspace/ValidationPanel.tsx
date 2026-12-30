import { memo, useMemo } from "react";

import type { ProjectDiagnostic, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useProject } from "../project/ProjectContext";
import type { ChangeHandler } from "./Changes";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import type { HintEnvironment } from "./WorkEnvironment";
import "./ValidationPanel.css";

/**
 * Of `diagnostics`, those the panel „Prüfung“ and the counters of the status bar show with
 * the group „Hinweise“ of the working environment `hints` (#314, #347): all, but the warnings
 * of a small slope (see {@link isSmallSlopeHint}) and the hints of a narrow door (see
 * {@link isNarrowDoorHint}) only while their switches are on, and none of them while the
 * switch „Hinweise anzeigen“ is off (#302).
 */
export function shownDiagnostics(
  diagnostics: readonly ProjectDiagnostic[],
  hints: HintEnvironment,
): readonly ProjectDiagnostic[] {
  return diagnostics.filter(
    (diagnostic) =>
      ((hints.shown && hints.smallSlope) || !isSmallSlopeHint(diagnostic)) &&
      ((hints.shown && hints.narrowDoor) || !isNarrowDoorHint(diagnostic)),
  );
}

/** The code of the warning of a small slope, as the kernel gives it (#314). */
export const SMALL_SLOPE_CODE = "smallSlope";

/**
 * Whether `diagnostic` is the warning that the slope of a flat roof lies below the minimum
 * slope of the Project Settings (#314), e.g. „slab slab-001 slope 1 of 1 % is below the
 * minimum slope of 1.5 % for flat roofs“. Told by its code, {@link SMALL_SLOPE_CODE}, not by
 * its wording (`validate_slopes` in `crates/project-kernel/src/component/slab/slopes.rs`).
 */
export function isSmallSlopeHint(diagnostic: ProjectDiagnostic): boolean {
  return diagnostic.severity === "warning" && diagnostic.code === SMALL_SLOPE_CODE;
}

/** The code of the hint of a narrow door, as the kernel gives it (#347). */
export const NARROW_DOOR_CODE = "narrowDoor";

/**
 * Whether `diagnostic` is the hint that the clear width of a door lies below
 * `minimumDoorClearWidth` of the Project Settings (#347). Told by its code,
 * {@link NARROW_DOOR_CODE}, not by its wording.
 */
export function isNarrowDoorHint(diagnostic: ProjectDiagnostic): boolean {
  return diagnostic.severity === "warning" && diagnostic.code === NARROW_DOOR_CODE;
}

/**
 * The code of the error that an opening does not touch its wall, as the kernel gives it (ADR
 * 0018). An opening that only reaches beyond its wall has no row in the panel.
 */
export const SUBBLOCK_DETACHED_CODE = "subblockDetached";

/**
 * The panel „Prüfung“: the Validation Errors and Warnings of the project with level, ID of
 * the Project Entity and message, in the kernel's order, then the geometry hints, each with
 * the level „Geometrie-Hinweis“. Messages appear in the wording of the kernel and of the
 * geometry engine (English in M1). Both lists come with the project state, so a new state
 * after a change replaces what the panel shows. The counters in the status bar do not
 * depend on the panel (see `Workspace`).
 *
 * A hint (see {@link isSmallSlopeHint}, {@link isNarrowDoorHint}) has the level „Hinweis“. A
 * click on a row with the ID of a component selects it in the view shown and moves the view
 * to it (#347); a row „berührt die Wand nicht“ (see {@link SUBBLOCK_DETACHED_CODE}) has
 * the button „In Wand einpassen“, which sends that change for the opening and gives the
 * answer to `handleChange`.
 */
export const ValidationPanel = memo(function ValidationPanel({
  hints,
  targets,
  handleChange,
}: {
  /** The group „Hinweise“ of the working environment, see {@link shownDiagnostics}. */
  hints: HintEnvironment;
  targets: SelectionTargets;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const { diagnostics: all, geometryHints } = useProject(findingsOf);
  const diagnostics = useMemo(() => shownDiagnostics(all, hints), [all, hints]);
  const target = useCurrentSelectionTarget(targets);
  const show = (entityId: string) => {
    target?.select([entityId], "replace");
    target?.reveal?.([entityId]);
  };
  const fit = (entityId: string) => void backend.fitOpenings([entityId]).then(handleChange);
  if (diagnostics.length === 0 && geometryHints.length === 0) {
    return <p className="validation-empty">Keine Fehler, Warnungen oder Geometrie-Hinweise.</p>;
  }
  return (
    <table className="validation-table">
      <thead>
        <tr>
          <th scope="col">Stufe</th>
          <th scope="col">Bauteil-ID</th>
          <th scope="col">Meldung</th>
        </tr>
      </thead>
      <tbody>
        {diagnostics.map((diagnostic, index) => (
          <tr
            key={`diagnostic-${index}`}
            className={`validation-${isHint(diagnostic) ? "hint" : diagnostic.severity}${diagnostic.entityId === null ? "" : " validation-jump"}`}
            tabIndex={diagnostic.entityId === null ? undefined : 0}
            onClick={() => diagnostic.entityId !== null && show(diagnostic.entityId)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && diagnostic.entityId !== null) {
                show(diagnostic.entityId);
              }
            }}
          >
            <td className="validation-level">{levelOf(diagnostic)}</td>
            <td className="validation-id">{diagnostic.entityId ?? "—"}</td>
            <td className="validation-message">
              {diagnostic.message}
              {diagnostic.entityId === null && diagnostic.recordPath !== null ? (
                // Without an ID, the Project Record says where.
                <span className="validation-record">{diagnostic.recordPath}</span>
              ) : null}
              {diagnostic.entityId !== null && diagnostic.code === SUBBLOCK_DETACHED_CODE ? (
                <button
                  type="button"
                  className="btn validation-fit"
                  onClick={(event) => {
                    event.stopPropagation();
                    fit(diagnostic.entityId!);
                  }}
                >
                  In Wand einpassen
                </button>
              ) : null}
            </td>
          </tr>
        ))}
        {geometryHints.map((hint, index) => (
          <tr key={`geometry-hint-${index}`} className="validation-geometry">
            <td className="validation-level">Geometrie-Hinweis</td>
            <td className="validation-id">{hint.entityId}</td>
            <td className="validation-message">{hint.message}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
});

const findingsOf = ({ diagnostics, geometryHints }: ProjectState) => ({
  diagnostics,
  geometryHints,
});

/** Whether `diagnostic` is a hint of the group „Hinweise“ of the working environment. */
function isHint(diagnostic: ProjectDiagnostic): boolean {
  return isSmallSlopeHint(diagnostic) || isNarrowDoorHint(diagnostic);
}

/** The level of `diagnostic` as the panel names it. */
function levelOf(diagnostic: ProjectDiagnostic): string {
  return diagnostic.severity === "error" ? "Fehler" : isHint(diagnostic) ? "Hinweis" : "Warnung";
}
