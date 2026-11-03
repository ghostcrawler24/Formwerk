import type { GeometryHint, ProjectDiagnostic } from "../backend/BackendClient";
import type { HintEnvironment } from "./WorkEnvironment";
import "./ValidationPanel.css";

/**
 * Of `diagnostics`, those the panel „Prüfung“ and the counters of the status bar show with
 * the group „Hinweise“ of the working environment `hints` (#314): all, but the warnings of a
 * small slope (see {@link isSmallSlopeHint}) only while their switch is on.
 */
export function shownDiagnostics(
  diagnostics: readonly ProjectDiagnostic[],
  hints: HintEnvironment,
): readonly ProjectDiagnostic[] {
  return hints.smallSlope
    ? diagnostics
    : diagnostics.filter((diagnostic) => !isSmallSlopeHint(diagnostic));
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

/**
 * The panel „Prüfung“: the Validation Errors and Warnings of the project with level, ID of
 * the Project Entity and message, in the kernel's order, then the geometry hints, each with
 * the level „Geometrie-Hinweis“. Messages appear in the wording of the kernel and of the
 * geometry engine (English in M1). Both lists come with the project state, so a new state
 * after a change replaces what the panel shows. The counters in the status bar do not
 * depend on the panel (see `Workspace`).
 */
export function ValidationPanel({
  diagnostics,
  geometryHints,
}: {
  diagnostics: readonly ProjectDiagnostic[];
  geometryHints: readonly GeometryHint[];
}) {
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
          <tr key={`diagnostic-${index}`} className={`validation-${diagnostic.severity}`}>
            <td className="validation-level">
              {diagnostic.severity === "error" ? "Fehler" : "Warnung"}
            </td>
            <td className="validation-id">{diagnostic.entityId ?? "—"}</td>
            <td className="validation-message">
              {diagnostic.message}
              {diagnostic.entityId === null && diagnostic.recordPath !== null ? (
                // Without an ID, the Project Record says where.
                <span className="validation-record">{diagnostic.recordPath}</span>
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
}
