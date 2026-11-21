/*
 * The Comment Threads of the mock (#383), like `comment_thread.rs` in the kernel and
 * `comment_threads.rs` in the orchestrator: each thread a Project Record of its own,
 * `comments/<id>.json`, with the prefix and counter `comment`. The mock keeps them in the
 * state of the project, so Rückgängig and the branches take them along.
 */

import type { CommentEntry, CommentIssue, CommentThread } from "../BackendClient";
import type { JsonValue } from "../bindings";
import {
  changedTo,
  entityIdsOf,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockOutcome,
  type MockProjectState,
} from "./MockProject";

/** The ID prefix of a Comment Thread and its counter. */
export const COMMENT_PREFIX = "comment";

/** The core's message when the Git configuration names no author (`user.name`). */
export const AUTHOR_NAME_MISSING = "Für den Autor fehlt in der Git-Konfiguration user.name.";

/** The Comment Threads of `state`, by ID. */
export function commentThreads(state: MockProjectState): readonly CommentThread[] {
  return state.comments ?? [];
}

/** Path of the record of the thread `id`, as the kernel writes it. */
export function commentRecordPath(id: string): string {
  return `comments/${id}.json`;
}

/** The thread `thread` as the kernel compares its record (`references`, `resolved`, `issue`, `entries`). */
export function commentRecord(thread: CommentThread): JsonValue {
  return {
    references: { objectRefs: thread.objectRefs },
    resolved: thread.resolved,
    ...(thread.issue == null ? {} : { issue: thread.issue.url }),
    entries: Object.fromEntries(
      thread.entries.map(({ key, author, time, text }) => [key, { author, time, text }]),
    ),
  };
}

/**
 * The thread `id` of its record `record` as {@link commentRecord} gives it, e.g. as the merge
 * (#395) makes it, the entries by time, then by key.
 */
export function commentThreadOf(id: string, record: JsonValue): CommentThread {
  const fields = record as {
    references: { objectRefs: string[] };
    resolved: boolean;
    issue?: string;
    entries: Record<string, { author: string; time: string; text: string }>;
  };
  const issue = linkedIssue(fields.issue);
  return {
    id,
    objectRefs: fields.references.objectRefs,
    resolved: fields.resolved,
    ...(issue === undefined ? {} : { issue }),
    entries: Object.entries(fields.entries)
      .map(([key, { author, time, text }]) => ({ key, author, time, text }))
      .sort(byTime),
  };
}

/**
 * The issue the address `url` names (#414): its number is the end of the address, its title
 * unknown until the list of issues says it; `undefined` without an address or a number.
 */
function linkedIssue(url: string | undefined): CommentIssue | undefined {
  const number = Number(url?.split("/").pop());
  return url === undefined || !Number.isInteger(number)
    ? undefined
    : { number, url, title: null };
}

/** Entries of a thread by time, then by key, like the kernel lists them. */
function byTime(left: CommentEntry, right: CommentEntry): number {
  return (
    (left.time < right.time ? -1 : left.time > right.time ? 1 : 0) ||
    (left.key < right.key ? -1 : left.key > right.key ? 1 : 0)
  );
}

/**
 * „Kommentar anlegen“ like the core: a new thread at the components `objectRefs` (each once)
 * with the first entry `text` by `author` at `time` (RFC 3339 in UTC), the next ID of the
 * counter `comment`. No component, an ID that is no component of the mock and an empty text
 * are an invalid change, in the kernel's words.
 */
export function createComment(
  objectRefs: readonly string[],
  text: string,
  author: string,
  time: string,
): MockChange {
  return (state, numbers) => {
    if (objectRefs.length === 0) {
      return invalid("invalid change: a comment needs at least one component");
    }
    const components = new Set(entityIdsOf(state.project));
    const unknown = objectRefs.find((id) => !components.has(id));
    if (unknown !== undefined) {
      return invalid(`invalid change: ${unknown} is no 3D Object`);
    }
    if (text.trim() === "") {
      return invalid("invalid change: a comment needs a text");
    }
    const threads = commentThreads(state);
    const number =
      highestNumber(
        threads.map(({ id }) => id),
        COMMENT_PREFIX,
        numbers.comment ?? 0,
      ) + 1;
    const id = numberedId(COMMENT_PREFIX, number);
    const thread: CommentThread = {
      id,
      objectRefs: [...new Set(objectRefs)],
      resolved: false,
      entries: [{ key: `${time.replace(/[-:]/g, "")}-m${number}`, author, time, text }],
    };
    return changedTo(
      { ...state, comments: [...threads, thread] },
      { numbers: { comment: number } },
    );
  };
}

/** The thread `id` of `state` and the others, or the kernel's invalid change. */
function findThread(
  state: MockProjectState,
  id: string,
): { thread: CommentThread; others: readonly CommentThread[] } | MockOutcome {
  const threads = commentThreads(state);
  const thread = threads.find((candidate) => candidate.id === id);
  if (thread === undefined) {
    return invalid(`invalid change: ${id} is no Comment Thread`);
  }
  return { thread, others: threads };
}

/** `state` with the thread `thread` in place of the one of its ID. */
function withThread(
  state: MockProjectState,
  others: readonly CommentThread[],
  thread: CommentThread,
): MockOutcome {
  return changedTo({
    ...state,
    comments: others.map((other) => (other.id === thread.id ? thread : other)),
  });
}

/**
 * The replies given so far, for the short ID of the next one: like the kernel's random short
 * ID, two branches replying to the same thread in the same second get different keys (#395).
 */
let replies = 0;

/**
 * „Antworten“ (#387) like the core: a new entry `text` by `author` at `time` of the thread
 * `id`, listed by time, then by key. An ID that is no thread, an empty text and a key the
 * thread has already are an invalid change, in the kernel's words.
 */
export function replyToComment(
  id: string,
  text: string,
  author: string,
  time: string,
): MockChange {
  return (state) => {
    const found = findThread(state, id);
    if (!("thread" in found)) {
      return found;
    }
    const { thread, others } = found;
    if (text.trim() === "") {
      return invalid("invalid change: a reply needs a text");
    }
    const key = `${time.replace(/[-:]/g, "")}-r${++replies}`;
    if (thread.entries.some((entry) => entry.key === key)) {
      return invalid(`invalid change: ${id} has an entry ${key} already`);
    }
    const entries = [...thread.entries, { key, author, time, text }].sort(byTime);
    return withThread(state, others, { ...thread, entries });
  };
}

/** „Erledigt“ (`resolved` true) and „Wieder öffnen“ (false) of the thread `id` (#387). */
export function resolveComment(id: string, resolved: boolean): MockChange {
  return (state) => {
    const found = findThread(state, id);
    if (!("thread" in found)) {
      return found;
    }
    return withThread(state, found.others, { ...found.thread, resolved });
  };
}

/**
 * „Mit Issue verknüpfen“ (`url` the address of the issue) and „Verknüpfung lösen“ (`null`) of
 * the thread `id` (#414): the field `issue` of its record. An ID that is no thread is an
 * invalid change, in the kernel's words.
 */
export function linkCommentToIssue(id: string, url: string | null): MockChange {
  return (state) => {
    const found = findThread(state, id);
    if (!("thread" in found)) {
      return found;
    }
    const { issue: _, ...thread } = found.thread;
    const issue = url === null ? undefined : linkedIssue(url);
    return withThread(state, found.others, issue === undefined ? thread : { ...thread, issue });
  };
}

/** The length the title of an issue made of a thread is cut to, as in the core. */
const TITLE_LENGTH = 80;

/**
 * Title and text of the issue *Als Issue anlegen* makes of `thread` (#414), word for word as
 * the core does (`issues.rs`): the title is the first line of the first entry cut to 80
 * characters, the text the entries with author and time (UTC), below the components as `#<id>`.
 */
export function issueText(thread: CommentThread): { title: string; body: string } {
  const first =
    thread.entries[0]?.text
      .split("\n")
      .find((line) => line.trim() !== "")
      ?.trim() ?? "";
  const characters = [...first];
  const title =
    characters.length > TITLE_LENGTH
      ? `${characters
          .slice(0, TITLE_LENGTH - 1)
          .join("")
          .trimEnd()}…`
      : first;
  const entries = thread.entries
    .map(
      (entry) =>
        `**${entry.author}**, ${entry.time.replace("T", " ").replace(/Z$/, "")}:\n${entry.text}\n\n`,
    )
    .join("");
  const components = thread.objectRefs.map((id) => `#${id}`).join(", ");
  return { title, body: `${entries}Bauteile: ${components}` };
}
