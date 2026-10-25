import type { MouseEvent } from "react";

import type { Action, ActionIcon } from "./contract";
import { Icon, symbolOf } from "./icons";
import { ariaKeyShortcuts, shortcutInTitle, shortcutText } from "./keyShortcuts";

/** The props of a {@link SymbolButton}. */
export interface SymbolButtonProps {
  /** The symbol from the shell's set; a must, the button shows no text (#270). */
  readonly icon: ActionIcon;
  /** Its name: the accessible name, and the start of the tooltip. */
  readonly name: string;
  /** The key that runs it, e.g. `"Ctrl+E"` or `"Strg+E"`; none without. */
  readonly shortcut?: string | null;
  /** For something that is switched on or off: whether it is on (`aria-pressed`). */
  readonly pressed?: boolean;
  /** Why it is not possible now (`aria-disabled`, the reason in the tooltip); no click runs. */
  readonly impossible?: string | null;
  /** Whether it is disabled for good (`disabled`), e.g. an action that cannot be done now. */
  readonly disabled?: boolean;
  /**
   * A longer tooltip instead of the one made of `name`, `shortcut` and `impossible`, for an
   * action with a text of its own (see `Action.title`).
   */
  readonly title?: string;
  /** Size of the symbol in px: 18 in the toolbars at the edge (default), 16 elsewhere. */
  readonly size?: 16 | 18;
  /** Lets a click leave the focus where it is (the palettes at the pointer, #270). */
  readonly keepFocus?: boolean;
  /** Extra CSS class(es), for the frame of the place it stands in. */
  readonly className?: string;
  readonly onClick?: () => void;
  readonly onDoubleClick?: () => void;
}

/**
 * The tooltip of a symbol button: „Name (Kürzel)“, without a shortcut just the name, not
 * possible „Name: Grund“.
 */
export function symbolTooltip(
  name: string,
  shortcut?: string | null,
  impossible?: string | null,
): string {
  if (impossible !== undefined && impossible !== null) {
    return `${name}: ${impossible}`;
  }
  return shortcut === undefined || shortcut === null
    ? name
    : `${name} (${shortcutText(shortcut)})`;
}

/**
 * The props of a {@link SymbolButton} for the command `action`: its symbol (see {@link symbolOf}),
 * `label` as the name, the key at the end of `title` as the shortcut, `title` as the tooltip.
 * The one place that makes a symbol button of an {@link Action}; the frame (`className`, `size`)
 * is up to the caller.
 */
export function actionSymbolProps(action: Action): SymbolButtonProps {
  return {
    icon: symbolOf(action),
    name: action.label,
    shortcut: shortcutInTitle(action.title),
    title: action.title,
    pressed: action.pressed,
    disabled: action.disabled,
    onClick: action.run,
    onDoubleClick: action.doubleRun,
  };
}

/**
 * A button with only a symbol (#270), the one for the toolbar, the snap palette and the
 * commands of the topbar, and for the palettes at the pointer and the methods of the infobox
 * after them. It makes the accessible name (`name`), the tooltip ({@link symbolTooltip}),
 * `aria-keyshortcuts`, `aria-pressed` and `aria-disabled` from its props, so they read the
 * same everywhere; its text is empty. The frame (size, border) comes from `className`.
 */
export function SymbolButton({
  icon,
  name,
  shortcut,
  pressed,
  impossible,
  disabled,
  title,
  size = 18,
  keepFocus = false,
  className,
  onClick,
  onDoubleClick,
}: SymbolButtonProps) {
  const notPossible = impossible !== undefined && impossible !== null;
  return (
    <button
      type="button"
      className={className}
      aria-label={name}
      title={title ?? symbolTooltip(name, shortcut, impossible)}
      aria-keyshortcuts={ariaKeyShortcuts(shortcut)}
      aria-pressed={pressed}
      aria-disabled={notPossible ? "true" : undefined}
      disabled={disabled}
      onMouseDown={keepFocus ? (event: MouseEvent) => event.preventDefault() : undefined}
      onClick={notPossible ? undefined : onClick}
      onDoubleClick={notPossible ? undefined : onDoubleClick}
    >
      <Icon name={icon} size={size} />
    </button>
  );
}
