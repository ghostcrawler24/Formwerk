import { useRef, type MouseEvent } from "react";

import { placeOf, type Action } from "./contract";
import { useActions } from "./LayoutContractProvider";
import { actionSymbolProps, SymbolButton } from "./SymbolButton";
import "./Toolbar.css";

/**
 * The toolbars of the shell, upright at the left edge of the middle (so they stay when the
 * left panel is hidden): on top „Werkzeuge“ with every offered action placed in the toolbar
 * ({@link placeOf}, the tools), below it, set off by a line, the snap palette „Fang-Palette“
 * with every action placed there (the input aids: snapping, grid, user origin). Each action
 * is a symbol button, with `title` as the tooltip, `label` as the accessible name and
 * `pressed` as `aria-pressed`; a double click runs `doubleRun`, also when the bar moves between
 * its two clicks (see {@link ActionBar}). An action without a symbol
 * is an error ({@link symbolOf}). A place without actions has no toolbar; without both there
 * is nothing.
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

/** How long, in ms, the first click of a double click on a button counts for the second. */
const DOUBLE_CLICK_MS = 1000;

/**
 * One upright toolbar named `label` with a symbol button per action; nothing without.
 *
 * The bar moves down when the infobox comes above the middle (#430), e.g. with the first click
 * of a double click on „Wand“: the second click, at the same place on the screen, then lands on
 * the button above it. The system counts it as the second click all the same (`detail` 2, by time
 * and place), so it counts as the second one on the first button: it runs that action's
 * `doubleRun` (without one, its `run` again), not the action under it, and the browser's double
 * click after it is dropped.
 */
function ActionBar({ label, actions }: { label: string; actions: readonly Action[] }) {
  const last = useRef<{ action: Action; time: number } | null>(null);
  const dropDoubleClick = useRef(false);
  if (actions.length === 0) {
    return null;
  }
  const actionOf = (event: MouseEvent<HTMLElement>): Action | undefined => {
    const button = (event.target as Element).closest("button");
    return actions[[...event.currentTarget.children].indexOf(button as Element)];
  };
  const onClickCapture = (event: MouseEvent<HTMLElement>) => {
    const action = actionOf(event);
    const before = last.current;
    const moved =
      before !== null &&
      action !== undefined &&
      event.detail === 2 &&
      before.action.id !== action.id &&
      event.timeStamp - before.time <= DOUBLE_CLICK_MS;
    if (moved) {
      event.stopPropagation();
      last.current = null;
      dropDoubleClick.current = true;
      // Its `doubleRun` takes the state the first click left (e.g. switches the tool on); a
      // second `run` before it, in the same moment, would not be seen by it.
      (before.action.doubleRun ?? before.action.run)();
      return;
    }
    dropDoubleClick.current = false;
    last.current = action === undefined ? null : { action, time: event.timeStamp };
  };
  const onDoubleClickCapture = (event: MouseEvent<HTMLElement>) => {
    if (dropDoubleClick.current) {
      dropDoubleClick.current = false;
      event.stopPropagation();
    }
  };
  return (
    <div
      className="shell-toolbar"
      role="toolbar"
      aria-label={label}
      aria-orientation="vertical"
      onClickCapture={onClickCapture}
      onDoubleClickCapture={onDoubleClickCapture}
    >
      {actions.map((action) => (
        <SymbolButton key={action.id} {...actionSymbolProps(action)} className="shell-tool" />
      ))}
    </div>
  );
}
