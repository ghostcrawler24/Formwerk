import { useEffect, useId, useState, type FormEvent } from "react";

import type { GithubRepository, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import {
  GithubSignInWait,
  SIGN_IN_WITH_GITHUB,
  useSignInStarter,
  useGithubAccount,
  type StartedSignIn,
} from "./GithubAccount";
import { LockableButton } from "./LockableButton";
import "./CloneDialog.css";

/** The id of the dialog „Von GitHub öffnen“ with the layout contract, and of its action. */
export const CLONE_DIALOG = "clone-project";

/**
 * Offers „Von GitHub öffnen…“ as an action of the menu „Projekt“ while the calling component
 * is mounted, and registers its dialog as {@link CLONE_DIALOG}, which hands the project it
 * cloned and opened to `onOpened`: the action opens it through `before`, which may ask first, as the
 * other project replaces the open one.
 */
export function useCloneAction(
  onOpened: (project: ProjectState) => void,
  before: (open: () => void) => void,
): void {
  const contract = useLayoutContract();
  useDialog({
    id: CLONE_DIALOG,
    title: "Von GitHub öffnen",
    component: (
      <CloneDialog onOpened={onOpened} onClose={() => contract.closeDialog(CLONE_DIALOG)} />
    ),
  });
  useAction({
    id: CLONE_DIALOG,
    changesProject: true,
    label: "Von GitHub öffnen…",
    menu: "project",
    title: "Ein Projekt von GitHub in einen neuen Ordner klonen und öffnen",
    run: () => before(() => contract.openDialog(CLONE_DIALOG)),
  });
}

/**
 * The dialog „Von GitHub öffnen“, registered as {@link CLONE_DIALOG}. Signed in at GitHub, it
 * lists the repositories of the account (#410) with a search field that filters them by name;
 * a click on one takes its address. Signed out, {@link SIGN_IN_WITH_GITHUB} stands there
 * instead (#420) and waits for the browser in place; signed in, the list follows. The field „Adresse“ of
 * the repository (a GitHub address or the path of a bare repository), „Ordner wählen…“ for the
 * new or empty folder the project is cloned into, and „Öffnen“, which is greyed out until
 * both are given. The core clones outside its lock, so the dialog says „Klonen läuft…“ (the
 * bar of the opening comes with every dialog, `ModalDialog`), and goes on to show the project; once it is
 * open, the dialog closes with `onClose` and the project goes to `onOpened`. When the core opens none (no connection, no Formwerk project in
 * the repository, a folder that is not empty), the dialog stays open and shows its message.
 * „Abbrechen“ closes it with `onClose`, Escape too. It is mounted only while it is open, so it
 * starts empty every time. The start screen shows it as well (Story 14, 15), without the shell.
 */
export function CloneDialog({
  onOpened,
  onClose,
}: {
  onOpened: (project: ProjectState) => void;
  onClose: () => void;
}) {
  const backend = useBackend();
  const [address, setAddress] = useState("");
  const [folder, setFolder] = useState<string | null>(null);
  // Why the core opened no project, until the next try.
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const addressId = useId();
  const folderId = useId();
  const account = useGithubAccount();
  // The sign-in that waits for the browser (#420), in place of the list.
  const [signingIn, setSigningIn] = useState<StartedSignIn | null>(null);

  const startSignIn = useSignInStarter(setSigningIn);

  async function signIn() {
    setRefusal(null);
    setRefusal(await startSignIn());
  }

  async function chooseFolder() {
    const chosen = await backend.pickFolder("Neuen oder leeren Ordner für das Projekt wählen");
    if (chosen !== null) {
      setFolder(chosen);
    }
  }

  async function confirm(event: FormEvent) {
    event.preventDefault();
    if (busy || folder === null || address.trim() === "") {
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.cloneProject(address.trim(), folder);
      if (result.status === "ok") {
        onClose();
        onOpened(result.data);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="dialog-form clone-form" onSubmit={(event) => void confirm(event)}>
      {account === undefined ? null : account === null ? (
        signingIn === null ? (
          <div className="dialog-buttons">
            <button type="button" className="btn" onClick={() => void signIn()}>
              {SIGN_IN_WITH_GITHUB}
            </button>
          </div>
        ) : (
          <GithubSignInWait started={signingIn} onDone={() => setSigningIn(null)} />
        )
      ) : (
        <RepositoryChoice chosen={address} onChoose={setAddress} />
      )}
      <div className="field">
        <label className="field-label" htmlFor={addressId}>
          Adresse
        </label>
        <input
          id={addressId}
          className="field-input"
          type="text"
          placeholder="https://github.com/…"
          spellCheck={false}
          value={address}
          onChange={(event) => setAddress(event.target.value)}
        />
      </div>
      <div className="field">
        <label className="field-label" htmlFor={folderId}>
          Zielordner
        </label>
        <div className="clone-folder">
          <input
            id={folderId}
            className="field-input"
            type="text"
            readOnly
            placeholder="Neuer oder leerer Ordner"
            value={folder ?? ""}
          />
          <button type="button" className="btn" disabled={busy} onClick={() => void chooseFolder()}>
            Ordner wählen…
          </button>
        </div>
      </div>
      {busy ? <p role="status">Klonen läuft…</p> : null}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="dialog-buttons">
        <LockableButton
          type="submit"
          className="btn primary"
          disabled={busy || folder === null || address.trim() === ""}
        >
          Öffnen
        </LockableButton>
        <button type="button" className="btn" onClick={onClose}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

/**
 * The repositories of the GitHub account (#410) in the dialog „Von GitHub öffnen“: the search
 * field „Repositorys durchsuchen“ and the list „Repositorys“ of the names that contain what
 * it holds, ignoring case; a click on one hands its address to `onChoose`, and the one at
 * `chosen` is pressed. A message of the core (token expired, no connection) stands instead.
 */
function RepositoryChoice({
  chosen,
  onChoose,
}: {
  chosen: string;
  onChoose: (address: string) => void;
}) {
  const backend = useBackend();
  const [repositories, setRepositories] = useState<GithubRepository[] | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [search, setSearch] = useState("");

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

  if (refusal !== null) {
    return <p className="dialog-refusal">{refusal}</p>;
  }
  const wanted = search.trim().toLowerCase();
  const shown = (repositories ?? []).filter((repository) =>
    repository.name.toLowerCase().includes(wanted),
  );
  return (
    <div className="clone-repositories">
      <input
        className="field-input"
        type="search"
        aria-label="Repositorys durchsuchen"
        placeholder="Repositorys durchsuchen"
        spellCheck={false}
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      <ul className="clone-repository-list" aria-label="Repositorys">
        {shown.map((repository) => (
          <li key={repository.address}>
            <button
              type="button"
              className="clone-repository"
              aria-pressed={repository.address === chosen}
              title={repository.private ? "Privat" : "Öffentlich"}
              onClick={() => onChoose(repository.address)}
            >
              {repository.name}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
