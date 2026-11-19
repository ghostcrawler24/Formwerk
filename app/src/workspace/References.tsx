import { isKnownReference, selectableId, splitReferences, type Reference } from "./AiReferences";
import type { ReferenceIndex } from "./AiReferences";
import type { SelectionTarget } from "./SelectionTarget";
import "./References.css";

/** The tooltip of a reference the project does not know. */
export const UNKNOWN_REFERENCE = "Unbekannte Referenz";

/** `references` without a repeated one (the same text), in the order they stand. */
export function uniqueReferences(references: readonly Reference[]): Reference[] {
  return references.filter(
    (reference, position) =>
      references.findIndex((other) => other.text === reference.text) === position,
  );
}

/** The classes of a reference in the text: `ai-ref`, and `ai-ref-unknown` if unknown. */
export function referenceClass(reference: Reference, index: ReferenceIndex): string {
  return isKnownReference(reference, index) ? "ai-ref" : "ai-ref ai-ref-unknown";
}

/**
 * `text` with its references (`#wall-001`, #228): a component (or a parameter of one) is a
 * button that selects it in the view shown, a Storey a plain mark, and one the project does
 * not know a red mark without effect. Shared by the chat with the AI, the Comment Threads
 * (#387) and the Notizblock (#396); the references are those of the open project, see
 * `useReferenceIndex`.
 */
export function ReferenceText({
  text,
  index,
  target,
}: {
  text: string;
  index: ReferenceIndex;
  target: SelectionTarget | null;
}) {
  return splitReferences(text).map((piece, position) => {
    if (piece.kind === "text") {
      return piece.text;
    }
    const reference = piece.reference;
    const id = isKnownReference(reference, index) ? selectableId(reference, index) : null;
    if (id === null) {
      return (
        <span
          key={position}
          className={referenceClass(reference, index)}
          title={isKnownReference(reference, index) ? undefined : UNKNOWN_REFERENCE}
        >
          {reference.text}
        </span>
      );
    }
    return (
      <button
        key={position}
        type="button"
        className="ai-ref ai-ref-link"
        title="Im Modell auswählen"
        onClick={() => target?.select([id], "replace")}
      >
        {reference.text}
      </button>
    );
  });
}
