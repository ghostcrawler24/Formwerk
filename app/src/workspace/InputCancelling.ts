import { useSyncExternalStore } from "react";

/**
 * Lets Rückgängig and Wiederholen drop an input a floor plan has begun: each {@link cancel} gives
 * the floor plan shown another signal ({@link useCancelInputSignal}), without rendering the
 * workspace around it (#627).
 */
export class InputCancelling {
  #signal = 0;
  readonly #listeners = new Set<() => void>();

  readonly cancel = (): void => {
    this.#signal += 1;
    this.#listeners.forEach((listener) => listener());
  };

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  readonly signal = (): number => this.#signal;
}

/** Another number after each {@link InputCancelling.cancel} of `cancelling`. */
export function useCancelInputSignal(cancelling: InputCancelling): number {
  return useSyncExternalStore(cancelling.subscribe, cancelling.signal);
}
