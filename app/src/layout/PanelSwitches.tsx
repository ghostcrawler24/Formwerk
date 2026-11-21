import { createContext, useCallback, useContext, useLayoutEffect, useRef, useState } from "react";

import type { Registration } from "./contract";
import { Icon } from "./icons";
import "./PanelSwitches.css";

/** A side of the shell with panels. */
export type Side = "left" | "right";

/**
 * Which panels of a shell are shown (#253), from {@link usePanelVisibility}: the shell lays
 * out its sides by it, and {@link PanelSwitches} shows and changes it.
 */
export interface PanelVisibility {
  /** The panels registered at each side, in the order of the registrations. */
  readonly panels: Readonly<Record<Side, readonly Registration[]>>;
  /** Whether each side takes space: its toggle is on and one of its panels is not hidden. */
  readonly sides: Readonly<Record<Side, boolean>>;
  /** The panels hidden one by one (`hidePanel`), apart from their side; they stay mounted. */
  readonly hidden: ReadonlySet<string>;
  /** The panels shown now, their side too. */
  readonly shown: ReadonlySet<string>;
  /**
   * The panel {@link show} went to last, to move the focus into it once it is shown; a new
   * object for every call, so that the same panel gets the focus again.
   */
  readonly focused: { readonly id: string } | null;
  /**
   * Shows the registered panel `id`, its side and the panels shown together with it (`with`),
   * and moves the focus into it. The same function while the shell lives.
   */
  readonly show: (id: string) => void;
  /**
   * Hides the registered panel `id` and the panels shown together with it. The same function
   * while the shell lives.
   */
  readonly hide: (id: string) => void;
  /**
   * The toggle of `side`: hides or shows the side; a side whose panels are all hidden one by
   * one is shown by it with its panels back.
   */
  readonly toggleSide: (side: Side) => void;
}

/**
 * Which of the panels in `registrations` are shown, kept by the shell (#235, #253): all at
 * first, then as {@link PanelVisibility.show}, {@link PanelVisibility.hide} and
 * {@link PanelVisibility.toggleSide} say. It lives only in memory (saving it per user comes
 * with M4).
 */
export function usePanelVisibility(
  registrations: ReadonlyMap<string, Registration>,
): PanelVisibility {
  const [sidesOn, setSidesOn] = useState<Readonly<Record<Side, boolean>>>({
    left: true,
    right: true,
  });
  const [hidden, setHidden] = useState<ReadonlySet<string>>(() => new Set());
  const [focused, setFocused] = useState<{ readonly id: string } | null>(null);
  // The registrations as of the last render, for `show` and `hide`.
  const current = useRef(registrations);
  useLayoutEffect(() => {
    current.current = registrations;
  });

  const show = useCallback((id: string) => {
    const side = current.current.get(id)?.place === "left" ? "left" : "right";
    setSidesOn((on) => (on[side] ? on : { ...on, [side]: true }));
    // The panels shown together with it (`with`) come back as well, without the focus.
    const together = [id, ...togetherWith(current.current, id)];
    setHidden((was) => without(was, together));
    setFocused({ id });
  }, []);
  const hide = useCallback((id: string) => {
    const together = togetherWith(current.current, id);
    setHidden((was) => new Set([...was, id, ...together]));
  }, []);

  const all = [...registrations.values()];
  const panels = {
    left: all.filter((registration) => registration.place === "left"),
    right: all.filter((registration) => registration.place === "right"),
  };
  // A side takes space only with a panel that is not hidden.
  const visible = (side: Side) =>
    sidesOn[side] && panels[side].some((panel) => !hidden.has(panel.id));
  const sides = { left: visible("left"), right: visible("right") };
  const shown = new Set(
    [...(sides.left ? panels.left : []), ...(sides.right ? panels.right : [])]
      .filter((panel) => !hidden.has(panel.id))
      .map((panel) => panel.id),
  );
  const toggleSide = (side: Side) => {
    if (sidesOn[side] && !sides[side]) {
      setHidden((was) => without(was, panels[side].map((panel) => panel.id)));
    } else {
      setSidesOn((on) => ({ ...on, [side]: !on[side] }));
    }
  };
  return { panels, sides, hidden, shown, focused, show, hide, toggleSide };
}

/** The ids of the panels shown and hidden together with the panel `id` (`Registration.with`). */
function togetherWith(registrations: ReadonlyMap<string, Registration>, id: string): string[] {
  return [...registrations.values()].filter((panel) => panel.with === id).map((panel) => panel.id);
}

/** `set` without the `ids`; `set` itself if it holds none of them. */
function without(set: ReadonlySet<string>, ids: readonly string[]): ReadonlySet<string> {
  if (!ids.some((id) => set.has(id))) {
    return set;
  }
  return new Set([...set].filter((id) => !ids.includes(id)));
}

const PanelVisibilityContext = createContext<PanelVisibility | null>(null);

/** Gives {@link PanelSwitches} inside the panels of the shell, as `visibility` says. */
export const PanelVisibilityProvider = PanelVisibilityContext.Provider;

/**
 * Whether the panel `id` is shown, and `toggle` to show or hide it (#396), for a component
 * outside the title bar that switches a panel, e.g. the button *Notizblock* in the head of a
 * view. Without a shell around it nothing is shown and `toggle` does nothing.
 */
export function usePanelToggle(id: string): { shown: boolean; toggle: () => void } {
  const visibility = useContext(PanelVisibilityContext);
  const shown = visibility?.shown.has(id) ?? false;
  return {
    shown,
    toggle: () => (shown ? visibility?.hide(id) : visibility?.show(id)),
  };
}

/**
 * The switches for the panels in the title bar (#235), from the {@link PanelVisibility} the
 * shell provides: at the left side the toggle of the left panel and a switch for each panel
 * there, at the right side a switch for each panel there and the toggle of the right panel;
 * each switch has the symbol and, as its name, the title of its panel, and `aria-pressed`
 * tells whether the panel is shown. A toggle of a side without panels is greyed out.
 */
export function PanelSwitches() {
  const visibility = useContext(PanelVisibilityContext);
  if (visibility === null) {
    throw new Error("the switches of the panels need a shell around them");
  }
  const { panels, sides, shown, show, hide, toggleSide } = visibility;
  const switches = (side: Side) =>
    panels[side].map((panel) => (
      <button
        key={panel.id}
        type="button"
        className="shell-panel-switch"
        aria-label={panel.title}
        title={`${panel.title} ein-/ausblenden`}
        aria-pressed={shown.has(panel.id)}
        onClick={() => (shown.has(panel.id) ? hide(panel.id) : show(panel.id))}
      >
        <Icon name={panel.icon ?? "panel"} size={16} />
      </button>
    ));
  return (
    <div className="shell-panel-toggles" role="group" aria-label="Panels">
      <SideToggle
        side="left"
        label="Linkes Panel"
        shown={sides.left}
        disabled={panels.left.length === 0}
        onToggle={() => toggleSide("left")}
      />
      {switches("left")}
      <span className="shell-panel-toggles-gap" aria-hidden="true" />
      {switches("right")}
      <SideToggle
        side="right"
        label="Rechtes Panel"
        shown={sides.right}
        disabled={panels.right.length === 0}
        onToggle={() => toggleSide("right")}
      />
    </div>
  );
}

/**
 * A toggle that hides and shows a side panel; `aria-pressed` tells whether the panel is
 * shown. The symbol is a window with the bar of that side filled while the panel is shown.
 */
function SideToggle({
  side,
  label,
  shown,
  disabled,
  onToggle,
}: {
  side: Side;
  label: string;
  shown: boolean;
  disabled: boolean;
  onToggle: () => void;
}) {
  const barX = side === "left" ? 2.5 : 9.5;
  return (
    <button
      type="button"
      className="shell-panel-toggle"
      aria-label={label}
      title={`${label} ein-/ausblenden`}
      aria-pressed={shown}
      disabled={disabled}
      onClick={onToggle}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="1.5" y="2.5" width="13" height="11" fill="none" stroke="currentColor" />
        <rect
          x={barX}
          y="2.5"
          width="4"
          height="11"
          fill={shown ? "currentColor" : "none"}
          stroke="currentColor"
        />
      </svg>
    </button>
  );
}
