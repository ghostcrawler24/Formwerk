/**
 * The Remote of the mock (#405): a repository by its address, which projects connect with,
 * push to and fetch from, and the messages of the core, word for word (`VersionControlError`
 * in `version-control`). Which commits a project knows, its Upstreams and remote-tracking
 * branches live in {@link MockProject}.
 */

import type { HistoryCommit } from "../BackendClient";

/** The core's message for Push or Fetch without a Remote. */
export const NO_REMOTE = "Das Projekt ist mit keinem Remote verbunden.";

/** The core's message when the Remote cannot be reached. */
export const REMOTE_UNREACHABLE = "Keine Verbindung zu GitHub";

/** The core's message when the Remote has commits the branch does not have. */
export const PUSH_NOT_FAST_FORWARD = "Auf GitHub gibt es neuere Commits. Erst Pull, dann Push.";

/** The core's message for connecting with a repository that has branches. */
export const REMOTE_NOT_EMPTY =
  "Das Repository ist nicht leer. Wähle ein leeres oder lege ein neues an.";

/** The core's message for Pull of a branch without an Upstream (#406). */
export function noUpstream(branch: string): string {
  return `Den Branch „${branch}“ gibt es auf GitHub noch nicht: Erst Push, dann Pull.`;
}

/** The core's message when Working Changes block a Pull (#406). */
export const PULL_BLOCKED =
  "Ein Pull braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";

/** The name of the Remote, as in the core. */
export const REMOTE_NAME = "origin";

/**
 * A repository of the mock that projects connect with: its branches, each with the ID of its
 * last commit, and every commit it holds (`C`, a Model Commit of the mock) with its entry of
 * the history, without the names of branches.
 */
export interface MockRemote<C> {
  readonly branches: Map<string, string>;
  readonly commits: Map<string, { readonly commit: C; readonly entry: HistoryCommit }>;
}

/** A new empty repository, as GitHub makes one. */
export function emptyRemote<C>(): MockRemote<C> {
  return { branches: new Map(), commits: new Map() };
}
