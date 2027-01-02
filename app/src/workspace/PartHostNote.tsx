import type { PartHost } from "./PartSettings";
import "./PartHostNote.css";

/**
 * Where the promoted detail in the settings dialog belongs (#648), above its fields: its window or
 * door `host` with „Host auswählen“, which calls `onSelect` (without it, only the ID), and the
 * type of the host, from which it has the values marked „aus dem Typ“.
 */
export function PartHostNote({ host, onSelect }: { host: PartHost; onSelect?: () => void }) {
  return (
    <div className="part-host" role="group" aria-label={`Host ${host.id}`}>
      <span>Host: {host.id}</span>
      {onSelect === undefined ? null : (
        <button type="button" className="btn" onClick={onSelect}>
          Host auswählen
        </button>
      )}
      {host.type === null ? null : <span>Typ: {host.type}</span>}
    </div>
  );
}
