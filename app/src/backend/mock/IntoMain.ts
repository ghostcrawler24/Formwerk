/**
 * „In main mergen“ with a Remote in the mock (#464), like `merge_into_main.rs` of the core: the
 * messages, word for word, and the answers of a merge that a new merge of the same branch
 * gets after a refused Push.
 */

import type { MergeAnswer, MergeEntry, MergeFix, MergeState } from "../BackendClient";

/** How many Pushes of the finish may be refused in a row before it gives up. */
export const MAX_REFUSED_PUSHES = 3;

/** The core's message when the Fetch or the Push failed for another reason; the reason follows. */
export const NOT_FINISHED = "Der Merge wurde nicht abgeschlossen, main steht wie vor dem Merge:";

/** The core's message after three refused Pushes. */
export const REFUSED_THRICE =
  "Der Merge wurde nicht abgeschlossen: GitHub hat den Push dreimal abgelehnt, weil inzwischen jemand anderes main gepusht hat. main steht wie vor dem Merge.";

/** The core's message when Working Changes block the start. */
export const MERGE_BLOCKED =
  "Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";

/** The answers of a merge: per entry and per contradiction of each step, and the repairs. */
export interface MockAnswers {
  readonly step1: readonly (readonly [string, MergeAnswer])[];
  readonly step2: readonly (readonly [string, MergeAnswer])[];
  readonly fixes: readonly (readonly [string, MergeFix])[];
}

/** No answers: the merge of a first try. */
export const NO_ANSWERS: MockAnswers = { step1: [], step2: [], fixes: [] };

/** The answers given in `merge`. */
export function answersOf(merge: MergeState): MockAnswers {
  const decided = (entries: readonly MergeEntry[]) =>
    entries.flatMap((entry) => [
      ...(entry.status.status === "decided" && entry.conflicts.length === 0
        ? [[entry.key, entry.status.answer] as const]
        : []),
      ...entry.conflicts.flatMap((conflict) =>
        conflict.answer === null ? [] : [[`${entry.key}|${conflict.path}`, conflict.answer] as const],
      ),
    ]);
  return {
    step1: decided(merge.step1),
    step2: decided(merge.step2),
    fixes: (merge.result?.fixes ?? []).map(({ entityId, fix }) => [entityId, fix] as const),
  };
}

/** What a merge that runs answers to, as the core's merge does. */
export interface AnsweredMerge {
  answer(key: string, answer: MergeAnswer): MergeState | string;
  keepAll(): MergeState | string;
  fix(entityId: string, fix: MergeFix): MergeState | string;
}

/**
 * Gives `merge` the `answers` of an earlier one, each where its entry or contradiction is the
 * same; those that no longer fit drop. The new entries of step 1, what someone pushed to `main`
 * meanwhile, are kept; step 2 goes on in rounds, since a subblock comes up once its host is
 * decided. Without earlier answers nothing is given.
 */
export function giveAnswers(merge: AnsweredMerge, answers: MockAnswers): void {
  if (answers.step1.length === 0 && answers.step2.length === 0 && answers.fixes.length === 0) {
    return;
  }
  for (const [key, answer] of answers.step1) {
    merge.answer(key, answer);
  }
  merge.keepAll();
  let waiting = [...answers.step2];
  for (;;) {
    const before = waiting.length;
    waiting = waiting.filter(([key, answer]) => typeof merge.answer(key, answer) === "string");
    if (waiting.length === before) {
      break;
    }
  }
  for (const [entityId, fix] of answers.fixes) {
    merge.fix(entityId, fix);
  }
}
