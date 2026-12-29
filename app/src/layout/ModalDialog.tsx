import { useEffect, useId, useRef, type ReactElement } from "react";

import { ActionProgress } from "../progress/ActionProgress";

/**
 * The open dialog: a native `<dialog>`, shown with `showModal()`, so it lies over
 * everything and the rest cannot be used meanwhile. So the bar of a long action (#503) is in
 * it. Escape closes it in the browser; then `onClosed` tells the shell.
 */
export function ModalDialog({
  title,
  component,
  onClosed,
}: {
  title: string;
  component: ReactElement;
  onClosed: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const headingId = useId();

  useEffect(() => {
    const element = dialog.current;
    if (element === null) {
      return;
    }
    if (!element.open) {
      element.showModal();
    }
    // Closing it before it leaves the page gives the focus back to where it was.
    return () => {
      if (element.open) {
        element.close();
      }
    };
  }, []);

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby={headingId}
      // A dialog shown again at once (React's StrictMode mounts twice) is open by the
      // time the "close" of the first time arrives.
      onClose={(event) => {
        if (!event.currentTarget.open) {
          onClosed();
        }
      }}
    >
      <h3 id={headingId} className="dialog-title">
        {title}
      </h3>
      {component}
      <ActionProgress floating />
    </dialog>
  );
}
