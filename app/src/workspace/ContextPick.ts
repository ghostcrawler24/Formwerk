import { useState } from "react";

import type { DetailComponents } from "./ComponentListSource";
import type { ContextMenuItem } from "./ContextMenu";
import type { LayerEntries } from "./LayerEntries";
import { hostOfSelectedDetail } from "./SelectedDetails";
import { SAMENESS_LABELS, type Sameness } from "./SelectSame";
import type { Selection } from "./Selection";
import { viewAppearanceItem } from "./ViewAppearanceDialog";

/** „Darstellung in dieser View…“ of a floor plan (#592): what opens it, or why it cannot. */
export interface ViewAppearance {
  readonly open: (entityIds: readonly string[]) => void;
  readonly impossible: string | null;
}

/** What a right click in the floor plan does, and the context menu it may open. */
export interface ContextPick {
  /**
   * Takes a right click on the component `entityId`, `null` beside every one. Whether the
   * context menu opens, with {@link contextMenu} for the selection.
   */
  readonly onContextPick: (entityId: string | null) => boolean;
  /**
   * The entries of the context menu: „Löschen“, „Bezugsseite“, „Schnittpunkt“,
   * „Eigenschaften“, „Darstellung in dieser View…“ and „Alle gleichen auswählen“ with *gleicher Typ*, *gleicher Aufbau* and
   * *gleicher Layer*, „Ausschneiden“, „Kopieren“ and „Einfügen“, „Kommentar…“, „Issue…“, then
   * the Layer entries; on a locked Layer only those.
   */
  readonly contextMenu: readonly ContextMenuItem[];
}

/**
 * The right click (Rechtsklick) of the tools of the floor plan. It cancels at once all that
 * `cancels` would take back of a begun action (each is called; each says whether it did
 * something), then clears the kept points of the track with `clearTrack`, which alone do
 * not keep the menu shut. If nothing was cancelled, with „Auswahl“ on (`selecting`) and on
 * a component, the context menu opens: on a component not selected after selecting exactly
 * it, on a selected one for the whole selection, and so on the window or door of the one promoted
 * detail of `details` selected, which the plan does not draw by itself (#647). Its entries are
 * first `actions`, the Edit Actions of the context menu („Löschen“, „Bezugsseite“,
 * „Schnittpunkt“, greyed out where the selection refuses them, see `contextMenuActions`), then
 * `openSettings` („Eigenschaften“, the settings dialog for the selection, as with a double click), then
 * `appearance` („Darstellung in dieser View…“, the View Overrides of the selection, #592), and
 * „Alle gleichen auswählen“ with *gleicher Typ*, *gleicher Aufbau* and *gleicher Layer*
 * runs `selectSame` for the component right-clicked (#142), greyed out where `comparable`
 * says it cannot be compared. Then come the entries of `clipboard`, „Ausschneiden“, „Kopieren“
 * and „Einfügen“ (#325), then „Kommentar…“, which runs `comment` for the selection (#383),
 * „Issue…“, which runs `issue` for it (#412), and last the Layer entries of `layers` for the
 * component right-clicked (#175). A right click on a component on a locked Layer (#171) keeps
 * the selection, which cannot take it, and opens a menu of only its Layer
 * entries. Beside every component, and with „Wand“ or „Messen“ on, it opens nothing and the
 * selection stays.
 */
export function useContextPick({
  cancels,
  clearTrack,
  selecting,
  selection,
  details,
  actions,
  openSettings,
  appearance,
  comparable,
  selectSame,
  clipboard,
  comment,
  issue,
  layers,
}: {
  cancels: readonly (() => boolean)[];
  clearTrack: () => void;
  selecting: boolean;
  selection: Selection;
  details: DetailComponents;
  actions: readonly ContextMenuItem[];
  openSettings: (entityIds: readonly string[]) => void;
  appearance: ViewAppearance;
  comparable: (entityId: string) => boolean;
  selectSame: (entityId: string, sameness: Sameness) => void;
  clipboard: readonly ContextMenuItem[];
  comment: (entityIds: readonly string[]) => void;
  issue: (entityIds: readonly string[]) => void;
  layers: LayerEntries;
}): ContextPick {
  // The component of the last right click that opened the menu.
  const [picked, setPicked] = useState<string | null>(null);
  // The entries for the selection, then the Layer entries (#175); on a component on a
  // locked Layer (#171), which the selection cannot take, only those.
  const forSelection: ContextMenuItem[] = [
    ...actions,
    // The settings dialog of M3, for the whole selection as with a double click.
    { id: "properties", label: "Eigenschaften", run: () => openSettings([...selection.ids]) },
    // The View Overrides of the whole selection in the View shown (#592).
    viewAppearanceItem(appearance.impossible, () => appearance.open([...selection.ids])),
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
    ...clipboard,
    // A Comment Thread at the selection (#383).
    { id: "comment", label: "Kommentar…", run: () => comment([...selection.ids]) },
    // A GitHub issue that names the selection (#412).
    { id: "issue", label: "Issue…", run: () => issue([...selection.ids]) },
  ];
  return {
    onContextPick: (entityId) => {
      // Every one is called: a right click cancels all that is begun at once.
      const cancelled = cancels.map((cancel) => cancel()).includes(true);
      clearTrack();
      if (cancelled || !selecting || entityId === null) {
        return false;
      }
      const meant =
        selection.ids.has(entityId) || hostOfSelectedDetail(selection.ids, details) === entityId;
      if (!meant && !layers.locked(entityId)) {
        selection.click(entityId, false);
      }
      setPicked(entityId);
      return true;
    },
    contextMenu: [
      ...(picked !== null && layers.locked(picked) ? [] : forSelection),
      ...layers.entries(picked),
    ],
  };
}
