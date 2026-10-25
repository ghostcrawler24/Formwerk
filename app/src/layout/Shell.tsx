import {
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactElement,
} from "react";

import { ClosedViews, ClosedViewsList } from "./ClosedViews";
import { Commands, Menus } from "./Commands";
import { Icon } from "./icons";
import { registrationsById, type Place, type Registration } from "./contract";
import { DialogRegistry } from "./DialogRegistry";
import { Infobox } from "./Infobox";
import { LayoutContractProvider, type ShellNavigation } from "./LayoutContractProvider";
import { TitleBar } from "./TitleBar";
import { Toolbar } from "./Toolbar";
import "./Shell.css";

/**
 * The shell of M4L (Minimal-Shell), which replaces the fixed shell of M1: fulfils the
 * layout contract with topbar at the top, the left and the right panel beside the middle,
 * the status bar at the bottom. Several components at the same side place stand one below
 * the other, each under its title; every registration in `center` is a tab, and only the
 * active tab is mounted. The active tab is the first until another is chosen, and it stays
 * active when tabs come or go beside it; only when it goes itself, the first one is
 * active. At most one dialog is open, modally over everything: a registration of place
 * `dialog` or one a component registers itself (`useDialog`, kept in a `DialogRegistry`).
 *
 * Every tab has a × that closes it and calls its `onClose`; the shell remembers closed tabs
 * by id, and `openTab` opens one again and makes it active. Closing the active tab makes the
 * one to its right active, without one the one to its left; without open tabs the middle
 * says „Keine View geöffnet.“ with the closed tabs listed below it. A registration that
 * comes is open; one that goes is forgotten, closed or not.
 *
 * In the title bar (#235) a toggle for each side (like VS Code) hides and shows the left and
 * the right panel, and a switch for every panel hides and shows that one. A hidden panel
 * takes no space, but its components stay mounted and keep their state. A side where a
 * panel names a `tab` has a tab strip (see `SidePanel`), and a panel registered `with`
 * another is hidden and shown together with it. A side panel without registrations takes no space either, and its toggle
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
 * bottom of the topbar, below the commands. The row is there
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
  // The dialogs the components register themselves (`useDialog`).
  const [dialogs] = useState(() => new DialogRegistry());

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
        if (!dialogs.has(id)) {
          require(id, "dialog");
        }
        setOpenDialogId(id);
      },
      closeDialog(id) {
        if (!dialogs.has(id)) {
          require(id, "dialog");
        }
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
        // The panels shown together with it (`with`) come back as well, without the focus.
        setHiddenPanelIds((hidden) => withoutAll(hidden, [id, ...togetherWith(current.current, id)]));
        setFocusedPanel({ id });
      },
      hidePanel(id) {
        require(id, "left", "right");
        const together = togetherWith(current.current, id);
        setHiddenPanelIds((hidden) => new Set([...hidden, id, ...together]));
      },
    };
  }, [dialogs]);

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
  const onDialogClosed = (id: string) => setOpenDialogId((open) => (open === id ? null : open));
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
    <LayoutContractProvider navigation={navigation} shownPanels={shownPanels} dialogs={dialogs}>
      <div className={shellClass}>
        <header className="shell-topbar">
          <TitleBar
            title={title}
            menus={<Menus />}
            panels={
              <PanelSwitchesBar
                left={left}
                right={right}
                leftVisible={leftVisible}
                rightVisible={rightVisible}
                shownPanels={shownPanels}
                onToggleSide={(side) =>
                  side === "left"
                    ? toggleSide(left, leftShown, leftVisible, setLeftShown)
                    : toggleSide(right, rightShown, rightVisible, setRightShown)
                }
                onTogglePanel={(id) =>
                  shownPanels.has(id) ? navigation.hidePanel(id) : navigation.showPanel(id)
                }
              />
            }
          />
          {at("topbar").map((registration) => (
            <BarItem key={registration.id} registration={registration} />
          ))}
          <Commands />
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
      {dialog !== undefined && dialog.place === "dialog" ? (
        <ModalDialog
          key={dialog.id}
          title={dialog.title}
          component={dialog.component}
          onClosed={() => onDialogClosed(dialog.id)}
        />
      ) : openDialogId === null ? null : (
        <RegisteredDialog
          key={openDialogId}
          id={openDialogId}
          dialogs={dialogs}
          onClosed={() => onDialogClosed(openDialogId)}
        />
      )}
    </LayoutContractProvider>
  );
}

/** The ids of the panels shown and hidden together with the panel `id` (`Registration.with`). */
function togetherWith(registrations: ReadonlyMap<string, Registration>, id: string): string[] {
  return [...registrations.values()].filter((panel) => panel.with === id).map((panel) => panel.id);
}

/** `set` without the `ids`. */
function withoutAll(set: ReadonlySet<string>, ids: readonly string[]): ReadonlySet<string> {
  return ids.reduce(without, set);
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
 * The switches for the panels in the title bar (#235), at the left side the toggle of the left
 * panel and a switch for each panel there, at the right side a switch for each panel there and
 * the toggle of the right panel; each switch has the symbol and, as its name, the title of
 * its panel, and `aria-pressed` tells whether the panel is shown.
 */
function PanelSwitchesBar({
  left,
  right,
  leftVisible,
  rightVisible,
  shownPanels,
  onToggleSide,
  onTogglePanel,
}: {
  left: readonly Registration[];
  right: readonly Registration[];
  leftVisible: boolean;
  rightVisible: boolean;
  shownPanels: ReadonlySet<string>;
  onToggleSide: (side: "left" | "right") => void;
  onTogglePanel: (id: string) => void;
}) {
  const switches = (panels: readonly Registration[]) =>
    panels.map((panel) => (
      <button
        key={panel.id}
        type="button"
        className="shell-panel-switch"
        aria-label={panel.title}
        title={`${panel.title} ein-/ausblenden`}
        aria-pressed={shownPanels.has(panel.id)}
        onClick={() => onTogglePanel(panel.id)}
      >
        <Icon name={panel.icon ?? "panel"} size={16} />
      </button>
    ));
  return (
    <div className="shell-panel-toggles" role="group" aria-label="Panels">
      <PanelToggle
        side="left"
        label="Linkes Panel"
        shown={leftVisible}
        disabled={left.length === 0}
        onToggle={() => onToggleSide("left")}
      />
      {switches(left)}
      <span className="shell-panel-toggles-gap" aria-hidden="true" />
      {switches(right)}
      <PanelToggle
        side="right"
        label="Rechtes Panel"
        shown={rightVisible}
        disabled={right.length === 0}
        onToggle={() => onToggleSide("right")}
      />
    </div>
  );
}

/** The tab of the panels that name none (`Registration.tab`). */
const OTHER_TAB = "Panels";

/**
 * A side panel: its components one below the other, each under its title. Hidden, it
 * takes no space and is not shown to screen readers, but its components stay mounted. The
 * panel `focused` names (`showPanel`) gets the focus on its first field or button.
 *
 * If a panel names a tab (`Registration.tab`, #235), the side has a tab strip: a tab for the
 * one per name, in the order the panels come in, and last a tab „Panels“ for the panels
 * without a tab. Only the panels of the chosen tab are shown, the others stay mounted; the
 * first tab is chosen until another is, and `showPanel` goes to the tab of its panel.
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
  const prefix = useId();
  const [chosen, setChosen] = useState<string | null>(null);
  // The `showPanel` already followed: its tab is chosen once, not on every render.
  const [followed, setFollowed] = useState(focused);
  const tabOf = (registration: Registration) => registration.tab ?? OTHER_TAB;
  // The named tabs in the order the panels come in, the tab „Panels“ last.
  const named = [...new Set(registrations.flatMap(({ tab }) => (tab === undefined ? [] : [tab])))];
  const tabs = registrations.some(({ tab }) => tab === undefined) ? [...named, OTHER_TAB] : named;
  const hasTabs = registrations.some((registration) => registration.tab !== undefined);
  const focusedRegistration = registrations.find((registration) => registration.id === focused?.id);
  if (focused !== followed) {
    setFollowed(focused);
    if (focusedRegistration !== undefined) {
      setChosen(tabOf(focusedRegistration));
    }
  }
  const active = chosen !== null && tabs.includes(chosen) ? chosen : tabs[0];
  const section = (registration: Registration) => (
    <PanelSection
      key={registration.id}
      registration={registration}
      hidden={hiddenIds.has(registration.id)}
      focused={focused?.id === registration.id ? focused : null}
    />
  );
  return (
    <aside className={`shell-side ${className}`} aria-label={label} hidden={hidden}>
      {hasTabs ? (
        <>
          <div className="shell-side-tabs" role="tablist" aria-label={`${label}: Tabs`}>
            {tabs.map((tab, index) => (
              <button
                key={tab}
                type="button"
                id={`${prefix}-tab-${index}`}
                className="shell-side-tab"
                role="tab"
                aria-selected={tab === active}
                aria-controls={`${prefix}-panel-${index}`}
                onClick={() => setChosen(tab)}
              >
                {tab}
              </button>
            ))}
          </div>
          {tabs.map((tab, index) => (
            <div
              key={tab}
              id={`${prefix}-panel-${index}`}
              className="shell-side-tabpanel"
              role="tabpanel"
              aria-labelledby={`${prefix}-tab-${index}`}
              hidden={tab !== active}
            >
              {registrations.filter((registration) => tabOf(registration) === tab).map(section)}
            </div>
          ))}
        </>
      ) : (
        registrations.map(section)
      )}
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
  title,
  component,
  onClosed,
}: {
  title: string;
  component: ReactElement;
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
        {title}
      </h3>
      {component}
    </dialog>
  );
}

/**
 * The open dialog `id` that a component registers itself (`useDialog`), as a
 * {@link ModalDialog}: it follows what the component registers, and while no component
 * registers it nothing is shown.
 */
function RegisteredDialog({
  id,
  dialogs,
  onClosed,
}: {
  id: string;
  dialogs: DialogRegistry;
  onClosed: () => void;
}) {
  const dialog = useSyncExternalStore(dialogs.subscribe, () => dialogs.dialog(id));
  return dialog === undefined ? null : (
    <ModalDialog title={dialog.title} component={dialog.component} onClosed={onClosed} />
  );
}
