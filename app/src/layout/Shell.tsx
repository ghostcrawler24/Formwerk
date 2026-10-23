import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";

import { ClosedViews, ClosedViewsList } from "./ClosedViews";
import { Commands, Menus, PanelSwitches } from "./Commands";
import { registrationsById, type Place, type Registration } from "./contract";
import { Infobox } from "./Infobox";
import { LayoutContractProvider, type ShellNavigation } from "./LayoutContractProvider";
import { TitleBar } from "./TitleBar";
import { Toolbar } from "./Toolbar";

/**
 * The shell of M4L (Minimal-Shell), which replaces the fixed shell of M1: fulfils the
 * layout contract with topbar at the top, the left and the right panel beside the middle,
 * the status bar at the bottom. Several components at the same side place stand one below
 * the other, each under its title; every registration in `center` is a tab, and only the
 * active tab is mounted. The active tab is the first until another is chosen, and it stays
 * active when tabs come or go beside it; only when it goes itself, the first one is
 * active. At most one dialog is open, modally over everything.
 *
 * Every tab has a × that closes it and calls its `onClose`; the shell remembers closed tabs
 * by id, and `openTab` opens one again and makes it active. Closing the active tab makes the
 * one to its right active, without one the one to its left; without open tabs the middle
 * says „Keine View geöffnet.“ with the closed tabs listed below it. A registration that
 * comes is open; one that goes is forgotten, closed or not.
 *
 * Two toggles at the top right of the topbar (like VS Code) hide and show the left and the
 * right panel. A hidden panel takes no space, but its components stay mounted and keep
 * their state. A side panel without registrations takes no space either, and its toggle
 * is greyed out. `showPanel` shows the side of a panel and moves the focus into it. Which
 * panels are shown lives only in memory (saving it per user comes with M4).
 *
 * Where the offered actions stand, the shell decides: those of the group `tool` as symbols
 * in a toolbar at the left edge of the middle (`Toolbar`), those of the group `snap` (the
 * input aids) below it in the snap palette, set off by a line, the commands in the topbar
 * after the registered components there (`Commands`), those of the menus „Projekt“,
 * „Attribute“ and „Einstellungen“ in the title bar. When the topbar is too narrow for all of
 * it, it wraps onto a further row instead of letting parts overlap.
 *
 * The infobox (`Infobox`, the fields offered with `useInfobox`) has a row of its own at the
 * bottom of the topbar, below the commands and the toggles of the panels. The row is there
 * with fields or without, so the topbar keeps its height when the infobox fills or empties
 * (a selection, another tool) and the middle does not move, e.g. between the two clicks of
 * a double click.
 *
 * Above everything stands the title bar (`TitleBar`, #206) as the first row of the topbar:
 * logo, the menus (`Menus`, the actions that name a menu), `title` (the name of the open
 * project) and the window buttons.
 *
 * Every registration is placed at its preferred place. Throws if two registrations have
 * the same id.
 */
export function Shell({
  registrations,
  title,
}: {
  registrations: readonly Registration[];
  title?: string;
}) {
  const byId = useMemo(() => registrationsById(registrations), [registrations]);
  const [openDialogId, setOpenDialogId] = useState<string | null>(null);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);
  // The ids of the tabs closed with their ×, as long as they are registered.
  const [closedTabIds, setClosedTabIds] = useState<ReadonlySet<string>>(() => new Set());
  const [leftShown, setLeftShown] = useState(true);
  const [rightShown, setRightShown] = useState(true);
  // The ids of the panels hidden one by one (`hidePanel`), apart from the side they are on.
  const [hiddenPanelIds, setHiddenPanelIds] = useState<ReadonlySet<string>>(() => new Set());
  // The panel `showPanel` went to last, to move the focus into it once it is shown; a new
  // object for every call, so that the same panel gets the focus again.
  const [focusedPanel, setFocusedPanel] = useState<{ readonly id: string } | null>(null);

  // The registrations as of the last render, for the methods of the layout contract.
  const current = useRef(byId);
  useLayoutEffect(() => {
    current.current = byId;
  });
  const navigation = useMemo<ShellNavigation>(() => {
    const require = (id: string, ...places: Place[]): Place => {
      const registration = current.current.get(id);
      if (registration === undefined) {
        throw new Error(`Layout contract: nothing is registered as "${id}"`);
      }
      if (!places.includes(registration.place)) {
        throw new Error(
          `Layout contract: "${id}" is registered for ${registration.place}, not ${places.join(" or ")}`,
        );
      }
      return registration.place;
    };
    return {
      openDialog(id) {
        require(id, "dialog");
        setOpenDialogId(id);
      },
      closeDialog(id) {
        require(id, "dialog");
        setOpenDialogId((open) => (open === id ? null : open));
      },
      openTab(id) {
        require(id, "center");
        setClosedTabIds((closed) => without(closed, id));
        setActiveTabId(id);
      },
      showPanel(id) {
        const place = require(id, "left", "right");
        (place === "left" ? setLeftShown : setRightShown)(true);
        setHiddenPanelIds((hidden) => without(hidden, id));
        setFocusedPanel({ id });
      },
      hidePanel(id) {
        require(id, "left", "right");
        setHiddenPanelIds((hidden) => new Set(hidden).add(id));
      },
    };
  }, []);

  const at = (place: Place) => registrations.filter((registration) => registration.place === place);
  const centre = at("center");
  // A closed tab whose registration is gone is forgotten: registered again, it is open.
  const stillClosed = new Set([...closedTabIds].filter((id) => byId.get(id)?.place === "center"));
  if (stillClosed.size !== closedTabIds.size) {
    setClosedTabIds(stillClosed);
  }
  const tabs = centre.filter((tab) => !closedTabIds.has(tab.id));
  const activeTab = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  // Remembers the tab shown, so that a new first tab does not take its place.
  if (activeTab !== undefined && activeTab.id !== activeTabId) {
    setActiveTabId(activeTab.id);
  }
  const closeTab = (id: string) => {
    if (id === activeTab?.id) {
      const index = tabs.indexOf(activeTab);
      const neighbour = tabs[index + 1] ?? tabs[index - 1];
      setActiveTabId(neighbour === undefined ? null : neighbour.id);
    }
    setClosedTabIds((closed) => new Set(closed).add(id));
    byId.get(id)?.onClose?.();
  };
  const dialog = openDialogId === null ? undefined : byId.get(openDialogId);
  const left = at("left");
  const right = at("right");
  // A side takes space only with a panel that is not hidden.
  const leftVisible = leftShown && left.some((panel) => !hiddenPanelIds.has(panel.id));
  const rightVisible = rightShown && right.some((panel) => !hiddenPanelIds.has(panel.id));
  const shownPanels = new Set(
    [...(leftVisible ? left : []), ...(rightVisible ? right : [])]
      .filter((panel) => !hiddenPanelIds.has(panel.id))
      .map((panel) => panel.id),
  );
  // A side whose panels are all hidden one by one is shown by its toggle: the panels come back.
  const toggleSide = (
    panels: readonly Registration[],
    shown: boolean,
    visible: boolean,
    setShown: (shown: boolean) => void,
  ) => {
    if (shown && !visible) {
      setHiddenPanelIds(
        (hidden) => new Set([...hidden].filter((id) => !panels.some((panel) => panel.id === id))),
      );
    } else {
      setShown(!shown);
    }
  };
  const shellClass = [
    "shell",
    leftVisible ? "" : "shell--no-left",
    rightVisible ? "" : "shell--no-right",
  ]
    .filter((name) => name !== "")
    .join(" ");

  return (
    <LayoutContractProvider navigation={navigation} shownPanels={shownPanels}>
      <div className={shellClass}>
        <header className="shell-topbar">
          <TitleBar title={title} menus={<Menus />} />
          {at("topbar").map((registration) => (
            <BarItem key={registration.id} registration={registration} />
          ))}
          <Commands />
          <div className="shell-panel-toggles">
            <PanelToggle
              side="left"
              label="Linkes Panel"
              shown={leftVisible}
              disabled={left.length === 0}
              onToggle={() => toggleSide(left, leftShown, leftVisible, setLeftShown)}
            />
            <PanelSwitches />
            <PanelToggle
              side="right"
              label="Rechtes Panel"
              shown={rightVisible}
              disabled={right.length === 0}
              onToggle={() => toggleSide(right, rightShown, rightVisible, setRightShown)}
            />
          </div>
          <Infobox />
        </header>
        <SidePanel
          className="shell-left"
          label="Linkes Panel"
          registrations={left}
          hidden={!leftVisible}
          hiddenIds={hiddenPanelIds}
          focused={focusedPanel}
        />
        <main className="shell-center">
          <Toolbar />
          <div className="shell-views">
            <Tabs
              tabs={tabs}
              active={activeTab}
              onSelect={setActiveTabId}
              onClose={closeTab}
              closed={centre.filter((tab) => closedTabIds.has(tab.id))}
              onReopen={navigation.openTab}
            />
          </div>
        </main>
        <SidePanel
          className="shell-right"
          label="Rechtes Panel"
          registrations={right}
          hidden={!rightVisible}
          hiddenIds={hiddenPanelIds}
          focused={focusedPanel}
        />
        <footer className="shell-statusbar">
          {at("statusbar").map((registration) => (
            <BarItem key={registration.id} registration={registration} />
          ))}
        </footer>
      </div>
      {dialog === undefined ? null : (
        <ModalDialog
          key={dialog.id}
          registration={dialog}
          onClosed={() => setOpenDialogId((open) => (open === dialog.id ? null : open))}
        />
      )}
    </LayoutContractProvider>
  );
}

/** `set` without `id`; `set` itself if it does not hold `id`. */
function without(set: ReadonlySet<string>, id: string): ReadonlySet<string> {
  if (!set.has(id)) {
    return set;
  }
  const rest = new Set(set);
  rest.delete(id);
  return rest;
}

/** A component in the topbar or the status bar, side by side with the others there. */
function BarItem({ registration }: { registration: Registration }) {
  return (
    <div className="shell-bar-item" role="group" aria-label={registration.title}>
      {registration.component}
    </div>
  );
}

/**
 * A toggle at the top right that hides and shows a side panel; `aria-pressed` tells
 * whether the panel is shown. The symbol is a window with the bar of that side filled
 * while the panel is shown.
 */
function PanelToggle({
  side,
  label,
  shown,
  disabled,
  onToggle,
}: {
  side: "left" | "right";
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

/**
 * A side panel: its components one below the other, each under its title. Hidden, it
 * takes no space and is not shown to screen readers, but its components stay mounted. The
 * panel `focused` names (`showPanel`) gets the focus on its first field or button.
 */
function SidePanel({
  className,
  label,
  registrations,
  hidden,
  hiddenIds,
  focused,
}: {
  className: string;
  label: string;
  registrations: readonly Registration[];
  hidden: boolean;
  /** The panels hidden one by one: they stay mounted like a hidden side. */
  hiddenIds: ReadonlySet<string>;
  focused: { readonly id: string } | null;
}) {
  return (
    <aside className={`shell-side ${className}`} aria-label={label} hidden={hidden}>
      {registrations.map((registration) => (
        <PanelSection
          key={registration.id}
          registration={registration}
          hidden={hiddenIds.has(registration.id)}
          focused={focused?.id === registration.id ? focused : null}
        />
      ))}
    </aside>
  );
}

/** What can take the focus in a panel, the first of which `showPanel` goes to. */
const FOCUSABLE = "input, select, textarea, button, [tabindex]";

function PanelSection({
  registration,
  hidden,
  focused,
}: {
  registration: Registration;
  hidden: boolean;
  focused: { readonly id: string } | null;
}) {
  const headingId = useId();
  const section = useRef<HTMLElement>(null);
  useEffect(() => {
    if (focused !== null) {
      section.current
        ?.querySelector(".shell-panel-body")
        ?.querySelector<HTMLElement>(FOCUSABLE)
        ?.focus();
    }
  }, [focused]);
  return (
    <section ref={section} className="shell-panel" aria-labelledby={headingId} hidden={hidden}>
      <h2 id={headingId} className="shell-panel-head">
        {registration.title}
      </h2>
      <div className="shell-panel-body">{registration.component}</div>
    </section>
  );
}

/** The middle: a tab per open registration, each with its ×, and the active one below. */
function Tabs({
  tabs,
  active,
  onSelect,
  onClose,
  closed,
  onReopen,
}: {
  tabs: readonly Registration[];
  active: Registration | undefined;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  closed: readonly Registration[];
  onReopen: (id: string) => void;
}) {
  const prefix = useId();
  if (active === undefined) {
    return (
      <div className="shell-empty-views">
        <p className="shell-empty">Keine View geöffnet.</p>
        <ClosedViewsList closed={closed} onOpen={onReopen} />
      </div>
    );
  }
  // By position, not by the registration's id, which may contain anything.
  const tabId = (tab: Registration) => `${prefix}-tab-${tabs.indexOf(tab)}`;
  const panelId = `${prefix}-panel`;
  return (
    <>
      <div className="shell-tabbar">
        <div className="shell-tabs" role="tablist">
          {tabs.map((tab) => (
            <div
              key={tab.id}
              className={tab === active ? "shell-tab-item shell-tab-item--active" : "shell-tab-item"}
              role="presentation"
            >
              <button
                type="button"
                id={tabId(tab)}
                className="shell-tab"
                role="tab"
                aria-selected={tab === active}
                aria-controls={tab === active ? panelId : undefined}
                onClick={() => onSelect(tab.id)}
              >
                {tab.title}
              </button>
              <button
                type="button"
                className="shell-tab-close"
                aria-label={`${tab.title} schließen`}
                title={`${tab.title} schließen`}
                onClick={() => onClose(tab.id)}
              >
                ×
              </button>
            </div>
          ))}
        </div>
        <ClosedViews closed={closed} onOpen={onReopen} />
      </div>
      <div
        key={active.id}
        id={panelId}
        className="shell-tabpanel"
        role="tabpanel"
        aria-labelledby={tabId(active)}
      >
        {active.component}
      </div>
    </>
  );
}

/**
 * The open dialog: a native `<dialog>`, shown with `showModal()`, so it lies over
 * everything and the rest cannot be used meanwhile. Escape closes it in the browser; then
 * `onClosed` tells the shell.
 */
function ModalDialog({
  registration,
  onClosed,
}: {
  registration: Registration;
  onClosed: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const headingId = useId();

  useEffect(() => {
    const element = dialog.current;
    if (element === null) {
      return;
    }
    if (!element.open) {
      element.showModal();
    }
    // Closing it before it leaves the page gives the focus back to where it was.
    return () => {
      if (element.open) {
        element.close();
      }
    };
  }, []);

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby={headingId}
      // A dialog shown again at once (React's StrictMode mounts twice) is open by the
      // time the "close" of the first time arrives.
      onClose={(event) => {
        if (!event.currentTarget.open) {
          onClosed();
        }
      }}
    >
      <h3 id={headingId} className="dialog-title">
        {registration.title}
      </h3>
      {registration.component}
    </dialog>
  );
}
