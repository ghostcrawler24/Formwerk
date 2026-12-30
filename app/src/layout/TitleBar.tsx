import { useEffect, useState, type ReactNode } from "react";

import { useAppWindow } from "../window/AppWindow";
import "./TitleBar.css";

/**
 * The title bar at the top of the window, like VS Code (#206): the window has no native
 * frame, so this is the bar the user drags it by. The logo, then `menus` (the shell puts its
 * menus there, the start screen none), a drag area with the name of the open project
 * `title` (none on the start screen) and at the right the window buttons Minimieren,
 * Maximieren or Wiederherstellen while the window is maximised, and Schließen, which go to the
 * window adapter ({@link useAppWindow}).
 *
 * The free parts of the bar are the drag area of Tauri (`data-tauri-drag-region`): dragging
 * there moves the window, with the snapping of Windows to the edges, and a double click
 * maximises or restores it. `panels` (the shell's switches for its panels, #235) stand before
 * the window buttons. Buttons and menus are not part of it.
 */
export function TitleBar({
  title,
  menus,
  panels,
}: {
  title?: string;
  menus?: ReactNode;
  panels?: ReactNode;
}) {
  return (
    <div className="titlebar" role="group" aria-label="Titelleiste" data-tauri-drag-region>
      <span className="logo titlebar-logo" data-tauri-drag-region>
        FORMWERK
      </span>
      {menus}
      <div className="titlebar-drag" data-tauri-drag-region="deep">
        {title === undefined ? null : <h1 className="titlebar-project">{title}</h1>}
      </div>
      {panels}
      <WindowButtons />
    </div>
  );
}

/** Minimieren, Maximieren/Wiederherstellen and Schließen, as symbols of 16 px. */
function WindowButtons() {
  const appWindow = useAppWindow();
  const maximized = useMaximized();
  return (
    <div className="titlebar-window-buttons">
      <button
        type="button"
        className="titlebar-window-button"
        aria-label="Minimieren"
        title="Minimieren"
        onClick={() => appWindow.minimize()}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M3 8.5h10" stroke="currentColor" />
        </svg>
      </button>
      <button
        type="button"
        className="titlebar-window-button"
        aria-label={maximized ? "Wiederherstellen" : "Maximieren"}
        title={maximized ? "Wiederherstellen" : "Maximieren"}
        onClick={() => appWindow.toggleMaximize()}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          {maximized ? (
            <>
              <rect x="3.5" y="5.5" width="7" height="7" fill="none" stroke="currentColor" />
              <path d="M5.5 5.5v-2h7v7h-2" fill="none" stroke="currentColor" />
            </>
          ) : (
            <rect x="3.5" y="3.5" width="9" height="9" fill="none" stroke="currentColor" />
          )}
        </svg>
      </button>
      <button
        type="button"
        className="titlebar-window-button titlebar-close"
        aria-label="Schließen"
        title="Schließen"
        onClick={() => appWindow.close()}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" />
        </svg>
      </button>
    </div>
  );
}

/** Whether the window is maximised, as the window adapter says and reports. */
function useMaximized(): boolean {
  const appWindow = useAppWindow();
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    // The answer to the first question counts only until the window reports something newer.
    let awaited = true;
    const stop = appWindow.onMaximizedChange((now) => {
      awaited = false;
      setMaximized(now);
    });
    void appWindow.isMaximized().then((now) => {
      if (awaited) {
        setMaximized(now);
      }
    });
    return () => {
      awaited = false;
      stop();
    };
  }, [appWindow]);
  return maximized;
}
