import { useId, useState, type FormEvent } from "react";

import type { ProjectRemote } from "../backend/BackendClient";

/**
 * The Remote of the project in the panel „Git“ (#405), under the branch button. Without one
 * the section „Mit Remote verbinden“: the field „Adresse“ (a GitHub address or the path of a
 * bare repository) and „Verbinden“, which hands the address to `onConnect`; it is disabled
 * while the field is empty or `busy`. With one, its address. `remote` is `undefined` while it
 * loads, then nothing shows.
 */
export function GitRemote({
  remote,
  busy,
  onConnect,
}: {
  remote: ProjectRemote | null | undefined;
  busy: boolean;
  onConnect: (address: string) => void;
}) {
  const [address, setAddress] = useState("");
  const fieldId = useId();
  const headId = useId();
  if (remote === undefined) {
    return null;
  }
  if (remote !== null) {
    return (
      <p className="git-remote">
        <span className="git-remote-label">Remote</span>
        <span className="git-remote-address">{remote.address}</span>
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
  );
}
