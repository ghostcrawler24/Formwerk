/** Something that sits in a host, with what sits in it. */
export interface Hosted<Entry> {
  readonly entry: Entry;
  readonly subblocks: readonly Hosted<Entry>[];
}

/**
 * `entries`, each named by `idOf`, as a tree over any number of levels: every one under its host
 * (`hostOf`), in their order. One without a host, or whose host is not among them, stands on
 * top. Of those that sit in each other in a loop, which only a broken project has, one stands on
 * top after all these, with the others under it, so every entry is there, once.
 */
export function hostTree<Entry>(
  entries: readonly Entry[],
  idOf: (entry: Entry) => string,
  hostOf: (entry: Entry) => string | null | undefined,
): Hosted<Entry>[] {
  const byId = new Map(entries.map((entry) => [idOf(entry), entry]));
  const hostEntry = (entry: Entry) => byId.get(hostOf(entry) ?? "");
  const inside = new Map<Entry, Entry[]>();
  for (const entry of entries) {
    const host = hostEntry(entry);
    if (host !== undefined) {
      const siblings = inside.get(host);
      if (siblings === undefined) {
        inside.set(host, [entry]);
      } else {
        siblings.push(entry);
      }
    }
  }

  const placed = new Set<Entry>();
  const place = (entry: Entry): Hosted<Entry> => {
    placed.add(entry);
    const subblocks: Hosted<Entry>[] = [];
    for (const subblock of inside.get(entry) ?? []) {
      if (!placed.has(subblock)) {
        subblocks.push(place(subblock));
      }
    }
    return { entry, subblocks };
  };
  const top = entries.filter((entry) => hostEntry(entry) === undefined).map(place);
  for (const entry of entries) {
    if (!placed.has(entry)) {
      // Up from what no top one holds lies a loop: the first of it met again holds them all.
      const above = new Set<Entry>();
      let current = entry;
      while (!above.has(current)) {
        above.add(current);
        current = hostEntry(current) ?? current;
      }
      top.push(place(current));
    }
  }
  return top;
}
