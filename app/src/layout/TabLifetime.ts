import { createContext, useContext, useLayoutEffect, useRef, useState } from "react";

/** The lifetime of the open tab around a component; `null` outside of one. */
export const TabLifetimeContext = createContext<AbortSignal | null>(null);

/**
 * Until when the tab the component stands in is open: aborted once it is closed or gone, but not
 * when another tab comes to the front, which unmounts the component. What a view may keep until it
 * is shown again hangs on it (#665). `null` at any other place.
 */
export function useTabLifetime(): AbortSignal | null {
  return useContext(TabLifetimeContext);
}

/** The lifetimes by the id of the tab. */
type Lifetimes = ReadonlyMap<string, AbortController>;

/**
 * The lifetime of each open tab, `ids`. A tab `renamed` from the first to the second id keeps its
 * own, also if another tab gets the old id at the same time (`Registration.formerIds`).
 */
export function useTabLifetimes(
  ids: readonly string[],
  renamed: readonly (readonly [former: string, id: string])[],
): (id: string) => AbortSignal | null {
  const [lifetimes, setLifetimes] = useState<Lifetimes>(() => new Map());
  const next = nextLifetimes(lifetimes, ids, renamed);
  if (next !== lifetimes) {
    setLifetimes(next);
  }

  const committed = useRef<Lifetimes>(lifetimes);
  useLayoutEffect(() => {
    const open = new Set(lifetimes.values());
    committed.current.forEach((lifetime) => {
      if (!open.has(lifetime)) {
        lifetime.abort();
      }
    });
    committed.current = lifetimes;
  }, [lifetimes]);
  useLayoutEffect(() => {
    // In StrictMode React ends and starts every effect once: the tabs are open again.
    setLifetimes((before) =>
      [...before.values()].some(({ signal }) => signal.aborted)
        ? new Map([...before.keys()].map((id) => [id, new AbortController()]))
        : before,
    );
    return () => committed.current.forEach((lifetime) => lifetime.abort());
  }, []);
  return (id) => next.get(id)?.signal ?? null;
}

/** Those of the tabs `ids` after `before`; the very same if nothing changed. */
function nextLifetimes(
  before: Lifetimes,
  ids: readonly string[],
  renamed: readonly (readonly [former: string, id: string])[],
): Lifetimes {
  const moved = new Map(
    renamed.flatMap(([former, id]) => {
      const lifetime = before.get(former);
      return lifetime !== undefined && ids.includes(id) ? [[id, lifetime] as const] : [];
    }),
  );
  const taken = new Set(moved.values());
  const next = new Map(
    ids.map((id) => {
      const own = before.get(id);
      const kept = moved.get(id) ?? (own !== undefined && !taken.has(own) ? own : undefined);
      return [id, kept ?? new AbortController()] as const;
    }),
  );
  const same = next.size === before.size && [...next].every(([id, one]) => before.get(id) === one);
  return same ? before : next;
}
