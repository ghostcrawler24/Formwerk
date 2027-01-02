import { defaultRangeExtractor, useVirtualizer, type Range } from "@tanstack/react-virtual";
import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";

import { placeBesides, useFloatingList } from "./floatingList";
import "./LongSelect.css";

/** Something to choose: the value and its label. */
export interface LongOption {
  readonly value: string;
  readonly label: string;
}

/**
 * The choice from a list that can be as long as the project has components, e.g. the walls
 * (#626): like a `<select>` named `label`, but only the visible options are in the DOM, each
 * with its position (`aria-posinset`, `aria-setsize`).
 *
 * The keys are those of a `<select>` of the browser. Folded in, the arrows, Home, End and
 * Page Up/Down choose at once, as does typing the start of a label; Enter, Space, Alt+Down or a
 * click fold the list out. It takes the focus: the same keys move through it, Enter, Space,
 * Tab, Alt+Up or a click choose, Escape, the button again, a pointer elsewhere and scrolling
 * around it fold it in without a change. A choice goes to `onChoose` only if it differs from
 * `value`.
 */
export function LongSelect({
  label,
  value,
  options,
  className,
  onChoose,
}: {
  label: string;
  value: string;
  options: readonly LongOption[];
  /** The class of the button, e.g. `field-input`. */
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
  const list = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const chosen = options.findIndex((option) => option.value === value);

  const close = useCallback(() => setOpen(false), []);
  useFloatingList(open, element, list, close);

  // The option the keyboard is on stays in the DOM: `aria-activedescendant` names it.
  const withActive = useCallback(
    (range: Range) =>
      [...new Set([...defaultRangeExtractor(range), Math.min(active, range.count - 1)])].sort(
        (a, b) => a - b,
      ),
    [active],
  );
  const virtualizer = useVirtualizer<HTMLDivElement, HTMLDivElement>({
    count: options.length,
    enabled: open,
    getScrollElement: () => list.current,
    estimateSize: () => OPTION_HEIGHT,
    overscan: 4,
    paddingStart: LIST_PADDING,
    paddingEnd: LIST_PADDING,
    rangeExtractor: withActive,
    useFlushSync: false,
  });

  useEffect(() => {
    if (open) {
      virtualizer.scrollToIndex(active);
    }
  }, [open, active, virtualizer]);

  function unfold() {
    setPlace(placeBesides(button.current, LIST_HEIGHT));
    setActive(Math.max(chosen, 0));
    setOpen(true);
  }

  function fold() {
    setOpen(false);
    button.current?.focus();
  }

  function choose(option: LongOption | undefined) {
    if (option !== undefined && option.value !== value) {
      onChoose(option.value);
    }
  }

  /** Where `key` moves from the option `from`; `null` if it is no key that moves. */
  function moved(key: string, from: number): number | null {
    const last = options.length - 1;
    const page = Math.floor(LIST_HEIGHT / OPTION_HEIGHT) - 1;
    const moves: Readonly<Record<string, number>> = {
      ArrowDown: from + 1,
      ArrowUp: from - 1,
      PageDown: from + page,
      PageUp: from - page,
      Home: 0,
      End: last,
    };
    return key in moves ? Math.max(0, Math.min(moves[key], last)) : null;
  }

  /**
   * The option whose label starts with what was typed with `event`, searched from `from` on;
   * `null` if the key types nothing.
   */
  function typedTo(event: KeyboardEvent, from: number): number | null {
    if (event.key.length !== 1 || event.ctrlKey || event.metaKey || event.altKey) {
      return null;
    }
    const earlier = event.timeStamp - typed.current.at < TYPING_PAUSE ? typed.current.text : "";
    // A space alone chooses, within a label it is typed.
    if (event.key === " " && earlier === "") {
      return null;
    }
    const text = earlier + event.key.toLowerCase();
    typed.current = { text, at: event.timeStamp };
    // A first letter goes on from the option, so that typing it again reaches the next one.
    const start = from + (text.length === 1 ? 1 : 0);
    for (let step = 0; step < options.length; step += 1) {
      const index = (start + step) % options.length;
      if (options[index].label.toLowerCase().startsWith(text)) {
        return index;
      }
    }
    return from;
  }

  /** Every handled key stays here: no shortcut of a view acts on it, and nothing scrolls. */
  function handled(event: KeyboardEvent) {
    event.stopPropagation();
    event.preventDefault();
  }

  function onButtonKeyDown(event: KeyboardEvent) {
    const from = Math.max(chosen, 0);
    const to = typedTo(event, from) ?? (event.altKey ? null : moved(sideways(event.key), from));
    if (to !== null) {
      choose(options[to]);
    } else if (
      event.key === "Enter" ||
      event.key === " " ||
      (event.altKey && event.key === "ArrowDown")
    ) {
      unfold();
    } else {
      return;
    }
    handled(event);
  }

  function onListKeyDown(event: KeyboardEvent) {
    const to = typedTo(event, active) ?? (event.altKey ? null : moved(event.key, active));
    if (to !== null) {
      setActive(to);
    } else if (
      event.key === "Enter" ||
      event.key === " " ||
      (event.altKey && event.key === "ArrowUp")
    ) {
      fold();
      choose(options[active]);
    } else if (event.key === "Escape") {
      fold();
    } else {
      // Tab chooses and moves the focus on from the button.
      if (event.key === "Tab") {
        fold();
        choose(options[active]);
      }
      event.stopPropagation();
      return;
    }
    handled(event);
  }

  return (
    <span ref={element} className="long-select">
      <button
        ref={button}
        type="button"
        role="combobox"
        className={className}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        onClick={() => (open ? fold() : unfold())}
        onKeyDown={onButtonKeyDown}
      >
        {options[chosen]?.label ?? ""}
      </button>
      {open ? (
        <div
          ref={list}
          id={listId}
          className="long-list popup"
          style={{ ...place, maxHeight: LIST_HEIGHT }}
          role="listbox"
          aria-label={label}
          tabIndex={-1}
          aria-activedescendant={options.length > 0 ? `${listId}-${active}` : undefined}
          onKeyDown={onListKeyDown}
          // A click in the list chooses; it does not go on to the field of a surrounding label.
          onClick={(event) => event.preventDefault()}
        >
          <div className="long-list-options" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map(({ index, start }) => (
              <div
                key={options[index].value}
                id={`${listId}-${index}`}
                role="option"
                aria-selected={index === chosen}
                aria-posinset={index + 1}
                aria-setsize={options.length}
                className={index === active ? "long-option active" : "long-option"}
                style={{ top: start, height: OPTION_HEIGHT }}
                onPointerMove={() => setActive(index)}
                onClick={() => {
                  fold();
                  choose(options[index]);
                }}
              >
                {options[index].label}
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </span>
  );
}

/** Left and right move on a folded in list of the browser like up and down. */
function sideways(key: string): string {
  return key === "ArrowLeft" ? "ArrowUp" : key === "ArrowRight" ? "ArrowDown" : key;
}

/** The greatest height of the folded out list, in px; more options scroll in it. */
const LIST_HEIGHT = 240;

/** The height of one option, and the space above the first and below the last, in px. */
const OPTION_HEIGHT = 22;
const LIST_PADDING = 4;

/** After this pause, in ms, typing starts a new text. */
const TYPING_PAUSE = 1000;
