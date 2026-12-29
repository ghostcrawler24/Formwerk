import { useContext } from "react";

import { UpdatesContext } from "./updates";
import "./UpdateBar.css";

/**
 * The bar „Neue Version verfügbar: <Version>“ with *Installieren und neu starten* (#530) and
 * *Später* (#529), below the title bar of the start screen and of the open project. Nothing
 * without a new version.
 */
export function UpdateBar() {
  const updates = useContext(UpdatesContext);
  if (updates === null || updates.notice === null) {
    return null;
  }
  return (
    <div className="update-bar" role="region" aria-label="Update">
      <p role="status">
        {updates.installing
          ? "Update wird geladen…"
          : `Neue Version verfügbar: ${updates.notice.version}`}
      </p>
      {updates.failure !== null && (
        <p className="dialog-refusal" role="alert">
          {updates.failure}
        </p>
      )}
      <button
        type="button"
        className="btn"
        disabled={updates.installing}
        onClick={updates.install}
      >
        Installieren und neu starten
      </button>
      <button
        type="button"
        className="btn"
        disabled={updates.installing}
        onClick={updates.postpone}
      >
        Später
      </button>
    </div>
  );
}
