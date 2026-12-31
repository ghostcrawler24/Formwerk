import { useLayoutEffect, useRef, type KeyboardEvent } from "react";

import { useLockReason } from "../backend/BackendContext";
import "./ContextMenu.css";

/** An entry of a {@link ContextMenu}. */
export interface ContextMenuItem {
  /** Unique within the menu. */
  readonly id: string;
  /** Text of the entry. */
  readonly label: string;
  /** Whether it cannot be done right now: shown greyed out, skipped by the arrow keys. */
  readonly disabled?: boolean;
  /** Why it is greyed out, as its tooltip. */
  readonly reason?: string | null;
  /**
   * Whether the backend refuses it while a long action runs (as `Action.changesProject`): it is
   * greyed out meanwhile, with the reason as its tooltip (#503).
   */
  readonly changesProject?: boolean;
  /** Why it cannot be done here (#592): greyed out, with the reason as its tooltip. */
  readonly impossible?: string;
  /** Does it. */
  readonly run: () => void;
}

/**
 * A menu at the point (`x`, `y`) on the screen, e.g. at the pointer after a right click.
 * It takes the focus on its first entry that is not greyed out; the arrow keys move
 * between those, Enter or a click runs one and closes the menu. Escape, a click beside it
 * and a right click beside it close it with `onClose` and change nothing: the screen
 * beside it is covered, so that click reaches nothing else. Keys it handles go no
 * further, so Escape does not also take back a step of the tools.
 */
export function ContextMenu({
  x,
  y,
  items,
  onClose,
  label,
}: {
  x: number;
  y: number;
  items: readonly ContextMenuItem[];
  onClose: () => void;
  /** Name of the menu for assistive technology, e.g. „Neu aus mitgeliefertem Set“. */
  label?: string;
}) {
  const locked = useLockReason();
  const reasonOf = (item: ContextMenuItem) =>
    item.impossible ?? (item.changesProject === true ? locked : null);
  const isDisabled = (item: ContextMenuItem) => item.disabled === true || reasonOf(item) !== null;
  const menu = useRef<HTMLDivElement>(null);
  const entries = () => [
    ...(menu.current?.querySelectorAll<HTMLElement>(
      '[role="menuitem"]:not([aria-disabled="true"])',
    ) ?? []),
  ];

  useLayoutEffect(() => {
    (entries()[0] ?? menu.current)?.focus();
  }, []);

  const choose = (item: ContextMenuItem) => {
    if (isDisabled(item)) {
      return;
    }
    onClose();
    item.run();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const enabled = entries();
      const at = enabled.indexOf(document.activeElement as HTMLElement);
      const step = event.key === "ArrowDown" ? 1 : -1;
      enabled[(at + step + enabled.length) % enabled.length]?.focus();
    } else if (event.key === "Escape") {
      onClose();
    } else if (event.key === "Enter") {
      const item = items.find((entry) => entry.id === (event.target as HTMLElement).dataset.id);
      if (item !== undefined) {
        choose(item);
      }
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div
      className="context-menu-backdrop"
      onPointerDown={(event) => event.target === event.currentTarget && onClose()}
      onContextMenu={(event) => {
        event.preventDefault();
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        ref={menu}
        className="context-menu popup"
        role="menu"
        aria-label={label}
        tabIndex={-1}
        style={{ left: `${x}px`, top: `${y}px` }}
        onKeyDown={onKeyDown}
      >
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            role="menuitem"
            data-id={item.id}
            aria-disabled={isDisabled(item) ? "true" : undefined}
            title={reasonOf(item) ?? (item.disabled === true ? (item.reason ?? undefined) : undefined)}
            onClick={() => choose(item)}
          >
            {item.label}
          </button>
        ))}
      </div>
    </div>
  );
}
