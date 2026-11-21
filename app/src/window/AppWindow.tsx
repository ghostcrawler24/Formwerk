import { createContext, useContext, type ReactNode } from "react";

/**
 * The window adapter (#206): what the title bar does with the window of the app, which has
 * no native frame. In the desktop app it is the window API of Tauri (`TauriAppWindow`), in
 * the browser and in the tests a mock (`MockAppWindow`). No component calls the window
 * itself.
 */
export interface AppWindow {
  minimize(): void;
  /** Maximises the window, or restores it while it is maximised. */
  toggleMaximize(): void;
  close(): void;
  isMaximized(): Promise<boolean>;
  /**
   * Calls `listener` whenever the window may have been maximised or restored, by the title
   * bar or from outside (a double click on the drag area, Windows snapping it to an edge),
   * with whether it is maximised now. Returns the function that stops it.
   */
  onMaximizedChange(listener: (maximized: boolean) => void): () => void;
  /**
   * Brings the window to the front, restored if it was minimised, e.g. after the sign-in at
   * GitHub in the browser (#419).
   */
  focus(): void;
}

/** A window that does nothing and is never maximised, for an app without an adapter. */
const STILL_WINDOW: AppWindow = {
  minimize() {},
  toggleMaximize() {},
  close() {},
  isMaximized: () => Promise.resolve(false),
  onMaximizedChange: () => () => {},
  focus() {},
};

const AppWindowContext = createContext<AppWindow>(STILL_WINDOW);

/** Makes `appWindow` the {@link AppWindow} of every component inside. */
export function AppWindowProvider({
  appWindow,
  children,
}: {
  appWindow: AppWindow;
  children: ReactNode;
}) {
  return <AppWindowContext.Provider value={appWindow}>{children}</AppWindowContext.Provider>;
}

/**
 * The {@link AppWindow} of the app; without an {@link AppWindowProvider} one that does
 * nothing.
 */
export function useAppWindow(): AppWindow {
  return useContext(AppWindowContext);
}
