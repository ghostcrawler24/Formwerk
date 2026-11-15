import { useEffect, useState } from "react";

import { leavesKeysAlone, type Letter } from "./useShortcuts";

/**
 * Whether the letter `key` is held down, for a key + click, e.g. Z + click for the magic wand of
 * the tool *Decke* (#317): from its key going down until it comes up again or the window loses
 * the focus, while `active`. As with {@link useShortcuts}, a key typed into an input field or
 * while a dialog is open does not count, nor one with Ctrl, Alt or Meta; Shift does not matter.
 * A key held down repeats nothing.
 */
export function useHeldKey(key: Letter, active: boolean): boolean {
  const [held, setHeld] = useState(false);
  useEffect(() => {
    if (!active) {
      setHeld(false);
      return;
    }
    const isKey = (event: KeyboardEvent) => event.key.toUpperCase() === key;
    const down = (event: KeyboardEvent) => {
      if (
        !isKey(event) ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        leavesKeysAlone(event.target)
      ) {
        return;
      }
      setHeld(true);
    };
    const up = (event: KeyboardEvent) => {
      if (isKey(event)) {
        setHeld(false);
      }
    };
    const away = () => setHeld(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", away);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", away);
    };
  }, [key, active]);
  return held;
}
