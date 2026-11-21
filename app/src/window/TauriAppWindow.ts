import { getCurrentWindow } from "@tauri-apps/api/window";

import type { AppWindow } from "./AppWindow";

/**
 * The window adapter of the desktop app: the window API of Tauri on the window of the app.
 * The rights for it are in `src-tauri/capabilities/default.json`. Tauri reports no change
 * of „maximiert“ of its own; every change of the size is one, so it asks again after each.
 */
export class TauriAppWindow implements AppWindow {
  readonly #window = getCurrentWindow();

  minimize(): void {
    void this.#window.minimize();
  }

  toggleMaximize(): void {
    void this.#window.toggleMaximize();
  }

  close(): void {
    void this.#window.close();
  }

  focus(): void {
    void this.#window
      .isMinimized()
      .then((minimized) => (minimized ? this.#window.unminimize() : undefined))
      .then(() => this.#window.setFocus());
  }

  isMaximized(): Promise<boolean> {
    return this.#window.isMaximized();
  }

  onMaximizedChange(listener: (maximized: boolean) => void): () => void {
    let stopped = false;
    const unlisten = this.#window.onResized(() => {
      void this.#window.isMaximized().then((maximized) => {
        if (!stopped) {
          listener(maximized);
        }
      });
    });
    return () => {
      stopped = true;
      void unlisten.then((stop) => stop());
    };
  }
}
