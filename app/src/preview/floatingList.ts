import { useEffect, type CSSProperties, type RefObject } from "react";

/**
 * A list that folds out over everything from a button, at a fixed place in the window, so that
 * neither a dialog nor a panel cuts it off: the choice with preview and the choice with a long
 * list (#626).
 */

/** Where a list of at most `height` px lies: below `button`, or above it where the window ends. */
export function placeBesides(button: HTMLElement | null, height: number): CSSProperties {
  const below = button?.getBoundingClientRect();
  if (below === undefined) {
    return {};
  }
  const room = window.innerHeight - below.bottom;
  return room >= height || room >= below.top
    ? { left: below.left, top: below.bottom + 2 }
    : { left: below.left, bottom: window.innerHeight - below.top + 2 };
}

/**
 * While `open`, the `list` has the focus, and a pointer pressed outside `element` calls `close`,
 * as does scrolling around the list: it stays where it was put.
 */
export function useFloatingList(
  open: boolean,
  element: RefObject<HTMLElement | null>,
  list: RefObject<HTMLElement | null>,
  close: () => void,
): void {
  useEffect(() => {
    if (!open) {
      return;
    }
    list.current?.focus();
    const closeOutside = (event: PointerEvent) => {
      if (!element.current?.contains(event.target as Node)) {
        close();
      }
    };
    const closeOnScroll = (event: Event) => {
      if (!list.current?.contains(event.target as Node)) {
        close();
      }
    };
    document.addEventListener("pointerdown", closeOutside);
    document.addEventListener("scroll", closeOnScroll, true);
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("scroll", closeOnScroll, true);
    };
  }, [open, element, list, close]);
}
