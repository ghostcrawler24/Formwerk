import type { ButtonHTMLAttributes } from "react";

import { useLockReason } from "../backend/BackendContext";

/**
 * A button for what the backend refuses while a long action runs (`LOCKED` in `BackendGuard`):
 * greyed out meanwhile, with the reason as its tooltip (#503). It is `aria-disabled`, not
 * `disabled`, so it keeps the focus over the action. No click runs then, nor does Enter in a
 * field of its form, which the browser hands to the submit button.
 */
export function LockableButton({
  title,
  onClick,
  ...button
}: ButtonHTMLAttributes<HTMLButtonElement>) {
  const locked = useLockReason();
  return (
    <button
      {...button}
      title={locked ?? title}
      aria-disabled={locked === null ? undefined : "true"}
      onClick={locked === null ? onClick : (event) => event.preventDefault()}
    />
  );
}
