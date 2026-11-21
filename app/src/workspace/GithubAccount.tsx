import { useEffect, useRef, useState } from "react";

import type { GithubAccount, GithubSignIn } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useDialogFor, useOpenDialog } from "../layout/contract";
import "./GithubAccount.css";

/** The id of the dialog „Bei GitHub anmelden“ (#409) with the layout contract. */
export const GITHUB_SIGN_IN_DIALOG = "github-sign-in";

/** The core's message when GitHub no longer takes the token (HTTP 401, Story 7). */
export const ACCESS_EXPIRED = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.";

/** Who hears of a sign-in or sign-out (#410), see {@link useGithubAccount}. */
const accountListeners = new Set<() => void>();

/** Tells the listeners of {@link useGithubAccount} that the account changed. */
function announceGithubAccount(): void {
  accountListeners.forEach((listener) => listener());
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

/**
 * Registers the dialog „Bei GitHub anmelden“ as {@link GITHUB_SIGN_IN_DIALOG} while the calling
 * component is mounted; the function returned opens it for a sign-in the core started. It
 * takes the place of the dialog „Konten“; once the sign-in is over or cancelled, `onDone`
 * goes back.
 */
export function useGithubSignInDialog(onDone: () => void): (signIn: GithubSignIn) => void {
  return useDialogFor<GithubSignIn>({
    id: GITHUB_SIGN_IN_DIALOG,
    title: "Bei GitHub anmelden",
    component: (signIn) => <GithubSignInDialog signIn={signIn} onDone={onDone} />,
  });
}

/**
 * „Bei GitHub anmelden“ outside *Konten* (#410, Story 7): the function returned asks the core
 * to start the sign-in and opens its dialog ({@link GITHUB_SIGN_IN_DIALOG}) with the code;
 * it returns the core's message if the sign-in did not start, `null` otherwise.
 */
export function useStartGithubSignIn(): () => Promise<string | null> {
  const backend = useBackend();
  const openSignIn = useOpenDialog<GithubSignIn>(GITHUB_SIGN_IN_DIALOG);
  return async () => {
    const answer = await backend.startGithubSignIn();
    if (answer.status === "error") {
      return answer.error.message;
    }
    openSignIn(answer.data);
    return null;
  };
}

/**
 * „Bei GitHub anmelden“ beside a `refusal` of the core in the panel *Git* or the tab *Issues*
 * when GitHub no longer takes the token ({@link ACCESS_EXPIRED}, Story 7); for any other
 * refusal nothing. A click goes to `onSignIn`, which starts the sign-in.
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
  return refusal === ACCESS_EXPIRED ? (
    <button type="button" className={`btn ${className}`} onClick={onSignIn}>
      Bei GitHub anmelden
    </button>
  ) : null;
}

/**
 * The group „GitHub“ in the dialog „Konten“ (#409): as whom the user is signed in at GitHub,
 * with „Abmelden“, which removes the token from the keychain; signed out, „Anmelden“, which
 * asks the core to start the sign-in and opens the dialog of the Device Flow with
 * `onSignIn`. A message of the core (the access expired, no connection, a build without the
 * Client-ID) stands in the group.
 */
export function GithubAccountGroup({ onSignIn }: { onSignIn: (signIn: GithubSignIn) => void }) {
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

  async function signIn() {
    setRefusal(null);
    const answer = await backend.startGithubSignIn();
    if (answer.status === "ok") {
      onSignIn(answer.data);
    } else {
      setRefusal(answer.error.message);
    }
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
                Anmelden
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
 * The dialog of the Device Flow (#409): the code large, „Code kopieren und GitHub öffnen“,
 * which copies it and opens GitHub's page in the browser, and „Abbrechen“. Meanwhile it asks
 * the core after each interval GitHub gives (longer after `slow_down`) whether the user has
 * confirmed; once confirmed it goes back to „Konten“, refused or expired it shows why.
 * Closed without „Abbrechen“, it only stops asking; a later confirmation then keeps no token.
 */
function GithubSignInDialog({ signIn, onDone }: { signIn?: GithubSignIn; onDone: () => void }) {
  const backend = useBackend();
  const [failure, setFailure] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  // The latest `onDone`, so that a new one does not start the waiting anew.
  const done = useRef(onDone);
  done.current = onDone;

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
  }, [backend, signIn]);

  async function openGithub() {
    if (signIn === undefined) {
      return;
    }
    try {
      await navigator.clipboard?.writeText(signIn.userCode);
    } catch {
      // Without the clipboard the code still stands in the dialog.
    }
    const answer = await backend.openGithubPage(signIn.verificationUri);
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
    <div className="dialog-form github-sign-in">
      <p>Gib auf GitHub diesen Code ein:</p>
      <p className="github-sign-in-code">{signIn.userCode}</p>
      {failure === null ? (
        <p className="github-sign-in-state" role="status">
          Warte auf die Bestätigung auf GitHub…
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
        <button type="button" className="btn" onClick={() => void openGithub()}>
          Code kopieren und GitHub öffnen
        </button>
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
