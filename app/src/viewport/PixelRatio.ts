/**
 * Calls `changed` whenever the window has another number of pixels per CSS pixel
 * (`devicePixelRatio`), e.g. on another screen or with another scaling of Windows (#665), until
 * `signal` is aborted. The browser only tells whether one given value still holds, so every change
 * asks for the new one. jsdom has no media queries and never tells.
 */
export function onPixelRatioChange(signal: AbortSignal, changed: () => void): void {
  if (typeof window.matchMedia !== "function") {
    return;
  }
  window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`).addEventListener(
    "change",
    () => {
      onPixelRatioChange(signal, changed);
      changed();
    },
    { once: true, signal },
  );
}
