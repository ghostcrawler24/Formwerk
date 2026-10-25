import { useCallback, useEffect, useState, type ReactNode } from "react";
import "./Toast.css";

/**
 * How long a toast stays. Longer than the template's 2.6 s: the messages of the core often
 * name a folder and take a moment to read.
 */
const TOAST_DURATION_MS = 6000;

/**
 * A toast: a short message at the bottom of the screen that goes away by itself, for
 * errors, blocked changes and confirmations. `showToast` shows a message, replacing the one before;
 * `toast` is the element to render.
 */
export function useToast(): { toast: ReactNode; showToast: (message: string) => void } {
  // A new object for every message, so the same message again shows for the full time.
  const [shown, setShown] = useState<{ message: string } | null>(null);

  useEffect(() => {
    if (shown === null) {
      return;
    }
    const timer = setTimeout(() => setShown(null), TOAST_DURATION_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  const showToast = useCallback((message: string) => setShown({ message }), []);

  const toast =
    shown === null ? null : (
      <div className="toast" role="alert">
        {shown.message}
      </div>
    );
  return { toast, showToast };
}
