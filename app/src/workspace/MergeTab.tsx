import type { MergeState, ProjectStorey } from "../backend/BackendClient";
import type { ViewportCompareColours } from "../viewport";
import type { MergeSelection } from "./MergeSelection";
import { MergePlans } from "./MergePlans";
import "./MergeTab.css";

/** The id of the tab „Merge“ in the layout contract; at most one merge runs. */
export const MERGE_TAB = "merge";

/** The title of the tab of `merge`, e.g. „Merge variante → main“. */
export function mergeTabTitle(merge: MergeState): string {
  return `Merge ${merge.source} → ${merge.target}`;
}

/**
 * The tab „Merge <Quelle> → <Ziel>“ in the middle (#363, ADR 0016): only the views of the
 * merge that runs, the floor plans of the Storeys `storeys` (#368, {@link MergePlans}) or 3D,
 * chosen per view (#379), as a splitscreen or one of them in full screen (#378); its list stands in the tab „Merge“ of the
 * left panel (#377, `MergePanel`). Both share
 * `selection`: the current entry of the list is marked in the views, a click on a row moves
 * them to its components, a click on a component marks its row.
 */
export function MergeTab({
  merge,
  storeys,
  storeyId,
  selection,
  compareColors,
}: {
  merge: MergeState;
  storeys: readonly ProjectStorey[];
  /** The Storey of the floor plan shown last in the workspace, which the views show first. */
  storeyId: string | null;
  selection: MergeSelection;
  /** The diff palette of the working environment, in which the views colour (#474). */
  compareColors: ViewportCompareColours;
}) {
  return (
    <div className="merge-tab">
      <MergePlans
        merge={merge}
        storeys={storeys}
        storeyId={storeyId}
        highlighted={selection.highlighted}
        focus={selection.focus}
        onPick={selection.pick}
        compareColors={compareColors}
      />
    </div>
  );
}
