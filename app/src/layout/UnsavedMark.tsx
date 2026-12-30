import "./UnsavedMark.css";

/**
 * The sign „ungespeichert“ (#581) behind a name, the same in the tab and in the list of the
 * Navigator. Its text is part of the name for screen readers.
 */
export function UnsavedMark() {
  return (
    <span className="unsaved-mark" role="img" aria-label="ungespeichert" title="Ungespeichert">
      ●
    </span>
  );
}
