import { useEffect, type RefObject } from "react";

/**
 * Closes something folded out, e.g. a menu of the topbar: while `open`, a pointer pressed
 * outside `element` calls `onDismiss`, and with `escape` (the default) so does Escape
 * anywhere. Without `escape` the caller handles Escape itself, e.g. only within its list so
 * that the key goes no further.
 */
export function useDismiss(
  open: boolean,
  element: RefObject<HTMLElement | null>,
  onDismiss: () => void,
  { escape = true }: { escape?: boolean } = {},
): void {
  useEffect(() => {
    if (!open) {
      return;
    }
    const closeOutside = (event: PointerEvent) => {
      if (!element.current?.contains(event.target as Node)) {
        onDismiss();
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onDismiss();
      }
    };
    document.addEventListener("pointerdown", closeOutside);
    if (escape) {
      document.addEventListener("keydown", closeOnEscape);
    }
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [open, element, onDismiss, escape]);
}
