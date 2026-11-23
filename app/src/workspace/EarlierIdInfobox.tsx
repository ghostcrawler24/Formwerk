import type { ProjectIdAlias } from "../backend/BackendClient";
import { useInfobox, type InfoboxField } from "../layout/contract";
import { findAlias } from "./IdAliases";
import { useCurrentSelectionTarget, type SelectionTarget, type SelectionTargets } from "./SelectionTarget";

/**
 * The row „Früher“ of the infobox (#461) while the calling component is mounted: with exactly
 * one entity selected in `target` that has a Main ID and had a Branch ID (`aliases`, the
 * `idAliases` of the project state), the Branch ID; in a branch not updated since the entity
 * arrived in `main`, the row „Im Branch noch“ with the Branch ID the records still have.
 */
export function useEarlierIdInfobox(
  target: SelectionTarget | null,
  aliases: readonly ProjectIdAlias[] | undefined,
): void {
  const [selected] = target !== null && target.ids.size === 1 ? target.ids : [];
  const alias = selected === undefined ? undefined : findAlias(aliases, selected);
  const fields: InfoboxField[] =
    alias === undefined
      ? []
      : [
          {
            kind: "text",
            id: "earlier-id",
            label: alias.pending ? "Im Branch noch" : "Früher",
            value: alias.earlier,
            note: alias.pending
              ? `Der Branch ist noch nicht aktualisiert: ${alias.current} heißt in main schon so`
              : `Branch ID von ${alias.current}`,
          },
        ];
  useInfobox(fields);
}

/**
 * Offers the row of {@link useEarlierIdInfobox} for the selection of the view shown in
 * `targets`; the workspace puts it where it is mounted as long as the project is open, the
 * statusbar.
 */
export function EarlierIdInfoboxHost({
  targets,
  aliases,
}: {
  targets: SelectionTargets;
  aliases: readonly ProjectIdAlias[] | undefined;
}) {
  useEarlierIdInfobox(useCurrentSelectionTarget(targets), aliases);
  return null;
}
