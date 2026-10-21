import type { ReactNode } from "react";

import { type ActionIcon } from "./contract";
import { useActions } from "./LayoutContractProvider";

/**
 * The toolbar of the shell, upright at the left edge of the middle (so it stays when the
 * left panel is hidden): every offered action of the group `tool` as a symbol button, with
 * `title` as the tooltip, `label` as the accessible name and `pressed` as `aria-pressed`;
 * a double click runs `doubleRun`. A tool without a symbol shows its `label`. Without
 * tools there is no toolbar.
 */
export function Toolbar() {
  const tools = useActions().filter((action) => action.group === "tool");
  if (tools.length === 0) {
    return null;
  }
  return (
    <div
      className="shell-toolbar"
      role="toolbar"
      aria-label="Werkzeuge"
      aria-orientation="vertical"
    >
      {tools.map((tool) => (
        <button
          key={tool.id}
          type="button"
          className="shell-tool"
          aria-label={tool.label}
          title={tool.title}
          aria-pressed={tool.pressed}
          disabled={tool.disabled}
          onClick={tool.run}
          onDoubleClick={tool.doubleRun}
        >
          {tool.icon === undefined ? tool.label : <Icon name={tool.icon} />}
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
};
