import { useEffect, useLayoutEffect, useRef } from "react";

export type Letter =
  | "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H" | "I" | "J" | "K" | "L" | "M"
  | "N" | "O" | "P" | "Q" | "R" | "S" | "T" | "U" | "V" | "W" | "X" | "Y" | "Z";

/** A key that is no letter, by its name in `KeyboardEvent.key`. */
type NamedKey = "Escape" | "Delete" | "Backspace" | "Tab" | "Home" | "Enter" | "F2" | "F3";

/**
 * A key, alone or with Ctrl, e.g. `"Q"`, `"Escape"`, `"Ctrl+Z"`, `"Ctrl+Shift+Z"`. Shift
 * counts only together with Ctrl: without it, Shift+Q is Q.
 */
export type KeyCombination = Letter | NamedKey | `Ctrl+${Letter}` | `Ctrl+Shift+${Letter}`;

/** What to do on which key combination. */
export type Shortcuts = Readonly<Partial<Record<KeyCombination, () => void>>>;

/**
 * Listens to the keys while the calling component is mounted and runs what `shortcuts`
 * names for the key combination pressed; the latest `shortcuts` of every render counts.
 * Keys typed into an input field and all keys while a dialog is open are left alone, as are
 * those with Alt or Meta; a key with Ctrl counts only where the combination names Ctrl. A key
 * it runs something for does nothing else, e.g. Tab moves no focus, Strg+T opens no tab and F3 no search.
 * With `overriding`, such a key reaches no other `useShortcuts` either, e.g. the shortcuts
 * of the entries of the Pet Palette while it is open, which switch the action begun instead
 * of starting one anew.
 */
export function useShortcuts(
  shortcuts: Shortcuts,
  { overriding = false }: { readonly overriding?: boolean } = {},
): void {
  const latest = useRef(shortcuts);
  useLayoutEffect(() => {
    latest.current = shortcuts;
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      if (leavesKeysAlone(event.target)) {
        return;
      }
      const combination = combinationOf(event);
      const run = combination === null ? undefined : latest.current[combination as KeyCombination];
      if (run !== undefined) {
        event.preventDefault();
        if (overriding) {
          event.stopImmediatePropagation();
        }
        run();
      }
    };
    // Overriding, it listens before the others, which listen when the key bubbles up.
    window.addEventListener("keydown", listener, { capture: overriding });
    return () => window.removeEventListener("keydown", listener, { capture: overriding });
  }, [overriding]);
}

/** The key combination of `event` as {@link KeyCombination} spells it; `null` with Alt or Meta. */
function combinationOf(event: KeyboardEvent): string | null {
  if (event.altKey || event.metaKey) {
    return null;
  }
  const key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
  if (!event.ctrlKey) {
    return key;
  }
  return event.shiftKey ? `Ctrl+Shift+${key}` : `Ctrl+${key}`;
}

/**
 * Whether keys typed at `target` belong to it and are no shortcuts: in an input field,
 * and while a dialog is open, which keeps the rest of the UI out of reach.
 */
export function leavesKeysAlone(target: EventTarget | null): boolean {
  if (document.querySelector("dialog[open]") !== null) {
    return true;
  }
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  return target.isContentEditable || target.closest("input, textarea, select, dialog") !== null;
}
