import { placeOf, type Action } from "./contract";
import { Icon } from "./icons";
import { ariaKeyShortcuts } from "./keyShortcuts";
import { useActions } from "./LayoutContractProvider";
import "./Toolbar.css";

/**
 * The toolbars of the shell, upright at the left edge of the middle (so they stay when the
 * left panel is hidden): on top „Werkzeuge“ with every offered action placed in the toolbar
 * ({@link placeOf}, the tools), below it, set off by a line, the snap palette „Fang-Palette“
 * with every action placed there (the input aids: snapping, grid, user origin). Each action
 * is a symbol button, with `title` as the tooltip, `label` as the accessible name and
 * `pressed` as `aria-pressed`; a double click runs `doubleRun`. An action without a symbol
 * shows its `label`. A place without actions has no toolbar; without both there is nothing.
 */
export function Toolbar() {
  const actions = useActions();
  const tools = actions.filter((action) => placeOf(action) === "toolbar");
  const aids = actions.filter((action) => placeOf(action) === "aids");
  if (tools.length === 0 && aids.length === 0) {
    return null;
  }
  return (
    <div className="shell-toolbars">
      <ActionBar label="Werkzeuge" actions={tools} />
      <ActionBar label="Fang-Palette" actions={aids} />
    </div>
  );
}

/** One upright toolbar named `label` with a symbol button per action; nothing without. */
function ActionBar({ label, actions }: { label: string; actions: readonly Action[] }) {
  if (actions.length === 0) {
    return null;
  }
  return (
    <div className="shell-toolbar" role="toolbar" aria-label={label} aria-orientation="vertical">
      {actions.map((action) => (
        <button
          key={action.id}
          type="button"
          className="shell-tool"
          aria-label={action.label}
          title={action.title}
          aria-keyshortcuts={ariaKeyShortcuts(action.title)}
          aria-pressed={action.pressed}
          disabled={action.disabled}
          onClick={action.run}
          onDoubleClick={action.doubleRun}
        >
          {action.icon === undefined ? action.label : <Icon name={action.icon} />}
        </button>
      ))}
    </div>
  );
}
