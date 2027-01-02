import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";

import type { AttributePreview } from "./AttributePreview";
import { placeBesides, useFloatingList } from "./floatingList";
import { PreviewPicture } from "./PreviewPicture";
import "./PreviewSelect.css";

/** Something to choose with its preview: the value, its label, what its picture shows. */
export interface PreviewOption {
  readonly value: string;
  readonly label: string;
  /** `null` for none, e.g. „–“ or an entry the project lacks. */
  readonly preview: AttributePreview | null;
}

/**
 * The choice with preview (#186), the same in the settings dialog, the infobox, the attribute
 * editors and the Werkzeug-Voreinstellungen: a list to choose from (`<select>`, named
 * `label`, the options in their order, keyboard and mouse as ever), beside it a button with
 * the preview of the chosen option („‹label› mit Vorschau wählen“). The button folds out the
 * options as a list with a preview each (`role="listbox"`, named `label`, the chosen one
 * `aria-selected`), which takes the focus: the arrow keys, Home and End move through it,
 * Enter or Space or a click choose, Escape, the button again, Tab, a pointer elsewhere and
 * scrolling around it fold it in without a change. A choice goes to `onChoose` only if it
 * differs from `value`. The list lies over everything below the button, or above it where the
 * window ends, so that neither a dialog nor the infobox cuts it off. `disabled`, it shows the
 * chosen option with its preview, but neither chooses nor folds out (#472).
 */
export function PreviewSelect({
  label,
  value,
  options,
  invalid = false,
  disabled = false,
  describedBy,
  className,
  onChoose,
}: {
  label: string;
  value: string;
  options: readonly PreviewOption[];
  invalid?: boolean;
  disabled?: boolean;
  /** The id of the element that describes the list to choose from, e.g. where its value is from. */
  describedBy?: string;
  /** The class of the list to choose from, e.g. `field-input`. */
  className?: string;
  onChoose: (value: string) => void;
}) {
  const [open, setOpen] = useState(false);
  // The option the keyboard is on while the list is open.
  const [active, setActive] = useState(0);
  // Where the folded out list lies in the window.
  const [place, setPlace] = useState<CSSProperties>({});
  const listId = useId();
  const element = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const chosen = options.find((option) => option.value === value) ?? null;

  const close = useCallback(() => setOpen(false), []);
  useFloatingList(open, element, list, close);

  useEffect(() => {
    if (open) {
      // jsdom has no scrolling.
      document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: "nearest" });
    }
  }, [open, active, listId]);

  function unfold() {
    setPlace(placeBesides(button.current, LIST_HEIGHT));
    setActive(chosen === null ? 0 : options.indexOf(chosen));
    setOpen(true);
  }

  function fold() {
    setOpen(false);
    button.current?.focus();
  }

  function choose(option: PreviewOption | undefined) {
    fold();
    if (option !== undefined && option.value !== value) {
      onChoose(option.value);
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    // Every key stays in the list: no shortcut of a view acts on it, e.g. Entf or Tab.
    event.stopPropagation();
    const last = options.length - 1;
    const moves: Readonly<Record<string, number>> = {
      ArrowDown: Math.min(active + 1, last),
      ArrowUp: Math.max(active - 1, 0),
      Home: 0,
      End: last,
    };
    if (event.key in moves) {
      setActive(moves[event.key]);
    } else if (event.key === "Enter" || event.key === " ") {
      choose(options[active]);
    } else if (event.key === "Escape") {
      fold();
    } else {
      // Tab moves the focus on as ever.
      if (event.key === "Tab") {
        setOpen(false);
      }
      return;
    }
    // Neither does the browser: Escape closes no dialog, the arrows scroll nothing.
    event.preventDefault();
  }

  return (
    <span ref={element} className="preview-select">
      <select
        className={className}
        aria-label={label}
        aria-invalid={invalid}
        aria-describedby={describedBy}
        disabled={disabled}
        value={value}
        onChange={(event) => onChoose(event.target.value)}
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <button
        ref={button}
        type="button"
        className="preview-button"
        aria-label={`${label} mit Vorschau wählen`}
        title="Mit Vorschau wählen"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        disabled={disabled}
        onClick={() => (open ? fold() : unfold())}
      >
        <PreviewPicture preview={chosen?.preview ?? null} />
      </button>
      {open ? (
        <ul
          ref={list}
          id={listId}
          className="preview-list popup"
          style={{ ...place, maxHeight: LIST_HEIGHT }}
          role="listbox"
          aria-label={label}
          tabIndex={-1}
          aria-activedescendant={`${listId}-${active}`}
          onKeyDown={onKeyDown}
          // A click in the list chooses; it does not go on to the field of a surrounding label.
          onClick={(event) => event.preventDefault()}
        >
          {options.map((option, index) => (
            <li
              key={option.value}
              id={`${listId}-${index}`}
              role="option"
              aria-selected={option.value === value}
              className={index === active ? "preview-option active" : "preview-option"}
              onPointerMove={() => setActive(index)}
              onClick={() => choose(option)}
            >
              <PreviewPicture preview={option.preview} />
              <span className="preview-label">{option.label}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </span>
  );
}

/** The greatest height of the folded out list, in px; more options scroll in it. */
const LIST_HEIGHT = 240;
