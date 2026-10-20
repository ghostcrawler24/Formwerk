import { useEffect, useId, useRef, useState } from "react";

import type { Action } from "./contract";

/**
 * The button of an offered {@link Action}, as the shell shows it: with `title` as the
 * tooltip, `pressed` as `aria-pressed`. An action with a `menu` gets a second, narrow button
 * beside it, named „<label>-Verlauf“, which folds out the entries as a list below; it is
 * greyed out without entries. An entry runs and folds the list in, as do Escape and a
 * click elsewhere.
 */
export function ActionButton({ action, className }: { action: Action; className: string }) {
  const button = (
    <button
      type="button"
      className={className}
      title={action.title}
      aria-pressed={action.pressed}
      disabled={action.disabled}
      onClick={action.run}
    >
      {action.label}
    </button>
  );
  if (action.menu === undefined) {
    return button;
  }
  return (
    <span className="action-split">
      {button}
      <ActionMenu action={action} items={action.menu} className={className} />
    </span>
  );
}

function ActionMenu({
  action,
  items,
  className,
}: {
  action: Action;
  items: NonNullable<Action["menu"]>;
  className: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLSpanElement>(null);
  const menuId = useId();
  const name = `${action.label}-Verlauf`;
  const shown = open && items.length > 0;

  useEffect(() => {
    if (!shown) {
      return;
    }
    const closeOutside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) {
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
    <span ref={root} className="action-menu">
      <button
        type="button"
        className={`${className} action-menu-toggle`}
        aria-label={name}
        title={name}
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-controls={shown ? menuId : undefined}
        disabled={items.length === 0}
        onClick={() => setOpen((was) => !was)}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M2 3.5l3 3 3-3" fill="none" stroke="currentColor" />
        </svg>
      </button>
      {shown ? (
        <ul id={menuId} className="action-menu-list" role="menu" aria-label={name}>
          {items.map((item) => (
            <li key={item.id} role="none">
              <button
                type="button"
                role="menuitem"
                className="action-menu-item"
                onClick={() => {
                  setOpen(false);
                  item.run();
                }}
              >
                {item.label}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </span>
  );
}
