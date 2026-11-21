import { useEffect, useRef, useState } from "react";

import type {
  BackendClient,
  ErrorMessage,
  GithubAccount,
  GithubSignIn,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useLayoutContract, useOpenDialog } from "../layout/contract";
import { useAppWindow } from "../window/AppWindow";
import "./GithubAccount.css";

/**
 * The id of the dialog „Bei GitHub anmelden“ (#409) with the layout contract: it waits for the
 * sign-in in the browser (#419).
 */
export const GITHUB_SIGN_IN_DIALOG = "github-sign-in";

/** The core's message when GitHub no longer takes the token (HTTP 401, Story 7). */
export const ACCESS_EXPIRED = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.";

/** The core's message when there is no token at all (#410). */
export const NOT_SIGNED_IN = "Melde dich zuerst bei GitHub an.";

/** Who hears of a sign-in or sign-out (#410), see {@link useGithubAccount}. */
const accountListeners = new Set<() => void>();

/** Tells the listeners of {@link useGithubAccount} that the account changed. */
function announceGithubAccount(): void {
  accountListeners.forEach((listener) => listener());
}

/**
 * Calls `onChange` after every sign-in or sign-out (#420), so that a place that needed GitHub
 * shows its content anew; it does not call for the first state.
 */
export function useOnGithubAccountChange(onChange: () => void): void {
  const latest = useRef(onChange);
  latest.current = onChange;
  useEffect(() => {
    const changed = () => latest.current();
    accountListeners.add(changed);
    return () => void accountListeners.delete(changed);
  }, []);
}

/**
 * The account at GitHub (#410), loaded from the core and anew after every sign-in or
 * sign-out: `undefined` while it loads, `null` signed out or if it cannot be read (e.g. the
 * token expired).
 */
export function useGithubAccount(): GithubAccount | null | undefined {
  const backend = useBackend();
  const [account, setAccount] = useState<GithubAccount | null | undefined>(undefined);
  const [changes, setChanges] = useState(0);
  useEffect(() => {
    const changed = () => setChanges((count) => count + 1);
    accountListeners.add(changed);
    return () => void accountListeners.delete(changed);
  }, []);
  useEffect(() => {
    let current = true;
    void backend.githubAccount().then((answer) => {
      if (current) {
        setAccount(answer.status === "ok" ? answer.data : null);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, changes]);
  return account;
}

/** The button that starts the sign-in in the browser (#419), the same text everywhere. */
export const SIGN_IN_WITH_GITHUB = "Mit GitHub anmelden";

/** What the dialog says while the sign-in waits for the browser (#419). */
export const CONFIRM_IN_BROWSER = "Bestätige die Anmeldung im Browser.";

/**
 * A sign-in the core started, whose page of GitHub went to the browser; `refusal` is the
 * message if the browser did not open.
 */
export interface StartedSignIn {
  readonly signIn: GithubSignIn;
  readonly refusal: string | null;
  /** Whether it started in the dialog „Konten“, which the dialog then goes back to (#420). */
  readonly backToAccounts?: boolean;
}

/**
 * Starts the sign-in in the browser (#419): the core makes ready for the way back from GitHub
 * and gives GitHub's page, which goes to the browser. The core's message if it did not start.
 */
export async function startGithubSignIn(backend: BackendClient): Promise<Result<StartedSignIn, ErrorMessage>> {
  const answer = await backend.startGithubSignIn();
  if (answer.status === "error") {
    return answer;
  }
  const opened = await backend.openGithubPage(answer.data.url);
  return {
    status: "ok",
    data: { signIn: answer.data, refusal: opened.status === "ok" ? null : opened.error.message },
  };
}

/**
 * Registers the dialog „Bei GitHub anmelden“ as {@link GITHUB_SIGN_IN_DIALOG} while the calling
 * component is mounted; the function returned opens it for a sign-in that started and waits
 * for the browser. It takes the place of the dialog „Konten“; once the sign-in is over or
 * cancelled, `onDone` goes back.
 */
export function useGithubSignInDialog(onDone: () => void): (started: StartedSignIn) => void {
  const contract = useLayoutContract();
  return useDialogFor<StartedSignIn>({
    id: GITHUB_SIGN_IN_DIALOG,
    title: "Bei GitHub anmelden",
    component: (started) => (
      <GithubSignInWait
        started={started}
        onDone={() =>
          started?.backToAccounts === true ? onDone() : contract.closeDialog(GITHUB_SIGN_IN_DIALOG)
        }
      />
    ),
  });
}

/**
 * The function returned starts the sign-in (#419) and opens GitHub's page in the browser;
 * `onStarted` gets the sign-in that waits for it. It returns the core's message if the
 * sign-in did not start, `null` otherwise.
 */
export function useSignInStarter(onStarted: (started: StartedSignIn) => void): () => Promise<string | null> {
  const backend = useBackend();
  return async () => {
    const answer = await startGithubSignIn(backend);
    if (answer.status === "error") {
      return answer.error.message;
    }
    onStarted(answer.data);
    return null;
  };
}

/**
 * The sign-in outside *Konten* (#410, Story 7): the function returned starts it, opens
 * GitHub's page in the browser and the dialog ({@link GITHUB_SIGN_IN_DIALOG}) that waits for
 * it; it returns the core's message if the sign-in did not start, `null` otherwise.
 */
export function useStartGithubSignIn(): () => Promise<string | null> {
  return useSignInStarter(useOpenDialog<StartedSignIn>(GITHUB_SIGN_IN_DIALOG));
}

/**
 * {@link SIGN_IN_WITH_GITHUB} beside a `refusal` of the core in the panel *Git* or the tab
 * *Issues* when GitHub no longer takes the token ({@link ACCESS_EXPIRED}, Story 7) or there is
 * none ({@link NOT_SIGNED_IN}); for any other refusal nothing. A click goes to `onSignIn`, which starts the sign-in.
 */
export function SignInAgain({
  refusal,
  className,
  onSignIn,
}: {
  refusal: string | null;
  className: string;
  onSignIn: () => void;
}) {
  return refusal === ACCESS_EXPIRED || refusal === NOT_SIGNED_IN ? (
    <button type="button" className={`btn ${className}`} onClick={onSignIn}>
      {SIGN_IN_WITH_GITHUB}
    </button>
  ) : null;
}

/**
 * The group „GitHub“ in the dialog „Konten“ (#409): as whom the user is signed in at GitHub,
 * with „Abmelden“, which removes the token from the keychain; signed out,
 * {@link SIGN_IN_WITH_GITHUB}, which starts the sign-in, opens GitHub's page in the browser
 * (#419) and hands it to `onSignIn` for the dialog that waits for it. A message of the core
 * (the access expired, no connection, a build without the Client-ID) stands in the group.
 */
export function GithubAccountGroup({ onSignIn }: { onSignIn: (started: StartedSignIn) => void }) {
  const backend = useBackend();
  // `undefined` while the core is asked, `null` signed out.
  const [account, setAccount] = useState<GithubAccount | null | undefined>(undefined);
  const [refusal, setRefusal] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    void backend.githubAccount().then((answer) => {
      if (!current) {
        return;
      }
      if (answer.status === "ok") {
        setAccount(answer.data);
      } else {
        setAccount(null);
        setRefusal(answer.error.message);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  const startSignIn = useSignInStarter((started) => onSignIn({ ...started, backToAccounts: true }));

  async function signIn() {
    setRefusal(null);
    setRefusal(await startSignIn());
  }

  async function signOut() {
    setRefusal(null);
    const answer = await backend.signOutOfGithub();
    if (answer.status === "ok") {
      setAccount(null);
      announceGithubAccount();
    } else {
      setRefusal(answer.error.message);
    }
  }

  return (
    <fieldset className="parameter-group accounts-account">
      <legend>GitHub</legend>
      {account === undefined ? null : (
        <>
          <p className="accounts-key-state">
            {account === null
              ? "Nicht angemeldet"
              : `Angemeldet als ${account.login}${account.name === null ? "" : ` (${account.name})`}`}
          </p>
          <div className="accounts-buttons">
            {account === null ? (
              <button type="button" className="btn" onClick={() => void signIn()}>
                {SIGN_IN_WITH_GITHUB}
              </button>
            ) : (
              <button type="button" className="btn" onClick={() => void signOut()}>
                Abmelden
              </button>
            )}
          </div>
        </>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
    </fieldset>
  );
}

/**
 * The wait for the browser (#419), in the dialog „Bei GitHub anmelden“ and, in „Von GitHub
 * öffnen“ (#420), in the dialog itself:
 * {@link CONFIRM_IN_BROWSER}, „Browser erneut öffnen“ for a tab that was closed, and
 * „Abbrechen“. Meanwhile it asks the core after each interval whether the browser came back;
 * signed in, it brings the window to the front and goes back to „Konten“; refused or expired,
 * it shows why. Closed without „Abbrechen“, it only stops asking; a later confirmation then
 * keeps no token.
 */
export function GithubSignInWait({ started, onDone }: { started?: StartedSignIn; onDone: () => void }) {
  const backend = useBackend();
  const appWindow = useAppWindow();
  const [failure, setFailure] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(started?.refusal ?? null);
  // The latest `onDone`, so that a new one does not start the waiting anew.
  const done = useRef(onDone);
  done.current = onDone;
  const signIn = started?.signIn;

  useEffect(() => {
    if (signIn === undefined) {
      return;
    }
    let asking = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = async () => {
      const status = await backend.githubSignInStatus();
      if (!asking) {
        return;
      }
      if (status.state === "waiting") {
        timer = setTimeout(() => void ask(), status.interval * 1000);
      } else if (status.state === "signedIn") {
        appWindow.focus();
        announceGithubAccount();
        done.current();
      } else {
        setFailure(status.message);
      }
    };
    timer = setTimeout(() => void ask(), signIn.interval * 1000);
    return () => {
      asking = false;
      clearTimeout(timer);
    };
  }, [backend, appWindow, signIn]);

  async function openBrowser(page: string) {
    const answer = await backend.openGithubPage(page);
    setRefusal(answer.status === "ok" ? null : answer.error.message);
  }

  async function cancel() {
    await backend.cancelGithubSignIn();
    onDone();
  }

  if (signIn === undefined) {
    return null;
  }
  return (
    <div className="dialog-form github-sign-in" role="group" aria-label="Anmeldung bei GitHub">
      {failure === null ? (
        <p className="github-sign-in-state" role="status">
          {CONFIRM_IN_BROWSER}
        </p>
      ) : (
        <p className="dialog-refusal" role="alert">
          {failure}
        </p>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        {failure === null ? (
          <button type="button" className="btn" onClick={() => void openBrowser(signIn.url)}>
            Browser erneut öffnen
          </button>
        ) : null}
        <button
          type="button"
          className="btn"
          onClick={() => {
            if (failure === null) {
              void cancel();
            } else {
              onDone();
            }
          }}
        >
          Abbrechen
        </button>
      </div>
    </div>
  );
}
