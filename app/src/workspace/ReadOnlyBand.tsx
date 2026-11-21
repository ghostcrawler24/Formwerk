import "./ReadOnlyBand.css";

/**
 * The band in the head of a view on another Model Branch (#385): „Nur lesbar: <branch>“, the
 * button „Zu <branch> wechseln“ (`onSwitch`) and the button „Auswahl in <aktueller Branch>
 * übernehmen“ (`takeOver`, greyed out without a selection, #389; the 3D view has none).
 */
export function ReadOnlyBand({
  branch,
  onSwitch,
  takeOver,
}: {
  branch: string;
  onSwitch: () => void;
  takeOver?: { label: string; disabled: boolean; run: () => void };
}) {
  return (
    <div className="read-only-band" role="note">
      <span className="read-only-band-text">Nur lesbar: {branch}</span>
      <button type="button" className="btn" onClick={onSwitch}>
        Zu {branch} wechseln
      </button>
      {takeOver !== undefined && (
        <button type="button" className="btn" disabled={takeOver.disabled} onClick={takeOver.run}>
          {takeOver.label}
        </button>
      )}
    </div>
  );
}
