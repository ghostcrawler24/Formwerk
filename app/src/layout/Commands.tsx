import { useCallback, useId, useRef, useState } from "react";

import { ActionButton } from "./ActionButton";
import { MENUS, type Action, type Menu } from "./contract";
import { ariaKeyShortcuts } from "./keyShortcuts";
import { useActions } from "./LayoutContractProvider";
import { useDismiss } from "./useDismiss";

/**
 * The commands of the shell in the topbar: every offered action of the group `command`
 * (not the tools and the input aids, see `Toolbar`) that names no menu (e.g. Rückgängig),
 * as buttons ({@link ActionButton}), with `title` as the tooltip, `doubleRun` on a double
 * click and `items` as a list to fold out beside the button. The actions that name a menu
 * stand in the title bar ({@link Menus}). Without such commands there is nothing.
 */
export function Commands() {
  const commands = useActions().filter(
    (action) =>
      (action.group ?? "command") === "command" &&
      action.menu === undefined &&
      action.panel === undefined,
  );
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
 * The switches of panels (actions with `panel`, #205) in the topbar, between the switches of
 * the sides at the right (#207); without such an action there is nothing.
 */
export function PanelSwitches() {
  return (
    <>
      {useActions()
        .filter((action) => action.panel !== undefined)
        .map((action) => (
          <ActionButton key={action.id} action={action} />
        ))}
    </>
  );
}

/**
 * The menus of the shell in the title bar (#206): the offered actions of the group
 * `command` that name a menu are its entries, „Projekt“, „Attribute“ and „Einstellungen“ in
 * this order and only if one of them has an entry. Without entries there is nothing.
 */
export function Menus() {
  const commands = useActions().filter((action) => (action.group ?? "command") === "command");
  const [open, setOpen] = useState<Menu | null>(null);
  if (!commands.some((action) => action.menu !== undefined)) {
    return null;
  }
  return (
    <nav className="topbar-menus" aria-label="Menüs">
      {MENUS.map(({ menu, label }) => {
        const entries = commands.filter((action) => action.menu === menu);
        return entries.length === 0 ? null : (
          <CommandMenu
            key={menu}
            label={label}
            entries={entries}
            open={open === menu}
            onOpen={(isOpen) => setOpen(isOpen ? menu : null)}
          />
        );
      })}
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
              aria-keyshortcuts={ariaKeyShortcuts(entry.title)}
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
