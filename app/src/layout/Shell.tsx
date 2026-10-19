import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";

import { registrationsById, type Place, type Registration } from "./contract";
import { LayoutContractProvider, type ShellNavigation } from "./LayoutContractProvider";

/**
 * The shell of M1: fulfils the layout contract with a fixed arrangement. Topbar at the
 * top, the left and the right panel beside the middle, the status bar at the bottom.
 * Several components at the same side place stand one below the other, each under its
 * title; every registration in `center` is a tab, and only the active tab is mounted. The
 * active tab is the first until another is chosen, and it stays active when tabs come or
 * go beside it; only when it goes itself, the first one is active. At most one dialog is
 * open, modally over everything.
 *
 * Every registration is placed at its preferred place. Showing and hiding panels, closing
 * tabs, the tool bar and the info box come with M4L, which replaces this shell. Throws if
 * two registrations have the same id.
 */
export function Shell({ registrations }: { registrations: readonly Registration[] }) {
  const byId = useMemo(() => registrationsById(registrations), [registrations]);
  const [openDialogId, setOpenDialogId] = useState<string | null>(null);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);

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
        setActiveTabId(id);
      },
    };
  }, []);

  const at = (place: Place) => registrations.filter((registration) => registration.place === place);
  const tabs = at("center");
  const activeTab = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  // Remembers the tab shown, so that a new first tab does not take its place.
  if (activeTab !== undefined && activeTab.id !== activeTabId) {
    setActiveTabId(activeTab.id);
  }
  const dialog = openDialogId === null ? undefined : byId.get(openDialogId);

  return (
    <LayoutContractProvider navigation={navigation}>
      <div className="shell">
        <header className="shell-topbar">
          {at("topbar").map((registration) => (
            <BarItem key={registration.id} registration={registration} />
          ))}
        </header>
        <SidePanel className="shell-left" label="Linkes Panel" registrations={at("left")} />
        <main className="shell-center">
          <Tabs tabs={tabs} active={activeTab} onSelect={setActiveTabId} />
        </main>
        <SidePanel className="shell-right" label="Rechtes Panel" registrations={at("right")} />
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

/** A component in the topbar or the status bar, side by side with the others there. */
function BarItem({ registration }: { registration: Registration }) {
  return (
    <div className="shell-bar-item" role="group" aria-label={registration.title}>
      {registration.component}
    </div>
  );
}

/** A side panel: its components one below the other, each under its title. */
function SidePanel({
  className,
  label,
  registrations,
}: {
  className: string;
  label: string;
  registrations: readonly Registration[];
}) {
  return (
    <aside className={`shell-side ${className}`} aria-label={label}>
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

/** The middle: a tab per registration, with the active one below. */
function Tabs({
  tabs,
  active,
  onSelect,
}: {
  tabs: readonly Registration[];
  active: Registration | undefined;
  onSelect: (id: string) => void;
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
          <button
            key={tab.id}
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
