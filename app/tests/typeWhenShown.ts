import { fireEvent } from "@testing-library/react";

/**
 * Types `value` into the field `find` looks for the moment React has put it on the screen,
 * before its effects run: as early as a user can. Call it before the field appears.
 */
export function typeWhenShown(find: () => HTMLElement | null, value: string) {
  const observer = new MutationObserver(() => {
    const field = find();
    if (field !== null) {
      observer.disconnect();
      fireEvent.change(field, { target: { value } });
    }
  });
  observer.observe(document.body, { childList: true, subtree: true });
}
