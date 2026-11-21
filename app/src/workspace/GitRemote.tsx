import { useEffect, useId, useState, type FormEvent } from "react";

import type { GithubRepository, ProjectRemote } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SIGN_IN_WITH_GITHUB, useGithubAccount } from "./GithubAccount";

/**
 * The Remote of the project in the panel „Git“ (#405), under the branch button. Without one,
 * signed in at GitHub, the section „Mit GitHub verbinden“ (#410, see {@link GithubConnect});
 * signed out, „Mit GitHub anmelden“, which calls `onSignIn`. Below it, only in a debug build
 * (`debugBuild` of the core, for the tests and the end-to-end test), the section „Mit Remote
 * verbinden“: the field „Adresse“ (a GitHub address or the path of a bare repository) and
 * „Verbinden“, which hands the address to `onConnect`; it is disabled while the field is
 * empty or `busy`. The app users get, a release build, connects only with GitHub. With a Remote, its address, or the name of the repository as a link to its page
 * on GitHub (#410). `remote` is `undefined` while it loads, then nothing shows.
 */
export function GitRemote({
  remote,
  busy,
  projectName,
  onConnect,
  onConnectNew,
  onSignIn,
}: {
  remote: ProjectRemote | null | undefined;
  busy: boolean;
  projectName: string;
  onConnect: (address: string) => void;
  onConnectNew: (name: string, hidden: boolean) => void;
  onSignIn: () => void;
}) {
  const backend = useBackend();
  const account = useGithubAccount();
  const debugBuild = useDebugBuild();
  const [address, setAddress] = useState("");
  const fieldId = useId();
  const headId = useId();
  if (remote === undefined) {
    return null;
  }
  if (remote !== null) {
    const page = remote.page;
    return (
      <p className="git-remote">
        <span className="git-remote-label">Remote</span>
        {page === undefined || page === null ? (
          <span className="git-remote-address">{remote.address}</span>
        ) : (
          <a
            className="git-remote-address git-remote-link"
            href={page.url}
            title={`${page.url} im Browser öffnen`}
            onClick={(event) => {
              event.preventDefault();
              void backend.openGithubPage(page.url);
            }}
          >
            {page.name}
          </a>
        )}
      </p>
    );
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (address.trim() !== "" && !busy) {
      onConnect(address.trim());
    }
  }

  return (
    <>
      {account === undefined ? null : account === null ? (
        <div className="git-connect">
          <button type="button" className="git-connect-button" disabled={busy} onClick={onSignIn}>
            {SIGN_IN_WITH_GITHUB}
          </button>
        </div>
      ) : (
        <GithubConnect
          busy={busy}
          projectName={projectName}
          onConnect={onConnect}
          onConnectNew={onConnectNew}
        />
      )}
      {debugBuild ? (
        <section className="git-connect" aria-labelledby={headId}>
          <p id={headId} className="git-connect-head">
            Mit Remote verbinden
          </p>
          <form className="git-connect-form" onSubmit={submit}>
            <label className="git-connect-label" htmlFor={fieldId}>
              Adresse
            </label>
            <input
              id={fieldId}
              className="git-connect-field"
              type="text"
              placeholder="https://github.com/…"
              spellCheck={false}
              value={address}
              onChange={(event) => setAddress(event.target.value)}
            />
            <button
              type="submit"
              className="git-connect-button"
              disabled={address.trim() === "" || busy}
            >
              Verbinden
            </button>
          </form>
        </section>
      ) : null}
    </>
  );
}

/** Whether the app is a debug build (#405), asked once; `false` until the core answered. */
function useDebugBuild(): boolean {
  const backend = useBackend();
  const [debugBuild, setDebugBuild] = useState(false);
  useEffect(() => {
    let current = true;
    void backend.debugBuild().then((answer) => {
      if (current) {
        setDebugBuild(answer);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);
  return debugBuild;
}

/**
 * The section „Mit GitHub verbinden“ (#410): a new repository under the account, its field
 * „Name“ filled with `projectName` and „Privat“ ticked, created and connected with „Anlegen
 * und verbinden“ (`onConnectNew`); or one of the account's repositories from the list
 * „Repository“, connected with „Verbinden“ (`onConnect` with its address), which the core
 * refuses if it is not empty. The buttons are disabled while `busy`.
 */
function GithubConnect({
  busy,
  projectName,
  onConnect,
  onConnectNew,
}: {
  busy: boolean;
  projectName: string;
  onConnect: (address: string) => void;
  onConnectNew: (name: string, hidden: boolean) => void;
}) {
  const backend = useBackend();
  const [name, setName] = useState(projectName);
  const [hidden, setHidden] = useState(true);
  const [repositories, setRepositories] = useState<GithubRepository[]>([]);
  const [chosen, setChosen] = useState("");
  // Why the list could not be loaded (e.g. the token expired).
  const [refusal, setRefusal] = useState<string | null>(null);
  const headId = useId();
  const nameId = useId();
  const listId = useId();

  useEffect(() => {
    let current = true;
    void backend.githubRepositories().then((answer) => {
      if (!current) {
        return;
      }
      if (answer.status === "ok") {
        setRepositories(answer.data);
      } else {
        setRefusal(answer.error.message);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  function create(event: FormEvent) {
    event.preventDefault();
    if (name.trim() !== "" && !busy) {
      onConnectNew(name.trim(), hidden);
    }
  }

  function connectChosen(event: FormEvent) {
    event.preventDefault();
    if (chosen !== "" && !busy) {
      onConnect(chosen);
    }
  }

  return (
    <section className="git-connect" aria-labelledby={headId}>
      <p id={headId} className="git-connect-head">
        Mit GitHub verbinden
      </p>
      <form className="git-connect-form" onSubmit={create}>
        <label className="git-connect-label" htmlFor={nameId}>
          Name
        </label>
        <input
          id={nameId}
          className="git-connect-field"
          type="text"
          spellCheck={false}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <label className="git-connect-check">
          <input
            type="checkbox"
            checked={hidden}
            onChange={(event) => setHidden(event.target.checked)}
          />
          Privat
        </label>
        <button
          type="submit"
          className="git-connect-button"
          disabled={name.trim() === "" || busy}
        >
          Anlegen und verbinden
        </button>
      </form>
      <form className="git-connect-form" onSubmit={connectChosen}>
        <label className="git-connect-label" htmlFor={listId}>
          Repository
        </label>
        <select
          id={listId}
          className="git-connect-field"
          value={chosen}
          onChange={(event) => setChosen(event.target.value)}
        >
          <option value="">Leeres Repository wählen…</option>
          {repositories.map((repository) => (
            <option key={repository.address} value={repository.address}>
              {repository.name}
            </option>
          ))}
        </select>
        <button type="submit" className="git-connect-button" disabled={chosen === "" || busy}>
          Verbinden
        </button>
      </form>
      {refusal === null ? null : <p className="git-connect-refusal">{refusal}</p>}
    </section>
  );
}
