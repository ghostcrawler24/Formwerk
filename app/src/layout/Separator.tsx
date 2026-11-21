import { type KeyboardEvent, type PointerEvent } from "react";

import "./Separator.css";

/** The way dragging makes the size grow: the panel at its side gets bigger by as much. */
export type Grow = "up" | "down" | "left" | "right";

/** What an arrow key does, per direction of growth: the key that grows and the one that shrinks. */
const KEYS: Readonly<Record<Grow, readonly [string, string]>> = {
  up: ["ArrowUp", "ArrowDown"],
  down: ["ArrowDown", "ArrowUp"],
  left: ["ArrowLeft", "ArrowRight"],
  right: ["ArrowRight", "ArrowLeft"],
};

/** The step of an arrow key, in px. */
const KEY_STEP = 10;

/**
 * The separator that sets a size by dragging (#376, #424): the height of the history in the
 * panel Git, the width of the side panels in the shell, where it lies in the gap between panel
 * and middle (#429). Room to take hold of and, in its middle, a grip of three dots (like VS
 * Code: ⋮ for a vertical separator, ⋯ for a horizontal one). `grow` says where
 * dragging makes `size` bigger; a separator that grows `left` or `right` is a vertical line
 * (`aria-orientation`), one that grows `up` or `down` a horizontal one. The arrow keys do the
 * same in steps of 10 px, a double click sets `reset` (if given). `size` stays between `min` and
 * `max`; `max` is asked when the separator is dragged or drawn, as the room changes with the
 * window, and without a layout (no room yet) it is unbounded, but `min` yields to it: where `max`
 * is below `min`, `max` wins (the middle of the shell keeps its room).
 */
export function Separator({
  label,
  size,
  onSize,
  min,
  max,
  grow,
  reset,
  className,
}: {
  label: string;
  size: number;
  onSize: (size: number) => void;
  min: number;
  max: () => number;
  grow: Grow;
  reset?: number;
  className?: string;
}) {
  const vertical = grow === "left" || grow === "right";
  const highest = max();
  const lowest = Math.min(min, highest);
  const fitted = (wanted: number) => {
    const upper = max();
    return Math.round(Math.max(Math.min(min, upper), Math.min(wanted, upper)));
  };
  /** The growth in px of a movement of the pointer by `dx`, `dy` from where it was pressed. */
  const growth = (dx: number, dy: number) =>
    ({ up: -dy, down: dy, left: -dx, right: dx })[grow];

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) {
      return;
    }
    event.preventDefault();
    const start = { x: event.clientX, y: event.clientY, size };
    const move = (moved: globalThis.PointerEvent) =>
      onSize(fitted(start.size + growth(moved.clientX - start.x, moved.clientY - start.y)));
    const end = () => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", end);
    };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", end);
  }

  function onKeyDown(event: KeyboardEvent) {
    const [more, less] = KEYS[grow];
    if (event.key === more || event.key === less) {
      event.preventDefault();
      event.stopPropagation();
      onSize(fitted(size + (event.key === more ? KEY_STEP : -KEY_STEP)));
    }
  }

  return (
    <div
      className={`separator ${vertical ? "separator--vertical" : "separator--horizontal"} ${className ?? ""}`.trim()}
      role="separator"
      aria-orientation={vertical ? "vertical" : "horizontal"}
      aria-label={label}
      aria-valuenow={size}
      aria-valuemin={lowest}
      aria-valuemax={Number.isFinite(highest) ? highest : undefined}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
      onDoubleClick={reset === undefined ? undefined : () => onSize(fitted(reset))}
    >
      <span className="separator-grip" aria-hidden="true">
        <span />
        <span />
        <span />
      </span>
    </div>
  );
}
