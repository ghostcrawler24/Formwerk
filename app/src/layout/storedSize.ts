import { useCallback, useState } from "react";

/** Where the sizes stand in the storage of the window: one key per size, the px as text. */
const KEY_PREFIX = "formwerk.size.";

/**
 * A size in px the user sets by dragging, e.g. the height of the history in the panel Git
 * (#376), kept in the storage of the window (`localStorage`), so it stays over a restart of
 * the app; it belongs to the installation, not to a project, and does not go into Git. Gives
 * the stored size under `key`, or `initial` if there is none (or no storage, e.g. a private
 * window), and the function that sets and stores a new one.
 */
export function useStoredSize(key: string, initial: number): [number, (size: number) => void] {
  const [size, setSize] = useState(() => storedSize(key) ?? initial);
  const set = useCallback(
    (next: number) => {
      setSize(next);
      try {
        localStorage.setItem(KEY_PREFIX + key, String(Math.round(next)));
      } catch {
        // Without storage the size holds until the app closes.
      }
    },
    [key],
  );
  return [size, set];
}

/** The size stored under `key`, `null` if there is none or it is not a number. */
function storedSize(key: string): number | null {
  try {
    const text = localStorage.getItem(KEY_PREFIX + key);
    const size = text === null ? NaN : Number(text);
    return Number.isFinite(size) ? size : null;
  } catch {
    return null;
  }
}
