import { useCallback, useRef, useState } from "react";

import { keepEqual } from "./keepEqual";

/**
 * `useState` for an answer of the core, which comes anew from JSON each time: what stayed equal
 * stays the same object (see {@link keepEqual}), and an answer that is equal as a whole renders
 * nothing (#628). A `setState` with the value of before would: React renders the component once
 * more before it finds out.
 */
export function useKeptState<Value extends object | null>(
  initial: Value,
): readonly [Value, (value: Value | ((before: Value) => Value)) => void] {
  const [value, setValue] = useState(initial);
  const latest = useRef(initial);
  const set = useCallback((next: Value | ((before: Value) => Value)) => {
    const kept = keepEqual(
      latest.current,
      typeof next === "function" ? next(latest.current) : next,
    );
    if (!Object.is(kept, latest.current)) {
      latest.current = kept;
      setValue(kept);
    }
  }, []);
  return [value, set];
}
