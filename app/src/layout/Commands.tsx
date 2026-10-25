import { useCallback, useId, useRef, useState } from "react";

import { ActionButton } from "./ActionButton";
import { MENUS, placeOf, type Action, type Menu } from "./contract";
import { ariaKeyShortcuts, shortcutInTitle } from "./keyShortcuts";
import { useActions } from "./LayoutContractProvider";
import { useDismiss } from "./useDismiss";
import "./Commands.css";
import "./TopbarMenu.css";

/**
 * The commands of the shell in the topbar: every offered action placed in the topbar
 * ({@link placeOf}, e.g. Rückgängig), as buttons ({@link ActionButton}), with `title` as the
 * tooltip, `doubleRun` on a double click and `items` as a list to fold out beside the button.
 * The entries of the menus stand in the title bar ({@link Menus}). Without such commands there
 * is nothing.
 */
export function Commands() {
  const commands = useActions().filter((action) => placeOf(action) === "topbar");
  if (commands.length === 0) {
    return null;
  }
  return (
    <div className="shell-commands">
      {commands.map((action) => (
        <ActionButton key={action.id} action={action} />
      ))}
    </div>
  );
}

/**
 * The menus of the shell in the title bar (#206): the offered actions placed in a menu
 * ({@link placeOf}) are its entries, „Projekt“, „Attribute“ and „Einstellungen“ in this order
 * and only if one of them has an entry. Without entries there is nothing.
 */
export function Menus() {
  const actions = useActions();
  const [open, setOpen] = useState<Menu | null>(null);
  const menus = MENUS.map(({ menu, label }) => ({
    menu,
    label,
    entries: actions.filter((action) => placeOf(action) === `menu:${menu}`),
  }));
  if (menus.every(({ entries }) => entries.length === 0)) {
    return null;
  }
  return (
    <nav className="topbar-menus" aria-label="Menüs">
      {menus.map(({ menu, label, entries }) =>
        entries.length === 0 ? null : (
          <CommandMenu
            key={menu}
            label={label}
            entries={entries}
            open={open === menu}
            onOpen={(isOpen) => setOpen(isOpen ? menu : null)}
          />
        ),
      )}
    </nav>
  );
}

/**
 * A menu of the title bar: a button that opens the list of its `entries` below it. Choosing an
 * entry, Escape, the button again or a click elsewhere closes it.
 */
function CommandMenu({
  label,
  entries,
  open,
  onOpen,
}: {
  label: string;
  entries: readonly Action[];
  open: boolean;
  onOpen: (open: boolean) => void;
}) {
  const menuId = useId();
  const element = useRef<HTMLDivElement>(null);

  const close = useCallback(() => onOpen(false), [onOpen]);
  // Escape only within the list, where it goes no further (see below).
  useDismiss(open, element, close, { escape: false });

  return (
    <div className="topbar-menu" ref={element}>
      <button
        type="button"
        className="btn"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => onOpen(!open)}
      >
        {label}
      </button>
      {open ? (
        <div
          id={menuId}
          className="topbar-menu-list"
          role="menu"
          aria-label={label}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation();
              onOpen(false);
            }
          }}
        >
          {entries.map((entry) => (
            <button
              key={entry.id}
              type="button"
              className="topbar-menu-item"
              role="menuitem"
              title={entry.title}
              aria-keyshortcuts={ariaKeyShortcuts(shortcutInTitle(entry.title))}
              disabled={entry.disabled}
              onClick={() => {
                onOpen(false);
                entry.run();
              }}
            >
              {entry.label}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
