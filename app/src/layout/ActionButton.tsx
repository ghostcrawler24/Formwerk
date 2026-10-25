import { useCallback, useId, useRef, useState } from "react";

import type { Action, ActionItem } from "./contract";
import { Icon } from "./icons";
import { ariaKeyShortcuts } from "./keyShortcuts";
import { useLayoutContract, usePanelShown } from "./LayoutContractProvider";
import { useDismiss } from "./useDismiss";
import "./ActionButton.css";
import "./TopbarMenu.css";

/**
 * The button of a command ({@link Action}) in the topbar (#207): its `icon` as a 16 px symbol
 * with `label` as the accessible name (an action without `icon` shows its `label`, which the
 * test of the topbar rejects), `title` as the tooltip (with the key), `pressed`
 * as `aria-pressed`, `doubleRun` on a double click. An action with `items` gets a second,
 * narrow button beside it, named by `itemsLabel` (e.g. „Rückgängig-Verlauf“, without it
 * „‹label›-Liste“), which folds out the entries as a list below; it is greyed out without
 * entries. An entry runs and folds the list in, as do Escape, the narrow button again and a
 * click elsewhere (see {@link useDismiss}).
 */
export function ActionButton({ action }: { action: Action }) {
  const contract = useLayoutContract();
  const panelShown = usePanelShown(action.panel ?? "");
  // The switch of a panel (#205): pressed while the panel is shown, a click hides or shows it.
  const panel = action.panel;
  const pressed = panel === undefined ? action.pressed : panelShown;
  const run =
    panel === undefined
      ? action.run
      : () => (panelShown ? contract.hidePanel(panel) : contract.showPanel(panel));
  const button = (
    <button
      type="button"
      className="btn shell-command"
      aria-label={action.icon === undefined ? undefined : action.label}
      title={action.title}
      aria-keyshortcuts={ariaKeyShortcuts(action.title)}
      aria-pressed={pressed}
      disabled={action.disabled}
      onClick={run}
      onDoubleClick={action.doubleRun}
    >
      {action.icon === undefined ? action.label : <Icon name={action.icon} size={16} />}
    </button>
  );
  if (action.items === undefined) {
    return button;
  }
  return (
    <span className="action-split">
      {button}
      <ActionItems name={action.itemsLabel ?? `${action.label}-Liste`} items={action.items} />
    </span>
  );
}

function ActionItems({ name, items }: { name: string; items: readonly ActionItem[] }) {
  const [open, setOpen] = useState(false);
  const element = useRef<HTMLSpanElement>(null);
  const listId = useId();
  const shown = open && items.length > 0;

  const close = useCallback(() => setOpen(false), []);
  useDismiss(shown, element, close);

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
