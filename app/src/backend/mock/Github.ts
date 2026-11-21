/**
 * The GitHub account of the mock (#409): signing in with the Device Flow, whose answers of
 * GitHub a test gives in order, the account, signing out and the pages opened in the browser,
 * with the messages of the core word for word (`github.rs` in the orchestrator, `HostError`
 * in `remote-host`). The repositories of the account (#410): listing them, creating one and
 * the page of a repository on GitHub.
 */

import type {
  ErrorMessage,
  GithubAccount,
  GithubRepository,
  GithubSignIn,
  GithubSignInStatus,
  RemotePage,
  Result,
} from "../BackendClient";

/** The core's message without a host, as in a build without the Client-ID. */
export const GITHUB_NOT_SET_UP =
  "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet.";

/** The core's message when the user refused the sign-in on GitHub. */
export const SIGN_IN_DENIED = "Die Anmeldung wurde auf GitHub abgelehnt.";

/** The core's message when the code expired before the confirmation. */
export const SIGN_IN_EXPIRED = "Der Code ist abgelaufen. Melde dich neu an.";

/** The core's message when the sign-in was cancelled while GitHub was asked. */
export const SIGN_IN_CANCELLED = "Die Anmeldung wurde abgebrochen.";

/** The core's message for asking about a sign-in when none runs. */
export const NO_SIGN_IN = "Es läuft keine Anmeldung bei GitHub.";

/** The core's message for a token GitHub no longer takes (HTTP 401). */
export const ACCESS_EXPIRED = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.";

/** The core's message for the repositories of the account while signed out (#410). */
export const NOT_SIGNED_IN = "Melde dich zuerst bei GitHub an.";

/** The core's message for a new repository whose name the account has already (#410). */
export function nameTaken(name: string): string {
  return `Ein Repository „${name}“ gibt es unter deinem Konto schon. Wähle einen anderen Namen.`;
}

/** How many seconds `slow_down` adds without an interval of GitHub, as in the core. */
const SLOW_DOWN = 5;

/** GitHub's answer to one poll of a sign-in. */
export type MockSignInAnswer = "pending" | "slowDown" | "confirmed" | "denied" | "expired";

/** What the GitHub account of the mock starts with. */
export interface MockGithubState {
  /** The account a sign-in ends with; left out, `octocat` („The Octocat“). */
  account?: GithubAccount;
  /** Whether a token lies in the keychain at the start. */
  signedIn?: boolean;
  /** Whether GitHub no longer takes that token (expired or withdrawn). */
  tokenExpired?: boolean;
  /** GitHub's answers to the polls of a sign-in, in order; after them it waits. */
  answers?: MockSignInAnswer[];
  /** Seconds between two polls GitHub asks for; left out, 5. Tests take 0. */
  interval?: number;
  /**
   * The repositories of the account (#410) by name with the owner, e.g. `erika/musterhaus`,
   * at `https://github.com/<name>.git`; whether one is empty is up to the Remotes of the mock.
   */
  repositories?: { name: string; private: boolean }[];
}

/** The code GitHub hands out in the mock. */
const USER_CODE = "WDJB-MJHT";

/** GitHub's page to type the code in. */
const VERIFICATION_URI = "https://github.com/login/device";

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

  constructor(state: MockGithubState | undefined) {
    this.#state = state;
    this.#repositories = (state?.repositories ?? []).map(({ name, private: hidden }) =>
      githubRepository(name, hidden),
    );
    this.#answers = [...(state?.answers ?? [])];
    this.#signedIn = state?.signedIn ?? false;
    this.#tokenExpired = state?.tokenExpired ?? false;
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
    const interval = this.#state.interval ?? 5;
    this.#signIn = { interval };
    return {
      status: "ok",
      data: { userCode: USER_CODE, verificationUri: VERIFICATION_URI, expiresIn: 900, interval },
    };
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
      case "slowDown":
        signIn.interval += SLOW_DOWN;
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
