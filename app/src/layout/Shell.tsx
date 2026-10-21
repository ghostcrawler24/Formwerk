import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";

import { registrationsById, type ActionIcon, type Place, type Registration } from "./contract";
import { ActionButton } from "./ActionButton";
import { Infobox } from "./Infobox";
import { LayoutContractProvider, useActions, type ShellNavigation } from "./LayoutContractProvider";

/**
 * The shell of M4L (Minimal-Shell), which replaces the fixed shell of M1: fulfils the
 * layout contract with topbar at the top, the left and the right panel beside the middle,
 * the status bar at the bottom. Several components at the same side place stand one below
 * the other, each under its title; every registration in `center` is a tab, and only the
 * active tab is mounted. The active tab is the first until another is chosen, and it stays
 * active when tabs come or go beside it; only when it goes itself, the first one is
 * active. At most one dialog is open, modally over everything.
 *
 * Every tab has a × that closes it; the shell remembers closed tabs by id, and `openTab`
 * opens one again and makes it active. Closing the active tab makes the one to its right
 * active, without one the one to its left; without open tabs the middle says „Keine View
 * geöffnet.“. A registration that comes is open; one that goes is forgotten, closed or not.
 *
 * Two toggles at the top right of the topbar (like VS Code) hide and show the left and the
 * right panel. A hidden panel takes no space, but its components stay mounted and keep
 * their state. A side panel without registrations takes no space either, and its toggle
 * is greyed out. Which panels are shown lives only in memory (saving it per user comes
 * with M4).
 *
 * Where the offered actions stand, the shell decides: those of the group `tool` as symbols
 * in a toolbar at the left edge of the middle, the other ones (commands) as buttons in the
 * topbar, after the registered components there; a command with a `menu` gets its
 * fold-out list beside the button (see `ActionButton`).
 *
 * The infobox (see `useInfobox`) sits in the topbar after the commands. When the topbar is
 * too narrow for all of it, it wraps onto a further row instead of letting parts overlap.
 *
 * Every registration is placed at its preferred place. Throws if two registrations have
 * the same id.
 */
export function Shell({ registrations }: { registrations: readonly Registration[] }) {
  const byId = useMemo(() => registrationsById(registrations), [registrations]);
  const [openDialogId, setOpenDialogId] = useState<string | null>(null);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);
  // The ids of the tabs closed with their ×, as long as they are registered.
  const [closedTabIds, setClosedTabIds] = useState<ReadonlySet<string>>(() => new Set());
  const [leftShown, setLeftShown] = useState(true);
  const [rightShown, setRightShown] = useState(true);

  // The registrations as of the last render, for the methods of the layout contract.
  const current = useRef(byId);
  useLayoutEffect(() => {
    current.current = byId;
  });
  const navigation = useMemo<ShellNavigation>(() => {
    const require = (id: string, place: Place): void => {
      const registration = current.current.get(id);
      if (registration === undefined) {
        throw new Error(`Layout contract: nothing is registered as "${id}"`);
      }
      if (registration.place !== place) {
        throw new Error(`Layout contract: "${id}" is registered for ${registration.place}, not ${place}`);
      }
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
  };
  const dialog = openDialogId === null ? undefined : byId.get(openDialogId);
  const left = at("left");
  const right = at("right");
  const leftVisible = leftShown && left.length > 0;
  const rightVisible = rightShown && right.length > 0;
  const shellClass = [
    "shell",
    leftVisible ? "" : "shell--no-left",
    rightVisible ? "" : "shell--no-right",
  ]
    .filter((name) => name !== "")
    .join(" ");

  return (
    <LayoutContractProvider navigation={navigation}>
      <div className={shellClass}>
        <header className="shell-topbar">
          {at("topbar").map((registration) => (
            <BarItem key={registration.id} registration={registration} />
          ))}
          <Commands />
          <Infobox />
          <div className="shell-panel-toggles">
            <PanelToggle
              side="left"
              label="Linkes Panel"
              shown={leftVisible}
              disabled={left.length === 0}
              onToggle={() => setLeftShown((shown) => !shown)}
            />
            <PanelToggle
              side="right"
              label="Rechtes Panel"
              shown={rightVisible}
              disabled={right.length === 0}
              onToggle={() => setRightShown((shown) => !shown)}
            />
          </div>
        </header>
        <SidePanel
          className="shell-left"
          label="Linkes Panel"
          registrations={left}
          hidden={!leftVisible}
        />
        <main className="shell-center">
          <Toolbar />
          <div className="shell-views">
            <Tabs tabs={tabs} active={activeTab} onSelect={setActiveTabId} onClose={closeTab} />
          </div>
        </main>
        <SidePanel
          className="shell-right"
          label="Rechtes Panel"
          registrations={right}
          hidden={!rightVisible}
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
 * The commands in the topbar: every offered action outside the group `tool` as a button
 * with its label, and with its fold-out list if it has a `menu`. Without commands there
 * is nothing.
 */
function Commands() {
  const commands = useActions().filter((action) => action.group !== "tool");
  if (commands.length === 0) {
    return null;
  }
  return (
    <div className="shell-commands">
      {commands.map((command) => (
        <ActionButton key={command.id} action={command} className="btn" />
      ))}
    </div>
  );
}

/**
 * The toolbar, upright at the left edge of the middle (so it stays when the left panel is
 * hidden): every offered action of the group `tool` as a symbol button, with `title` as
 * the tooltip, `label` as the accessible name and `pressed` as `aria-pressed`. A tool
 * without a symbol shows its `label`. Without tools there is no toolbar.
 */
function Toolbar() {
  const tools = useActions().filter((action) => action.group === "tool");
  if (tools.length === 0) {
    return null;
  }
  return (
    <div className="shell-toolbar" role="toolbar" aria-label="Werkzeuge" aria-orientation="vertical">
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
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true" fill="none" stroke="currentColor">
      {name === "select" ? (
        // An arrow pointer.
        <path d="M4 2.5v12l3.2-3.2 2.3 5 2-0.9-2.3-5H13.5z" strokeLinejoin="round" />
      ) : (
        // A piece of wall in plan: two parallel lines, hatched between them.
        <>
          <rect x="2.5" y="6.5" width="13" height="5" />
          <path d="M5 11.5l3-5M9 11.5l3-5M13 11.5l2.5-4.2" />
        </>
      )}
    </svg>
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
 * takes no space and is not shown to screen readers, but its components stay mounted.
 */
function SidePanel({
  className,
  label,
  registrations,
  hidden,
}: {
  className: string;
  label: string;
  registrations: readonly Registration[];
  hidden: boolean;
}) {
  return (
    <aside className={`shell-side ${className}`} aria-label={label} hidden={hidden}>
      {registrations.map((registration) => (
        <PanelSection key={registration.id} registration={registration} />
      ))}
    </aside>
  );
}

function PanelSection({ registration }: { registration: Registration }) {
  const headingId = useId();
  return (
    <section className="shell-panel" aria-labelledby={headingId}>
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
}: {
  tabs: readonly Registration[];
  active: Registration | undefined;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
}) {
  const prefix = useId();
  if (active === undefined) {
    return <p className="shell-empty">Keine View geöffnet.</p>;
  }
  // By position, not by the registration's id, which may contain anything.
  const tabId = (tab: Registration) => `${prefix}-tab-${tabs.indexOf(tab)}`;
  const panelId = `${prefix}-panel`;
  return (
    <>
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
