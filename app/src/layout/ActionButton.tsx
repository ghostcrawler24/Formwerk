import { useEffect, useId, useRef, useState } from "react";

import type { Action, ActionItem } from "./contract";

/**
 * The button of a command ({@link Action}) in the topbar: `title` as the tooltip, `pressed`
 * as `aria-pressed`, `doubleRun` on a double click. An action with `items` gets a second,
 * narrow button beside it, named „‹label›-Verlauf“, which folds out the entries as a list
 * below; it is greyed out without entries. An entry runs and folds the list in, as do
 * Escape, the narrow button again and a click elsewhere.
 */
export function ActionButton({ action }: { action: Action }) {
  const button = (
    <button
      type="button"
      className="btn"
      title={action.title}
      aria-pressed={action.pressed}
      disabled={action.disabled}
      onClick={action.run}
      onDoubleClick={action.doubleRun}
    >
      {action.label}
    </button>
  );
  if (action.items === undefined) {
    return button;
  }
  return (
    <span className="action-split">
      {button}
      <ActionItems label={action.label} items={action.items} />
    </span>
  );
}

function ActionItems({ label, items }: { label: string; items: readonly ActionItem[] }) {
  const [open, setOpen] = useState(false);
  const element = useRef<HTMLSpanElement>(null);
  const listId = useId();
  const name = `${label}-Verlauf`;
  const shown = open && items.length > 0;

  useEffect(() => {
    if (!shown) {
      return;
    }
    const closeOutside = (event: PointerEvent) => {
      if (!element.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", closeOutside);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [shown]);

  return (
    <span ref={element} className="action-items">
      <button
        type="button"
        className="btn action-items-toggle"
        aria-label={name}
        title={name}
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-controls={shown ? listId : undefined}
        disabled={items.length === 0}
        onClick={() => setOpen((was) => !was)}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M2 3.5l3 3 3-3" fill="none" stroke="currentColor" />
        </svg>
      </button>
      {shown ? (
        <div
          id={listId}
          className="topbar-menu-list action-items-list"
          role="menu"
          aria-label={name}
        >
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              role="menuitem"
              className="topbar-menu-item"
              onClick={() => {
                setOpen(false);
                item.run();
              }}
            >
              {item.label}
            </button>
          ))}
        </div>
      ) : null}
    </span>
  );
}
