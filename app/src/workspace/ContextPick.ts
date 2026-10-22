import { useState } from "react";

import type { ChangeCommand } from "./ChangeAction";
import type { ContextMenuItem } from "./ContextMenu";
import { SAMENESS_LABELS, type Sameness } from "./SelectSame";
import type { Selection } from "./Selection";

/** What a right click in the floor plan does, and the context menu it may open. */
export interface ContextPick {
  /**
   * Takes a right click on the component `entityId`, `null` beside every one. Whether the
   * context menu opens, with {@link contextMenu} for the selection.
   */
  readonly onContextPick: (entityId: string | null) => boolean;
  /**
   * The entries of the context menu: „Löschen“, „Bezugsseite“, „Schnittpunkt“,
   * „Eigenschaften“ and „Alle gleichen auswählen“ with *gleicher Typ*, *gleicher Aufbau* and
   * *gleicher Layer*.
   */
  readonly contextMenu: readonly ContextMenuItem[];
}

/**
 * The right click (Rechtsklick) of the tools of the floor plan. It cancels at once all that
 * `cancels` would take back of a begun action (each is called; each says whether it did
 * something), then clears the kept points of the track with `clearTrack`, which alone do
 * not keep the menu shut. If nothing was cancelled, with „Auswahl“ on (`selecting`) and on
 * a component, the context menu opens: on a component not selected after selecting exactly
 * it, on a selected one for the whole selection. Its entries run `deletion` („Löschen“),
 * `referenceSide` („Bezugsseite“), `intersection` („Schnittpunkt“, greyed out unless two
 * selected walls can meet) and `openSettings` („Eigenschaften“, the settings dialog
 * for the selection, as with a double click), and „Alle gleichen auswählen“ with *gleicher
 * Typ*, *gleicher Aufbau* and *gleicher Layer* runs `selectSame` for the component right-
 * clicked (#142), greyed out where `comparable` says it cannot be compared. Beside every
 * component, and with „Wand“ or „Messen“ on, it opens nothing and the selection stays.
 */
export function useContextPick({
  cancels,
  clearTrack,
  selecting,
  selection,
  deletion,
  referenceSide,
  intersection,
  openSettings,
  comparable,
  selectSame,
}: {
  cancels: readonly (() => boolean)[];
  clearTrack: () => void;
  selecting: boolean;
  selection: Selection;
  deletion: ChangeCommand;
  referenceSide: ChangeCommand;
  intersection: ChangeCommand;
  openSettings: (entityIds: readonly string[]) => void;
  comparable: (entityId: string) => boolean;
  selectSame: (entityId: string, sameness: Sameness) => void;
}): ContextPick {
  // The component of the last right click that opened the menu.
  const [picked, setPicked] = useState<string | null>(null);
  return {
    onContextPick: (entityId) => {
      // Every one is called: a right click cancels all that is begun at once.
      const cancelled = cancels.map((cancel) => cancel()).includes(true);
      clearTrack();
      if (cancelled || !selecting || entityId === null) {
        return false;
      }
      if (!selection.ids.has(entityId)) {
        selection.click(entityId, false);
      }
      setPicked(entityId);
      return true;
    },
    contextMenu: [
      { id: "delete", label: "Löschen", ...deletion },
      { id: "reference-side", label: "Bezugsseite", ...referenceSide },
      {
        id: "intersection",
        label: "Schnittpunkt",
        run: intersection.run,
        disabled: intersection.disabled,
      },
      // The settings dialog of M3, for the whole selection as with a double click.
      { id: "properties", label: "Eigenschaften", run: () => openSettings([...selection.ids]) },
      ...SAMENESS_LABELS.map(({ sameness, label }) => ({
        id: `select-same-${sameness}`,
        label,
        disabled: picked === null || !comparable(picked),
        run: () => {
          if (picked !== null) {
            selectSame(picked, sameness);
          }
        },
      })),
    ],
  };
}
