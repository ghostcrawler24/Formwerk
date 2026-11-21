import { useCallback, useEffect, useId, useRef, useState } from "react";

import type { Registration } from "./contract";
import { useDismiss } from "./useDismiss";
import "./ClosedViews.css";
import "./TopbarMenu.css";

/**
 * The button „Geschlossene Views“ and its menu: the tabs closed with their ×, in the order
 * of their registration, each with its title. An entry opens the tab again and makes it
 * active (`onOpen`). Greyed out without closed tabs. Operated like the menus of the topbar,
 * and with the arrow keys, Enter and Escape in the list; Escape gives the focus back to the
 * button.
 */
export function ClosedViews({
  closed,
  onOpen,
}: {
  closed: readonly Registration[];
  onOpen: (id: string) => void;
}) {
  const menuId = useId();
  const element = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const shown = open && closed.length > 0;

  const close = useCallback(() => setOpen(false), []);
  // Escape only within the list, where it goes no further (see below).
  useDismiss(shown, element, close, { escape: false });

  // The focus goes to the first entry, so that the keys work at once.
  useEffect(() => {
    if (shown) {
      element.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    }
  }, [shown]);

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const items = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="menuitem"]')];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    } else if (event.key === "Escape") {
      setOpen(false);
      button.current?.focus();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div className="closed-views" ref={element}>
      <button
        ref={button}
        type="button"
        className="btn"
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-controls={shown ? menuId : undefined}
        disabled={closed.length === 0}
        onClick={() => setOpen(!open)}
      >
        Geschlossene Views
      </button>
      {shown ? (
        <div
          id={menuId}
          className="topbar-menu-list closed-views-list popup"
          role="menu"
          aria-label="Geschlossene Views"
          onKeyDown={onKeyDown}
        >
          {closed.map((tab) => (
            <button
              key={tab.id}
              type="button"
              className="topbar-menu-item"
              role="menuitem"
              onClick={() => {
                setOpen(false);
                onOpen(tab.id);
              }}
            >
              {tab.title}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}

/**
 * The closed tabs as a list of their own, without the menu, for the empty middle (US 43):
 * one entry per tab, in the order of their registration; an entry opens the tab again and
 * makes it active (`onOpen`). Nothing without closed tabs.
 */
export function ClosedViewsList({
  closed,
  onOpen,
}: {
  closed: readonly Registration[];
  onOpen: (id: string) => void;
}) {
  if (closed.length === 0) {
    return null;
  }
  return (
    <ul className="closed-views-entries" aria-label="Geschlossene Views">
      {closed.map((tab) => (
        <li key={tab.id}>
          <button type="button" className="btn" onClick={() => onOpen(tab.id)}>
            {tab.title}
          </button>
        </li>
      ))}
    </ul>
  );
}
