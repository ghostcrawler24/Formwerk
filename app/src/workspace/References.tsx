import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import {
  isKnownReference,
  selectableId,
  shownReference,
  splitReferences,
  suggestReferences,
  type Reference,
  type ReferenceIndex,
  type Suggestion,
} from "./AiReferences";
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
    const known = isKnownReference(reference, index);
    const id = known ? selectableId(reference, index) : null;
    // The ID written is shown as the current one, with the tooltip „früher …“ (#461).
    const shown = shownReference(reference, index);
    if (id === null) {
      return (
        <span
          key={position}
          className={referenceClass(reference, index)}
          title={known ? (shown.tooltip ?? undefined) : UNKNOWN_REFERENCE}
        >
          {known ? shown.text : reference.text}
        </span>
      );
    }
    return (
      <ReferenceLink
        key={position}
        id={id}
        text={shown.text}
        tooltip={shown.tooltip}
        target={target}
      />
    );
  });
}

/**
 * A reference to the component `id`, written `text` (`#wall-001`), as a button that selects it
 * in `target` like {@link ReferenceText} and moves the view to it, on the floor plan of its
 * Storey if it lies on another one (Story 42, {@link SelectionTarget.show}); also for the
 * issues of GitHub (#411).
 */
export function ReferenceLink({
  id,
  text,
  tooltip = null,
  target,
}: {
  id: string;
  text: string;
  /** „früher …“ where the ID shown is not the one written (#461); it goes before „Im Modell auswählen“. */
  tooltip?: string | null;
  target: SelectionTarget | null;
}) {
  return (
    <button
      type="button"
      className="ai-ref ai-ref-link"
      title={tooltip === null ? "Im Modell auswählen" : `${tooltip} · Im Modell auswählen`}
      onClick={() => target?.show(id)}
    >
      {text}
    </button>
  );
}

/**
 * The `@` list of a text field (#228, #396): after `@` and a word the field offers the
 * components (Storeys, parameters) of `index` that match, and a pick puts `#id ` in place of
 * what was typed; with `componentsOnly` only the components, as the Notizblock wants it
 * (Story 55). The text itself is the caller's (`text`, `setText`): the chat with the AI
 * keeps it in its state, the Notizblock in the editor of a note. Give the field `field`,
 * `onChange`, `onSelect`, `onKeyDown` (it returns whether the list took the key) and
 * `aria`, and show `<ReferenceSuggestions>` with the hook's result beside it.
 */
export function useReferenceField(
  index: ReferenceIndex,
  text: string,
  setText: (text: string) => void,
  { componentsOnly = false }: { componentsOnly?: boolean } = {},
) {
  // The cursor in the text, the suggestion in the list, and whether Escape closed the list.
  const [caret, setCaret] = useState(0);
  const [active, setActive] = useState(0);
  const [closed, setClosed] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  // Where the cursor goes once the text a pick or an insertion changed is shown.
  const nextCaret = useRef<number | null>(null);
  useLayoutEffect(() => {
    if (nextCaret.current !== null && field.current !== null) {
      field.current.setSelectionRange(nextCaret.current, nextCaret.current);
      nextCaret.current = null;
    }
  });

  const at = Math.min(caret, text.length);
  const search = closed ? null : /(?:^|\s)@([^\s@]*)$/.exec(text.slice(0, at));
  const suggestions =
    search === null
      ? []
      : suggestReferences(
          search[1],
          componentsOnly ? { ...index, storeys: [], parameters: null } : index,
        );
  const open = search !== null && suggestions.length > 0;
  const current = Math.min(active, suggestions.length - 1);

  /** Takes the new `value` of the field with its cursor. */
  function change(value: string, cursor: number) {
    setText(value);
    setCaret(cursor);
    setActive(0);
    setClosed(false);
  }

  /** Puts `inserted` into the text from `from` to the cursor, and the cursor after it. */
  function insert(from: number, inserted: string) {
    nextCaret.current = from + inserted.length;
    change(text.slice(0, from) + inserted + text.slice(at), nextCaret.current);
    field.current?.focus();
  }

  function pick(suggestion: Suggestion) {
    if (search !== null) {
      insert(at - search[1].length - 1, `${suggestion.token} `);
    }
  }

  /** The keys of the list: arrows, Enter or Tab to pick, Escape to close; whether it took it. */
  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): boolean {
    if (event.nativeEvent.isComposing || !open) {
      return false;
    }
    const key = event.key;
    if (key === "ArrowDown" || key === "ArrowUp") {
      event.preventDefault();
      const step = key === "ArrowDown" ? 1 : suggestions.length - 1;
      setActive((current + step) % suggestions.length);
      return true;
    }
    if ((key === "Enter" && !event.shiftKey) || key === "Tab") {
      event.preventDefault();
      pick(suggestions[current]);
      return true;
    }
    if (key === "Escape") {
      event.preventDefault();
      setClosed(true);
      return true;
    }
    return false;
  }

  return {
    field,
    /** The cursor in the text. */
    at,
    suggestions,
    open,
    current,
    change,
    insert,
    pick,
    onKeyDown,
    onSelect: (selectionStart: number) => setCaret(selectionStart),
    /** The attributes of the field that tell the list to a screen reader. */
    aria: (listId: string) => ({
      "aria-autocomplete": "list" as const,
      "aria-controls": open ? listId : undefined,
      "aria-activedescendant": open ? `${listId}-${current}` : undefined,
    }),
  };
}

/**
 * The list of the suggestions of {@link useReferenceField} while it is open, with the id
 * `id` (the field's `aria`); a pick puts the suggestion into the text.
 */
export function ReferenceSuggestions({
  id,
  list,
}: {
  id: string;
  list: Pick<ReturnType<typeof useReferenceField>, "open" | "suggestions" | "current" | "pick">;
}) {
  if (!list.open) {
    return null;
  }
  return (
    <ul
      className="ref-suggestions popup"
      role="listbox"
      id={id}
      aria-label="Vorschläge für Referenzen"
    >
      {list.suggestions.map((suggestion, position) => (
        <li
          key={suggestion.token}
          role="option"
          id={`${id}-${position}`}
          aria-selected={position === list.current}
          className="ref-suggestion"
          // The field keeps the focus, and with it the cursor.
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => list.pick(suggestion)}
        >
          <span className="ref-suggestion-token">{suggestion.token}</span>
          <span className="ref-suggestion-detail">{suggestion.detail}</span>
        </li>
      ))}
    </ul>
  );
}
