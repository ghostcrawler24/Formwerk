import type { AppWindow } from "./AppWindow";

/**
 * The window adapter without a window, for the browser (`npm run dev`) and the tests: it
 * only remembers whether it is maximised. `reportMaximized` plays what the system reports
 * when the window is maximised or restored from outside the title bar.
 */
export class MockAppWindow implements AppWindow {
  #maximized: boolean;
  readonly #listeners = new Set<(maximized: boolean) => void>();

  constructor({ maximized = false }: { maximized?: boolean } = {}) {
    this.#maximized = maximized;
  }

  minimize(): void {}

  toggleMaximize(): void {
    this.reportMaximized(!this.#maximized);
  }

  close(): void {}

  focus(): void {}

  isMaximized(): Promise<boolean> {
    return Promise.resolve(this.#maximized);
  }

  onMaximizedChange(listener: (maximized: boolean) => void): () => void {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  }

  /** The window is maximised (`true`) or restored now, as the system would report it. */
  reportMaximized(maximized: boolean): void {
    this.#maximized = maximized;
    for (const listener of this.#listeners) {
      listener(maximized);
    }
  }
}
