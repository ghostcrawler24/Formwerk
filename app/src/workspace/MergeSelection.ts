import { useMemo, useState } from "react";

import type { MergeEntry, MergeState } from "../backend/BackendClient";

/** The parts of the step bar of a merge. */
export type MergeStep = "step1" | "step2" | "result";

/** The components a click on a row moves the views to; each click gives a new `signal`. */
export interface MergeFocus {
  readonly entityIds: readonly string[];
  readonly signal: number;
}

/**
 * What the list of the merge in the tab „Merge“ of the left panel and its views in the tab
 * „Merge“ in the middle share (#377), so that each follows the other: the step `shown` and
 * its `current` entry (the one last clicked, in a row or in a view, else the first open one),
 * whose components are `highlighted` in the views. `show` shows a step of the step bar,
 * `select` a row clicked, which moves the views to its components (`focus`); `pick` a
 * component clicked in a view, which marks its row, in step 2 if the step shown does not have
 * it; `answered` the state after an answer, which shows the first step still open.
 */
export interface MergeSelection {
  readonly shown: MergeStep;
  readonly current: MergeEntry | undefined;
  readonly highlighted: ReadonlySet<string>;
  readonly focus: MergeFocus | null;
  show(step: MergeStep): void;
  select(entry: MergeEntry): void;
  pick(entityId: string): void;
  answered(merge: MergeState): void;
}

/**
 * The {@link MergeSelection} of the merge `merge` that runs, kept by the workspace while it
 * runs; each merge started begins at its first open step without a current entry clicked.
 */
export function useMergeSelection(merge: MergeState | null): MergeSelection {
  const [running, setRunning] = useState(merge !== null);
  const [shown, setShown] = useState<MergeStep>(() =>
    merge === null ? "step1" : firstOpenStep(merge),
  );
  // The entry last clicked, in a row or in a view (#368).
  const [selected, setSelected] = useState<string | null>(null);
  const [focus, setFocus] = useState<MergeFocus | null>(null);
  if (running !== (merge !== null)) {
    setRunning(merge !== null);
    setShown(merge === null ? "step1" : firstOpenStep(merge));
    setSelected(null);
    setFocus(null);
  }

  return useMemo((): MergeSelection => {
    const entriesOf = (step: MergeStep) =>
      merge === null ? [] : step === "step1" ? merge.step1 : step === "step2" ? merge.step2 : [];
    const shownEntries = entriesOf(shown);
    const current =
      shownEntries.find((entry) => entry.key === selected) ??
      shownEntries.find((entry) => entry.status.status === "open");
    return {
      shown,
      current,
      highlighted: new Set(current?.shown ?? []),
      focus,
      show(step) {
        setShown(step);
        setSelected(null);
      },
      select(entry) {
        setSelected(entry.key);
        setFocus((before) => ({ entityIds: entry.shown, signal: (before?.signal ?? 0) + 1 }));
      },
      pick(entityId) {
        const step: MergeStep = shown === "step2" ? "step2" : "step1";
        const other: MergeStep = step === "step1" ? "step2" : "step1";
        const found = (entries: readonly MergeEntry[]) =>
          entries.find((entry) => entry.shown.includes(entityId));
        const inShown = found(entriesOf(step));
        const entry = inShown ?? found(entriesOf(other));
        if (entry !== undefined) {
          setShown(inShown !== undefined ? step : other);
          setSelected(entry.key);
        }
      },
      answered(answered) {
        setShown(firstOpenStep(answered));
        setSelected(null);
      },
    };
  }, [merge, shown, selected, focus]);
}

/** The first step with an open entry, else the result. */
function firstOpenStep(merge: MergeState): MergeStep {
  if (!merge.step1Done) {
    return "step1";
  }
  return merge.step2Done ? "result" : "step2";
}
