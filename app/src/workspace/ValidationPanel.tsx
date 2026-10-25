import type { GeometryHint, ProjectDiagnostic } from "../backend/BackendClient";
import "./ValidationPanel.css";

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
