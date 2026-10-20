import { useEffect, useId, useRef, useState } from "react";

import { MENUS, useActions, type Action, type Menu } from "../layout/contract";

/**
 * The topbar of the open project: the name of the project, the actions offered through the
 * layout contract and „Projekt schließen“, which hands on to `onCloseProject`. Actions that
 * name a menu are entries of it: „Projekt“, „Attribute“ and „Einstellungen“, in this order
 * and only if one of them has an entry; the others (e.g. the wall tool, Rückgängig) are
 * buttons after the menus. Where an action comes from, the topbar does not know.
 */
export function Topbar({
  projectName,
  onCloseProject,
}: {
  projectName: string;
  onCloseProject: () => void;
}) {
  const actions = useActions();
  const [open, setOpen] = useState<Menu | null>(null);
  return (
    <div className="topbar">
      <span className="logo">FORMWERK</span>
      <h1 className="topbar-project">{projectName}</h1>
      <nav className="topbar-menus" aria-label="Menüs">
        {MENUS.map(({ menu, label }) => {
          const entries = actions.filter((action) => action.menu === menu);
          return entries.length === 0 ? null : (
            <TopbarMenu
              key={menu}
              label={label}
              entries={entries}
              open={open === menu}
              onOpen={(isOpen) => setOpen(isOpen ? menu : null)}
            />
          );
        })}
      </nav>
      <div className="topbar-actions">
        {actions
          .filter((action) => action.menu === undefined)
          .map((action) => (
            <button
              key={action.id}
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
          ))}
      </div>
      <button type="button" className="btn" onClick={onCloseProject}>
        Projekt schließen
      </button>
    </div>
  );
}

/**
 * A menu of the topbar: a button that opens the list of its `entries` below it. Choosing an
 * entry, Escape, the button again or a click elsewhere closes it.
 */
function TopbarMenu({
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

  useEffect(() => {
    if (!open) {
      return;
    }
    const closeOutside = (event: PointerEvent) => {
      if (!element.current?.contains(event.target as Node)) {
        onOpen(false);
      }
    };
    document.addEventListener("pointerdown", closeOutside);
    return () => document.removeEventListener("pointerdown", closeOutside);
  }, [open, onOpen]);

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
