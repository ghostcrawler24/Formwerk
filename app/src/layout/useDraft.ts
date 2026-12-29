import { useState, type Dispatch, type SetStateAction } from "react";

/**
 * What is typed into a field that belongs to a stored value (#541): starts with `initial` and
 * starts over with it whenever `stored` changes. It starts over while rendering, not in an
 * effect: that would run when the field is already on the screen and take away what was typed
 * until then.
 */
export function useDraft<Draft>(
  stored: string | number,
  initial: Draft,
): [Draft, Dispatch<SetStateAction<Draft>>] {
  const [draft, setDraft] = useState(initial);
  const [followed, setFollowed] = useState(stored);
  if (stored !== followed) {
    setFollowed(stored);
    setDraft(initial);
  }
  return [draft, setDraft];
}
