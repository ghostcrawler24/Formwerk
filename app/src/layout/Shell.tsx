import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type CSSProperties,
} from "react";

import { ActionProgress } from "../progress/ActionProgress";
import { ClosedViews, ClosedViewsList } from "./ClosedViews";
import { Commands, Menus } from "./Commands";
import { registrationsById, type Place, type Registration } from "./contract";
import { DialogRegistry } from "./DialogRegistry";
import { Infobox } from "./Infobox";
import { ModalDialog } from "./ModalDialog";
import { LayoutContractProvider, type ShellNavigation } from "./LayoutContractProvider";
import { PanelSwitches, PanelVisibilityProvider, usePanelVisibility } from "./PanelSwitches";
import { TitleBar } from "./TitleBar";
import { Separator } from "./Separator";
import { useStoredSize } from "./storedSize";
import { Toolbar } from "./Toolbar";
import { UnsavedMark } from "./UnsavedMark";
import { UpdateBar } from "./UpdateBar";
import "./Shell.css";

/** The width of the side panels at first, their limits and what the middle keeps, in px (#424). */
const LEFT_WIDTH = { initial: 240, min: 180, max: 480 };
const RIGHT_WIDTH = { initial: 300, min: 220, max: 560 };
const CENTER_MIN_WIDTH = 320;

/** The tab shown and the key of its component. */
interface ActiveTab {
  readonly id: string | null;
  readonly key: number;
}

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
 * comes is open; one that goes is forgotten, closed or not. A tab with an `accent` shows a mark
 * of that colour before its title (#385).
 *
 * In the title bar (#235) a toggle for each side (like VS Code) hides and shows the left and
 * the right panel, and a switch for every panel hides and shows that one (`PanelSwitches`,
 * which keeps which panels are shown, #253). A hidden panel takes no space, but its
 * components stay mounted and keep their state. A side where a panel names a `tab` has a tab
 * strip (see `SidePanel`), and a panel registered `with` another is hidden and shown together
 * with it. A side panel without registrations takes no space either, and its toggle is
 * greyed out. `showPanel` shows the side of a panel and moves the focus into it.
 *
 * The offered actions stand where `placeOf` of the layout contract puts them: the tools as
 * symbols in a toolbar at the left edge of the middle (`Toolbar`), the input aids below it in
 * the snap palette, set off by a line, the commands in the topbar after the registered
 * components there (`Commands`), the entries of the menus „Projekt“, „Attribute“ and
 * „Einstellungen“ in the title bar (`Menus`). When the topbar is too narrow for all of it, it
 * wraps onto a further row instead of letting parts overlap.
 *
 * The infobox (`Infobox`, the fields offered with `useInfobox`) has a row of its own at the
 * bottom of the topbar, below the commands, but only with fields (#430): without, e.g. with
 * „Auswahl“ and nothing selected, it takes no space and the panels and the middle lie right
 * below the commands.
 *
 * Above everything stands the title bar (`TitleBar`, #206) as the first row of the topbar:
 * logo, the menus (`Menus`, the actions that name a menu), `title` (the name of the open
 * project) and the window buttons.
 *
 * Like VS Code (#429), the row of the commands, the side panels and the middle are surfaces of
 * their own (`shell-surface`), apart with a gap, and so is the infobox while it has fields (#430);
 * the title bar and the status bar are none, and no line runs across between topbar and panels. A separator in the gap beside the middle sets the width of each visible side panel
 * (#424, see `Separator`): between the left panel and the toolbar, between the view and the
 * right panel. The widths (240 and 300 px at first, left 180 to 480, right 220 to 560) are kept
 * over a restart (`useStoredSize`), and the middle keeps at least 320 px.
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
  // The tab shown, with the key of its component: the same as long as only its id changes.
  const [{ id: activeTabId, key: activeKey }, setActive] = useState<ActiveTab>({ id: null, key: 0 });
  const setActiveTabId = useCallback(
    (id: string | null) =>
      setActive((active) => (active.id === id ? active : { id, key: active.key + 1 })),
    [],
  );
  // Which ids gave way to which (`Registration.formerIds`), as of the last render.
  const [knownFormerIds, setKnownFormerIds] = useState<ReadonlySet<string>>(() => new Set());
  // The ids of the tabs closed with their ×, as long as they are registered.
  const [closedTabIds, setClosedTabIds] = useState<ReadonlySet<string>>(() => new Set());
  const panels = usePanelVisibility(byId);
  const [leftWidth, setLeftWidth] = useStoredSize("left-panel", LEFT_WIDTH.initial);
  const [rightWidth, setRightWidth] = useStoredSize("right-panel", RIGHT_WIDTH.initial);
  const shellElement = useRef<HTMLDivElement>(null);
  const { show: showPanel, hide: hidePanel } = panels;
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
        require(id, "left", "right");
        showPanel(id);
      },
      hidePanel(id) {
        require(id, "left", "right");
        hidePanel(id);
      },
    };
  }, [dialogs, showPanel, hidePanel, setActiveTabId]);

  const at = (place: Place) => registrations.filter((registration) => registration.place === place);
  const centre = at("center");
  // A tab that got another id stays open, active or closed (`Registration.formerIds`), once: the
  // old id may be that of another tab.
  const formerIds = new Map(
    centre.flatMap(({ id, formerIds = [] }) =>
      formerIds
        .filter((former) => former !== id)
        .map((former) => [JSON.stringify([former, id]), [former, id] as const] as const),
    ),
  );
  const added = [...formerIds].filter(([key]) => !knownFormerIds.has(key));
  if (added.length > 0 || formerIds.size !== knownFormerIds.size) {
    setKnownFormerIds(new Set(formerIds.keys()));
  }
  const newIds = new Map(
    added
      .map(([, ids]) => ids)
      .filter(([former]) => former === activeTabId || closedTabIds.has(former)),
  );
  const renamed = newIds.size > 0;
  if (renamed) {
    setActive((active) => ({ ...active, id: newIds.get(active.id ?? "") ?? active.id }));
    setClosedTabIds((closed) => new Set([...closed].map((id) => newIds.get(id) ?? id)));
  }
  // A closed tab whose registration is gone is forgotten: registered again, it is open.
  const stillClosed = new Set([...closedTabIds].filter((id) => byId.get(id)?.place === "center"));
  if (!renamed && stillClosed.size !== closedTabIds.size) {
    setClosedTabIds(stillClosed);
  }
  const tabs = centre.filter((tab) => !closedTabIds.has(tab.id));
  const activeTab = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  // Remembers the tab shown, so that a new first tab does not take its place.
  if (!renamed && activeTab !== undefined && activeTab.id !== activeTabId) {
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
  // What a panel may take: its limit, and what the shell leaves besides the other panel and the
  // middle; without a layout (no width yet) there is no such bound.
  const widthMax = (limit: number, other: number) => () => {
    const room = shellElement.current?.clientWidth ?? 0;
    return room > 0 ? Math.min(limit, room - other - CENTER_MIN_WIDTH) : limit;
  };
  const leftMax = widthMax(LEFT_WIDTH.max, panels.sides.right ? rightWidth : 0);
  const rightMax = widthMax(RIGHT_WIDTH.max, panels.sides.left ? leftWidth : 0);
  const shellClass = [
    "shell",
    panels.sides.left ? "" : "shell--no-left",
    panels.sides.right ? "" : "shell--no-right",
  ]
    .filter((name) => name !== "")
    .join(" ");

  return (
    <LayoutContractProvider navigation={navigation} dialogs={dialogs}>
      <PanelVisibilityProvider value={panels}>
        <div
          className={shellClass}
          ref={shellElement}
          style={
            {
              "--shell-left-width": `${leftWidth}px`,
              "--shell-right-width": `${rightWidth}px`,
            } as CSSProperties
          }
        >
          <header className="shell-topbar">
            <TitleBar title={title} menus={<Menus />} panels={<PanelSwitches />} />
            <UpdateBar />
            <div className="shell-commandbar shell-surface">
              {at("topbar").map((registration) => (
                <BarItem key={registration.id} registration={registration} />
              ))}
              <Commands />
            </div>
            <Infobox />
          </header>
          <SidePanel
            className="shell-left"
            label="Linkes Panel"
            registrations={panels.panels.left}
            hidden={!panels.sides.left}
            hiddenIds={panels.hidden}
            focused={panels.focused}
          />
          {panels.sides.left ? (
            <Separator
              className="separator--left"
              label="Breite des linken Panels"
              size={leftWidth}
              onSize={setLeftWidth}
              min={LEFT_WIDTH.min}
              max={leftMax}
              grow="right"
              reset={LEFT_WIDTH.initial}
            />
          ) : null}
          <main className="shell-center shell-surface">
            <Toolbar />
            <div className="shell-views">
              <Tabs
                tabs={tabs}
                active={activeTab}
                activeKey={activeKey}
                onSelect={setActiveTabId}
                onClose={closeTab}
                closed={centre.filter((tab) => closedTabIds.has(tab.id))}
                onReopen={navigation.openTab}
              />
            </div>
          </main>
          {panels.sides.right ? (
            <Separator
              className="separator--right"
              label="Breite des rechten Panels"
              size={rightWidth}
              onSize={setRightWidth}
              min={RIGHT_WIDTH.min}
              max={rightMax}
              grow="left"
              reset={RIGHT_WIDTH.initial}
            />
          ) : null}
          <SidePanel
            className="shell-right"
            label="Rechtes Panel"
            registrations={panels.panels.right}
            hidden={!panels.sides.right}
            hiddenIds={panels.hidden}
            focused={panels.focused}
          />
          <footer className="shell-statusbar">
            {at("statusbar").map((registration) => (
              <BarItem key={registration.id} registration={registration} />
            ))}
          </footer>
        </div>
      </PanelVisibilityProvider>
      {dialog !== undefined && dialog.place === "dialog" ? (
        <ModalDialog
          key={dialog.id}
          title={dialog.title}
          component={dialog.component}
          onClosed={() => onDialogClosed(dialog.id)}
        />
      ) : openDialogId === null ? (
        <ActionProgress floating />
      ) : (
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
  // A panel alone in its named tab needs no head when the tab names it already (#427); the
  // title of the merge differs from its tab and stays visible.
  const alone = (registration: Registration) =>
    registration.tab !== undefined &&
    registration.tab === registration.title &&
    registrations.filter(({ tab }) => tab === registration.tab).length === 1;
  const section = (registration: Registration) => (
    <PanelSection
      key={registration.id}
      registration={registration}
      headless={alone(registration)}
      hidden={hiddenIds.has(registration.id)}
      focused={focused?.id === registration.id ? focused : null}
    />
  );
  return (
    <aside className={`shell-side shell-surface ${className}`} aria-label={label} hidden={hidden}>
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
  headless,
  hidden,
  focused,
}: {
  registration: Registration;
  /** No visible head; the region keeps its name for screen readers. */
  headless: boolean;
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
    <section
      ref={section}
      className="shell-panel"
      aria-label={headless ? registration.title : undefined}
      aria-labelledby={headless ? undefined : headingId}
      hidden={hidden}
    >
      {headless ? null : (
        <h2 id={headingId} className="shell-panel-head">
          {registration.title}
        </h2>
      )}
      <div className="shell-panel-body">{registration.component}</div>
    </section>
  );
}

/** The middle: a tab per open registration, each with its ×, and the active one below. */
function Tabs({
  tabs,
  active,
  activeKey,
  onSelect,
  onClose,
  closed,
  onReopen,
}: {
  tabs: readonly Registration[];
  active: Registration | undefined;
  /** The key of the component of `active`. */
  activeKey: number;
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
                {tab.accent === undefined ? null : (
                  <span
                    className="shell-tab-accent"
                    aria-hidden="true"
                    style={{ "--tab-accent": tab.accent } as CSSProperties}
                  />
                )}
                {tab.title}
                {tab.unsaved === true ? (
                  <>
                    {" "}
                    <UnsavedMark />
                  </>
                ) : null}
              </button>
              <button
                type="button"
                className="shell-tab-close"
                aria-label={`${tab.title} schließen`}
                title={
                  tab.unsaved === true
                    ? `${tab.title} schließen: Ungespeichertes wird verworfen`
                    : `${tab.title} schließen`
                }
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
        key={activeKey}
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
 * The open dialog `id` that a component registers itself (`useDialog`), as a
 * {@link ModalDialog}: it follows what the component registers, and while no component
 * registers it only the bar of a long action is shown, as without a dialog.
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
  return dialog === undefined ? (
    <ActionProgress floating />
  ) : (
    <ModalDialog title={dialog.title} component={dialog.component} onClosed={onClosed} />
  );
}
