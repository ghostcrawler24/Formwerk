import { useContext } from "react";

import { UpdatesContext } from "./updates";
import "./UpdateBar.css";

/**
 * The bar „Neue Version verfügbar: <Version>“ with *Später* (#529), below the title bar of
 * the start screen and of the open project. Nothing without a new version.
 */
export function UpdateBar() {
  const updates = useContext(UpdatesContext);
  if (updates === null || updates.notice === null) {
    return null;
  }
  return (
    <div className="update-bar" role="region" aria-label="Update">
      <p role="status">Neue Version verfügbar: {updates.notice.version}</p>
      <button type="button" className="btn" onClick={updates.postpone}>
        Später
      </button>
    </div>
  );
}
