import type { ProjectIdAlias } from "../backend/BackendClient";

/**
 * How an ID written in a text is shown and acted on (#461, ADR 0019): texts keep the ID they
 * were written with, so the current one is looked up in `ProjectState.idAliases`.
 */
export interface ShownId {
  /** The ID to show: the Main ID once the entity has one. */
  readonly shown: string;
  /** The ID the records of the open state have: what a click selects. */
  readonly select: string;
  /** The tooltip, „früher wall~DV-7f3k9q“ or „im Branch noch wall~DV-7f3k9q“; none without a change. */
  readonly tooltip: string | null;
}

/**
 * The tooltip of an ID that changed from `earlier`, „früher …“, or „im Branch noch …“ while
 * the branch is not updated yet (`pending`).
 */
export function earlierTooltip(alias: Pick<ProjectIdAlias, "earlier" | "pending">): string {
  return alias.pending ? `im Branch noch ${alias.earlier}` : `früher ${alias.earlier}`;
}

/** The alias in which `id` is the Branch ID or the Main ID; `undefined` for any other. */
export function findAlias(
  aliases: readonly ProjectIdAlias[] | undefined,
  id: string,
): ProjectIdAlias | undefined {
  return aliases?.find((alias) => alias.earlier === id || alias.current === id);
}

/** What to show and select for `id`, written in a text; `id` itself without an alias. */
export function shownId(aliases: readonly ProjectIdAlias[] | undefined, id: string): ShownId {
  const alias = findAlias(aliases, id);
  if (alias === undefined) {
    return { shown: id, select: id, tooltip: null };
  }
  return {
    shown: alias.current,
    select: alias.pending ? alias.earlier : alias.current,
    tooltip: earlierTooltip(alias),
  };
}
