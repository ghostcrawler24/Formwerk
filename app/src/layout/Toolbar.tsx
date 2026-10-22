import type { ReactNode } from "react";

import { type Action, type ActionIcon } from "./contract";
import { useActions } from "./LayoutContractProvider";

/**
 * The toolbars of the shell, upright at the left edge of the middle (so they stay when the
 * left panel is hidden): on top „Werkzeuge“ with every offered action of the group `tool`,
 * below it, set off by a line, the snap palette „Fang-Palette“ with every action of the
 * group `snap` (snapping, grid, user origin). Each action is a symbol button, with `title`
 * as the tooltip, `label` as the accessible name and `pressed` as `aria-pressed`; a double
 * click runs `doubleRun`. An action without a symbol shows its `label`. A group without
 * actions has no toolbar; without both there is nothing.
 */
export function Toolbar() {
  const actions = useActions();
  const tools = actions.filter((action) => action.group === "tool");
  const aids = actions.filter((action) => action.group === "snap");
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

/**
 * The shell's set of symbols for {@link ActionIcon}: simple line drawings of M4L, which M4
 * exchanges for uniform line icons.
 */
function Icon({ name }: { name: ActionIcon }) {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 18 18"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
    >
      {SYMBOLS[name]}
    </svg>
  );
}

const SYMBOLS: Readonly<Record<ActionIcon, ReactNode>> = {
  // An arrow pointer.
  select: <path d="M4 2.5v12l3.2-3.2 2.3 5 2-0.9-2.3-5H13.5z" strokeLinejoin="round" />,
  // A piece of wall in plan: two parallel lines, hatched between them.
  wall: (
    <>
      <rect x="2.5" y="6.5" width="13" height="5" />
      <path d="M5 11.5l3-5M9 11.5l3-5M13 11.5l2.5-4.2" />
    </>
  ),
  // A dimension line with its two extension lines and arrow ticks.
  measure: <path d="M2.5 5v8M15.5 5v8M2.5 9h13M4.5 7.5l-2 1.5 2 1.5M13.5 7.5l2 1.5-2 1.5" />,
  // A magnet: a horseshoe, open at the top.
  snap: <path d="M4 3v6a5 5 0 0 0 10 0V3M4 6h3M11 6h3M7 3v6a2 2 0 0 0 4 0V3" />,
  // A square grid of three by three cells.
  grid: <path d="M3 3h12v12H3zM7 3v12M11 3v12M3 7h12M3 11h12" strokeWidth="0.9" />,
  // The grid, faint, with a point snapped onto one of its crossings.
  "grid-snap": (
    <>
      <path d="M3 3h12v12H3zM7 3v12M11 3v12M3 7h12M3 11h12" strokeWidth="0.6" opacity="0.6" />
      <circle cx="11" cy="7" r="2.2" fill="currentColor" stroke="none" />
    </>
  ),
  // A line divided into three parts by two ticks.
  "special-snap": (
    <>
      <path d="M2.5 9h13M2.5 6.5v5M15.5 6.5v5" />
      <path d="M6.8 7v4M11.2 7v4" strokeWidth="1.6" />
    </>
  ),
  // The two axes of a coordinate system with a dot in their origin.
  "user-origin": (
    <>
      <path d="M5 15.5V2.5M2.5 13h13M3.5 4L5 2.5 6.5 4M14 11.5l1.5 1.5-1.5 1.5" />
      <circle cx="5" cy="13" r="1.6" fill="currentColor" stroke="none" />
    </>
  ),
  // The axes with an arrow turning back to the origin.
  "user-origin-reset": (
    <>
      <path d="M5 15.5V2.5M2.5 13h13" />
      <path d="M14 4.5a5 5 0 0 0-7 6M5.8 8.6l1.2 1.9 1.9-1.2" />
    </>
  ),
  // A dashed rectangle, like the outline of a Markierungsbereich in the plan.
  marquee: <rect x="2.5" y="3.5" width="13" height="11" strokeDasharray="2.2 1.6" />,
};
