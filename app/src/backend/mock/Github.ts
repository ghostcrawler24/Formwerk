/**
 * The GitHub account of the mock (#409): signing in in the browser (#419), whose way back a
 * test gives in order, the account, signing out and the pages opened in the browser,
 * the repositories of the account (#410): listing them, creating one and the page of a
 * repository on GitHub, and the issues of the repositories with their comments (#411), cut
 * into text and references as the core does, and the issues of a component (#413), with the
 * messages of the core word for word (`github.rs` and `issues.rs` in the orchestrator,
 * `HostError` in `remote-host`).
 */

import type {
  ComponentIssue,
  ErrorMessage,
  GithubAccount,
  GithubRepository,
  GithubSignIn,
  GithubSignInStatus,
  RemotePage,
  GithubIssue,
  GithubIssueComment,
  IssueTextPart,
  Result,
} from "../BackendClient";
import { idForm } from "./Ids";

/** The core's message without a host, as in a build without the Client-ID. */
export const GITHUB_NOT_SET_UP =
  "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet.";

/** The core's message when the user refused the sign-in on GitHub. */
export const SIGN_IN_DENIED = "Die Anmeldung wurde auf GitHub abgelehnt.";

/** The core's message when the browser did not come back in time. */
export const SIGN_IN_EXPIRED = "Die Anmeldung im Browser ist abgelaufen. Versuche es neu.";

/** The core's message when the sign-in was cancelled while GitHub was asked. */
export const SIGN_IN_CANCELLED = "Die Anmeldung wurde abgebrochen.";

/** The core's message for asking about a sign-in when none runs. */
export const NO_SIGN_IN = "Es läuft keine Anmeldung bei GitHub.";

/** The core's message for a token GitHub no longer takes (HTTP 401). */
export const ACCESS_EXPIRED = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.";

/** The core's message for the repositories or issues of the account while signed out (#410). */
export const NOT_SIGNED_IN = "Melde dich zuerst bei GitHub an.";

/** The core's message for a new repository whose name the account has already (#410). */
export function nameTaken(name: string): string {
  return `Ein Repository „${name}“ gibt es unter deinem Konto schon. Wähle einen anderen Namen.`;
}
/** The core's message for issues of a project whose Remote is not on GitHub. */
export const NO_GITHUB_REPOSITORY = "Das Projekt ist mit keinem Repository auf GitHub verbunden.";

/** The core's message for a repository GitHub does not know (HTTP 404). */
export const NOT_FOUND = "GitHub kennt das Gesuchte nicht.";

/** Whether the browser came back, at one poll of a sign-in. */
export type MockSignInAnswer = "pending" | "confirmed" | "denied" | "expired";

/** GitHub's page the sign-in of the mock opens in the browser. */
export const GITHUB_SIGN_IN_PAGE =
  "https://github.com/login/oauth/authorize?client_id=formwerk-mock&state=mock";

/** What the GitHub account of the mock starts with. */
export interface MockGithubState {
  /** The account a sign-in ends with; left out, `octocat` („The Octocat“). */
  account?: GithubAccount;
  /** Whether a token lies in the keychain at the start. */
  signedIn?: boolean;
  /** Whether GitHub no longer takes that token (expired or withdrawn). */
  tokenExpired?: boolean;
  /** Whether the browser came back, at the polls of a sign-in, in order; after them it waits. */
  answers?: MockSignInAnswer[];
  /** Seconds between two polls; left out, 1 as in the core. Tests take 0. */
  interval?: number;
  /**
   * The repositories of the account (#410) by name with the owner, e.g. `erika/musterhaus`,
   * at `https://github.com/<name>.git`; whether one is empty is up to the Remotes of the mock.
   */
  repositories?: { name: string; private: boolean }[];
  /** The issues of the repositories by their address (#411), newest first. */
  issues?: Record<string, MockGithubIssue[]>;
}

/** An issue of a repository on GitHub in the mock (#411). */
export interface MockGithubIssue {
  readonly number: number;
  readonly title: string;
  /** Left out, empty. */
  readonly body?: string;
  /** Left out, open. */
  readonly open?: boolean;
  /** Left out, `octocat`. */
  readonly author?: string;
  readonly labels?: readonly string[];
  readonly comments?: readonly { readonly author: string; readonly body: string }[];
}

/**
 * The GitHub account of the mock. Without a state there is no host, as in a build without
 * the Client-ID: the sign-in is not set up and nobody is signed in.
 */
export class MockGithub {
  readonly #state: MockGithubState | undefined;
  readonly #answers: MockSignInAnswer[];
  #signedIn: boolean;
  #tokenExpired: boolean;
  /** The sign-in that runs with its interval; `null` without one. */
  #signIn: { interval: number } | null = null;
  /** The pages opened in the browser, for tests. */
  readonly openedPages: string[] = [];
  /** The repositories of the account (#410), those created last. */
  readonly #repositories: GithubRepository[];
  /** The issues by the address of their repository, as GitHub has them. */
  readonly #issues: Map<string, MockGithubIssue[]>;
  /** The issues read last, with the numbers of those whose comments were read since. */
  #known: { address: string; issues: MockGithubIssue[]; comments: Set<number> } | null = null;

  constructor(state: MockGithubState | undefined) {
    this.#state = state;
    this.#repositories = (state?.repositories ?? []).map(({ name, private: hidden }) =>
      githubRepository(name, hidden),
    );
    this.#answers = [...(state?.answers ?? [])];
    this.#signedIn = state?.signedIn ?? false;
    this.#tokenExpired = state?.tokenExpired ?? false;
    this.#issues = new Map(
      Object.entries(state?.issues ?? {}).map(([address, issues]) => [address, [...issues]]),
    );
  }

  account(): Result<GithubAccount | null, ErrorMessage> {
    if (this.#state === undefined || !this.#signedIn) {
      return { status: "ok", data: null };
    }
    if (this.#tokenExpired) {
      return { status: "error", error: { message: ACCESS_EXPIRED } };
    }
    return { status: "ok", data: this.#account() };
  }

  startSignIn(): Result<GithubSignIn, ErrorMessage> {
    if (this.#state === undefined) {
      return { status: "error", error: { message: GITHUB_NOT_SET_UP } };
    }
    const interval = this.#state.interval ?? 1;
    this.#signIn = { interval };
    return { status: "ok", data: { url: GITHUB_SIGN_IN_PAGE, interval } };
  }

  signInStatus(): GithubSignInStatus {
    const signIn = this.#signIn;
    if (signIn === null) {
      return { state: "failed", message: NO_SIGN_IN };
    }
    const answer = this.#answers.shift() ?? "pending";
    switch (answer) {
      case "pending":
        return { state: "waiting", interval: signIn.interval };
      case "denied":
        this.#signIn = null;
        return { state: "failed", message: SIGN_IN_DENIED };
      case "expired":
        this.#signIn = null;
        return { state: "failed", message: SIGN_IN_EXPIRED };
      case "confirmed":
        this.#signIn = null;
        this.#signedIn = true;
        this.#tokenExpired = false;
        return { state: "signedIn", account: this.#account() };
    }
  }

  cancelSignIn(): void {
    this.#signIn = null;
  }

  signOut(): Result<null, ErrorMessage> {
    this.#signIn = null;
    this.#signedIn = false;
    return { status: "ok", data: null };
  }

  /** Opens `address` in the browser, as the app does: only a page of GitHub. */
  openPage(address: string): Result<null, ErrorMessage> {
    if (!address.startsWith("https://github.com/") || /\s/.test(address)) {
      return { status: "error", error: { message: `„${address}“ ist keine Seite von GitHub.` } };
    }
    this.openedPages.push(address);
    return { status: "ok", data: null };
  }

  /** The repositories of the account (#410); the core's message while signed out. */
  repositories(): Result<GithubRepository[], ErrorMessage> {
    const refusal = this.#signedOut();
    return refusal === null
      ? { status: "ok", data: this.#repositories.map((repository) => ({ ...repository })) }
      : { status: "error", error: { message: refusal } };
  }

  /** Creates the empty repository `name` under the account (#410), private if `hidden`. */
  createRepository(name: string, hidden: boolean): Result<GithubRepository, ErrorMessage> {
    const refusal = this.#signedOut();
    if (refusal !== null) {
      return { status: "error", error: { message: refusal } };
    }
    const fullName = `${this.#account().login}/${name.trim()}`;
    if (this.#repositories.some((repository) => repository.name === fullName)) {
      return { status: "error", error: { message: nameTaken(name.trim()) } };
    }
    const repository = githubRepository(fullName, hidden);
    this.#repositories.push(repository);
    return { status: "ok", data: { ...repository } };
  }

  /**
   * The page of the repository at `address` on GitHub (#410), as the adapter names it;
   * without a host, none.
   */
  page(address: string): RemotePage | undefined {
    const name = /^https:\/\/github\.com\/([^/\s]+\/[^/\s]+?)(?:\.git)?\/?$/.exec(address)?.[1];
    return this.#state === undefined || name === undefined
      ? undefined
      : { name, url: `https://github.com/${name}` };
  }

  /** Why the account cannot be asked now; `null` signed in with a token GitHub takes. */
  #signedOut(): string | null {
    if (this.#state === undefined) {
      return GITHUB_NOT_SET_UP;
    }
    if (!this.#signedIn) {
      return NOT_SIGNED_IN;
    }
    return this.#tokenExpired ? ACCESS_EXPIRED : null;
  }

  /**
   * Whether the Remote at `address` lies on GitHub, as the core asks the host: only with a
   * host, and only an address of GitHub.
   */
  onGithub(address: string | null): boolean {
    return this.#state !== undefined && address !== null && address.startsWith("https://github.com/");
  }

  /**
   * *Neu laden* (#411): the issues of the repository at `address`, cut against the components
   * `ids` of the model, kept as the ones read last without their comments.
   */
  issues(address: string | null, ids: ReadonlySet<string>): Result<GithubIssue[], ErrorMessage> {
    const refusal = this.#issueRefusal(address);
    if (refusal !== null) {
      return { status: "error", error: { message: refusal } };
    }
    const issues = this.#issues.get(address ?? "");
    if (address === null || issues === undefined) {
      return { status: "error", error: { message: NOT_FOUND } };
    }
    this.#known = { address, issues: [...issues], comments: new Set() };
    return { status: "ok", data: this.knownIssues(address, ids) };
  }

  /** The issues read last of the repository at `address`, cut anew against `ids`. */
  knownIssues(address: string | null, ids: ReadonlySet<string>): GithubIssue[] {
    const known = this.#known;
    if (known === null || known.address !== address) {
      return [];
    }
    return known.issues.map((issue) => ({
      number: issue.number,
      title: issueTextParts(issue.title, ids),
      body: issueTextParts(issue.body ?? "", ids),
      open: issue.open ?? true,
      author: issue.author ?? "octocat",
      labels: [...(issue.labels ?? [])],
      url: `${known.address.replace(/\.git$/, "")}/issues/${issue.number}`,
      comments: known.comments.has(issue.number) ? commentsOf(issue, ids) : null,
    }));
  }

  /**
   * The issue `number` of the issues read last of the repository at `address`, for a Comment
   * Thread linked to it (#414): its address and title; `null` if the list does not have it.
   */
  knownIssue(address: string | null, number: number): { url: string; title: string } | null {
    const known = this.#known;
    const issue =
      known !== null && known.address === address
        ? known.issues.find((other) => other.number === number)
        : undefined;
    return known === null || issue === undefined
      ? null
      : { url: `${known.address.replace(/\.git$/, "")}/issues/${number}`, title: issue.title };
  }

  /** The comments of the issue `number` of the repository at `address`, kept with it. */
  issueComments(
    address: string | null,
    number: number,
    ids: ReadonlySet<string>,
  ): Result<GithubIssueComment[], ErrorMessage> {
    const refusal = this.#issueRefusal(address);
    if (refusal !== null) {
      return { status: "error", error: { message: refusal } };
    }
    const issues = this.#issues.get(address ?? "");
    if (issues === undefined) {
      return { status: "error", error: { message: NOT_FOUND } };
    }
    const issue = issues.find((other) => other.number === number);
    if (this.#known !== null && this.#known.address === address) {
      this.#known.comments.add(number);
    }
    return { status: "ok", data: issue === undefined ? [] : commentsOf(issue, ids) };
  }

  /**
   * *Anlegen* (#412): opens an issue with `title` and `body` in the repository at `address`
   * as the account, with the number after the highest, and reads the list anew (without
   * comments), as the core does. An empty title is refused.
   */
  createIssue(
    address: string | null,
    title: string,
    body: string,
    ids: ReadonlySet<string>,
  ): Result<GithubIssue, ErrorMessage> {
    const refusal = this.#issueRefusal(address);
    if (refusal !== null) {
      return { status: "error", error: { message: refusal } };
    }
    if (title.trim() === "") {
      return { status: "error", error: { message: "Gib dem Issue einen Titel." } };
    }
    const issues = this.#issues.get(address ?? "");
    if (address === null || issues === undefined) {
      return { status: "error", error: { message: NOT_FOUND } };
    }
    const number = Math.max(0, ...issues.map((other) => other.number)) + 1;
    const created: MockGithubIssue = {
      number,
      title: title.trim(),
      body,
      author: this.#account().login,
    };
    this.openIssue(address, created);
    this.#known = { address, issues: [...(this.#issues.get(address) ?? [])], comments: new Set() };
    const [issue] = this.knownIssues(address, ids);
    return { status: "ok", data: { ...issue, comments: null } };
  }

  /**
   * The issues read last of the repository at `address` whose title, text or comments read so
   * far mention the component `id` of `ids`, open ones first (#413). The mock knows neither a
   * renumbering of M8 nor the Main IDs of a merge (#458): only references under the ID of today
   * count.
   */
  componentIssues(address: string | null, ids: ReadonlySet<string>, id: string): ComponentIssue[] {
    const known = this.#known;
    if (known === null || known.address !== address || !ids.has(id)) {
      return [];
    }
    const mentions = (text: string) =>
      issueTextParts(text, ids).some((part) => part.kind === "component" && part.current === id);
    const issues = known.issues
      .filter(
        (issue) =>
          mentions(issue.title) ||
          mentions(issue.body ?? "") ||
          (known.comments.has(issue.number) &&
            (issue.comments ?? []).some((comment) => mentions(comment.body))),
      )
      .map((issue) => ({ number: issue.number, title: issue.title, open: issue.open ?? true }));
    return [...issues.filter(({ open }) => open), ...issues.filter(({ open }) => !open)];
  }

  /**
   * Why Push, Fetch, Pull, cloning or connecting cannot go to the Remote at `address`: on
   * GitHub, signed in with a token GitHub no longer takes (HTTP 401, Story 7); `null` else.
   */
  remoteRefusal(address: string | null): string | null {
    return this.onGithub(address) && this.#signedIn && this.#tokenExpired ? ACCESS_EXPIRED : null;
  }

  /** For tests (Story 7): GitHub no longer takes the token of the account, e.g. withdrawn. */
  expireToken(): void {
    this.#tokenExpired = true;
  }

  /** For tests: someone opens `issue` in the repository at `address` on GitHub. */
  openIssue(address: string, issue: MockGithubIssue): void {
    this.#issues.set(address, [issue, ...(this.#issues.get(address) ?? [])]);
  }

  /** Why the issues of the repository at `address` cannot be read; `null` if they can. */
  #issueRefusal(address: string | null): string | null {
    if (!this.onGithub(address)) {
      return NO_GITHUB_REPOSITORY;
    }
    if (!this.#signedIn) {
      return NOT_SIGNED_IN;
    }
    return this.#tokenExpired ? ACCESS_EXPIRED : null;
  }

  #account(): GithubAccount {
    return { ...(this.#state?.account ?? { login: "octocat", name: "The Octocat" }) };
  }
}

/** The repository `name` (with the owner) on GitHub. */
function githubRepository(name: string, hidden: boolean): GithubRepository {
  return {
    name,
    address: `https://github.com/${name}.git`,
    page: `https://github.com/${name}`,
    private: hidden,
  };
}

function commentsOf(issue: MockGithubIssue, ids: ReadonlySet<string>): GithubIssueComment[] {
  return (issue.comments ?? []).map((comment) => ({
    author: comment.author,
    body: issueTextParts(comment.body, ids),
  }));
}

/** The prefixes of the IDs of the Component Kinds, as `ComponentModule::id_prefix` gives them. */
const COMPONENT_PREFIXES = [
  "wall",
  "slab",
  "window",
  "door",
  "freeform",
  "generic",
  "part",
  "stair",
];

/**
 * A `#` that no letter or digit precedes and an ID (letters, digits, `-`, `_` and the `~` of a
 * Branch ID, #456, beginning with a letter or digit), as the core reads it (`issues.rs`); a `-`
 * or `~` at its end is no part of it.
 */
const REFERENCE = /(?<![\p{L}\p{N}])#([\p{L}\p{N}][\p{L}\p{N}_~-]*)/gu;

/**
 * `text` cut into plain text and references like the core (`issues.rs`): `#12` is an issue,
 * `#wall-001` a component, in the model (`ids`) or not („nicht im Modell“), any other `#…`
 * plain text.
 */
export function issueTextParts(text: string, ids: ReadonlySet<string>): IssueTextPart[] {
  const parts: IssueTextPart[] = [];
  let at = 0;
  for (const match of text.matchAll(REFERENCE)) {
    const id = match[1].replace(/[-~]+$/, "");
    const reference = issueReference(id, ids);
    if (reference === null) {
      continue;
    }
    if (match.index > at) {
      parts.push({ kind: "text", text: text.slice(at, match.index) });
    }
    parts.push(reference);
    at = match.index + 1 + id.length;
  }
  if (at < text.length) {
    parts.push({ kind: "text", text: text.slice(at) });
  }
  return parts;
}

/** The reference `#id`: an issue, a component or one of the form of a component; else `null`. */
function issueReference(id: string, ids: ReadonlySet<string>): IssueTextPart | null {
  if (/^[0-9]+$/.test(id)) {
    const number = Number(id);
    return number <= 0xffffffff ? { kind: "issue", number } : null;
  }
  const current = ids instanceof AliasedIds ? ids.resolve(id) : ids.has(id) ? id : null;
  // A Main ID like `wall-001` or a Branch ID like `wall~DV-7f3k9q` (#456).
  const form = idForm(id);
  const componentLike = form !== null && COMPONENT_PREFIXES.includes(form.prefix);
  return current !== null || componentLike ? { kind: "component", id, current } : null;
}

/**
 * The IDs of the components of the model, which also know the ID an entity has under another
 * one (#461): a Branch ID in a text names the entity under the ID its records have, which is its
 * Main ID, and in a branch not updated yet the Main ID the Branch ID.
 */
export class AliasedIds extends Set<string> {
  readonly #aliases: readonly { earlier: string; current: string; pending: boolean }[];

  constructor(
    ids: Iterable<string>,
    aliases: readonly { earlier: string; current: string; pending: boolean }[],
  ) {
    super(ids);
    this.#aliases = aliases;
  }

  /** The ID the records of the model have for `id`, written in either form; `null` if none. */
  resolve(id: string): string | null {
    if (this.has(id)) {
      return id;
    }
    const alias = this.#aliases.find(({ earlier, current }) => earlier === id || current === id);
    const record = alias === undefined ? null : alias.pending ? alias.earlier : alias.current;
    return record !== null && this.has(record) ? record : null;
  }
}
