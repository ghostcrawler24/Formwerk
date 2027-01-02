import { memo, useEffect, useState } from "react";

import { useLockReason } from "../backend/BackendContext";
import type { SavedViewSetting, ViewRegion } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { UnsavedMark } from "../layout/UnsavedMark";
import { useProject } from "../project/ProjectContext";
import { currentTabId } from "./BranchViews";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { floorPlanTitle } from "./FloorPlan";
import { useMovedIds } from "./MovedIds";
import { useSavedViewItems, viewItems, VIEW_MISSING } from "./NavigatorMenu";
import { NavigatorSection } from "./NavigatorSection";
import { NavigatorViewOverrides, type OverridesOf } from "./NavigatorViewOverrides";
import { useNewSavedViewDialog, type CapturedView } from "./NewSavedViewDialog";
import { paperScaleText } from "./PaperScales";
import { SavedViewFields } from "./SavedViewFields";
import {
  projectViews,
  savedViewOfTab,
  savedViewStorey,
  savedViewTabId,
  type ProjectViews,
} from "./SavedViews";
import { SavedViewHead, type SavedViewAnswers } from "./SavedViewSaving";
import { floorPlanId, floorPlanViewId } from "./StoreySwitcher";
import { THREE_D_TITLE, THREE_D_VIEW } from "./ThreeDView";
import "./NavigatorPanel.css";

/** The id and the title of the panel „Navigator“ (#580) with the layout contract. */
export const NAVIGATOR_PANEL = "navigator";
export const NAVIGATOR_TITLE = "Navigator";

/** What „Saved View anlegen…“ keeps now, or why it cannot. */
export type Capture = CapturedView | { readonly impossible: string };

/**
 * The panel „Navigator“ (#580) at the left: the section *Views* with the floor plan of each
 * Storey, the highest first as in the Storey switcher, and 3D; and the section *Saved Views* with
 * the Saved Views of the project by ID, each with its saved scale and a mark while something
 * set in its tab is unsaved (#581). A click selects an entry, a
 * double click or Enter opens its tab in the middle and makes it active; the one shown now
 * (`shownTabId`) is marked, and selected as its tab comes to the front, so that the settings below are
 * those of the plan shown. „Saved View anlegen…“ asks for a name and a scale and keeps
 * `capture`, the floor plan shown; the new Saved View is selected, not opened. The context menu of
 * an entry opens it, and renames, duplicates and deletes a Saved View (#582, see
 * {@link useSavedViewItems}). Below them stand
 * the settings of the Saved View selected (#583), open or not: `onSetSavedView` shows it with
 * another one, unsaved until „Speichern“ beside them, whose answers go to `answers`. Its region
 * is taken from the plan of its tab, as `shownRegion` gives it (#584).
 *
 * Below stands the section *View Overrides* of the View chosen last, by a click here or by its tab
 * (#592, see {@link NavigatorViewOverrides}).
 *
 * The tab of a Saved View is there only while it is open: `onOpenSavedView` opens it and
 * answers with the ID of its tab, `null` if the core refuses; it is shown once it is there.
 */
export const NavigatorPanel = memo(function NavigatorPanel({
  shownTabId,
  shownBranch,
  capture,
  onOpenSavedView,
  onSetSavedView,
  shownRegion,
  answers,
}: {
  shownTabId: string | null;
  /** The branch of the view shown if it is only to look at (#385), else `null`. */
  shownBranch: string | null;
  capture: Capture;
  onOpenSavedView: (savedViewId: string) => Promise<string | null>;
  onSetSavedView: (savedViewId: string, setting: SavedViewSetting) => Promise<void>;
  shownRegion: () => ViewRegion | null;
  answers: SavedViewAnswers;
}) {
  const contract = useLayoutContract();
  const locked = useLockReason();
  const project = useProject(projectViews);
  // The entry selected, by the ID of its tab.
  const [selected, setSelected] = useState<string | null>(null);
  // The tab of the View whose overrides the section below lists: the entry selected or the tab
  // shown, whichever came last (#592).
  const [chosen, setChosen] = useState(shownTabId);
  const [lastShown, setLastShown] = useState(shownTabId);
  // A view that got another ID (#579) stays selected, chosen and shown under the new one.
  const { justMoved } = useMovedIds(project);
  const idNow = (tabId: string | null) =>
    tabId === null ? null : currentTabId(project, justMoved, tabId);
  if (idNow(selected) !== selected) {
    setSelected(idNow(selected));
  }
  if (idNow(lastShown) !== shownTabId) {
    setLastShown(shownTabId);
    setChosen(shownTabId);
    if (shownTabId !== null) {
      setSelected(shownTabId);
    }
  } else {
    if (lastShown !== shownTabId) {
      setLastShown(shownTabId);
    }
    if (idNow(chosen) !== chosen) {
      setChosen(idNow(chosen));
    }
  }
  // Only what changes: React keeps an update with the value that is there and applies it again
  // with a later one, which would bring back the ID a merge has moved since (#579).
  const select = (tabId: string) => {
    if (tabId !== selected) {
      setSelected(tabId);
    }
    if (tabId !== chosen) {
      setChosen(tabId);
    }
  };
  const askForSavedView = useNewSavedViewDialog(answers.handleChange, (id) =>
    select(savedViewTabId(id)),
  );
  const savedViewItems = useSavedViewItems(answers.handleChange, (id) => select(savedViewTabId(id)));
  // The context menu of the entry with the tab `tabId`, at the pointer.
  const [menu, setMenu] = useState<{ tabId: string; x: number; y: number } | null>(null);
  // The tab of a Saved View just opened, shown once it is registered.
  const [opened, setOpened] = useState<string | null>(null);
  useEffect(() => {
    if (opened !== null) {
      contract.openTab(opened);
      setOpened(null);
    }
  }, [contract, opened]);

  const entryOf = (tabId: string) => ({
    selected: tabId === selected,
    shown: tabId === shownTabId,
    onSelect: () => select(tabId),
    onMenu: (x: number, y: number) => {
      select(tabId);
      setMenu({ tabId, x, y });
    },
  });
  const highestFirst = [...project.storeys].sort((a, b) => b.elevation - a.elevation);
  const savedViews = project.savedViews ?? [];
  const selectedSavedView = selected === null ? undefined : savedViewOfTab(project, selected);
  const openSavedView = (id: string) => void onOpenSavedView(id).then(setOpened);
  // The name and the items of the menu of an entry; `null` once its Saved View is gone.
  const menuOf = (tabId: string): { label: string; items: readonly ContextMenuItem[] } | null => {
    const savedView = savedViewOfTab(project, tabId);
    if (savedView !== undefined) {
      const opens = savedViewStorey(project, savedView) !== undefined;
      return {
        label: savedView.name || savedView.id,
        items: savedViewItems(savedView, opens ? () => openSavedView(savedView.id) : null),
      };
    }
    const open = () => contract.openTab(tabId);
    if (tabId === THREE_D_VIEW) {
      return { label: THREE_D_TITLE, items: viewItems(open, "Die 3D-Ansicht gehört zum Projekt") };
    }
    const storey = project.storeys.find(
      ({ id }) => floorPlanId(floorPlanViewId(project.views, id)) === tabId,
    );
    return storey === undefined
      ? null
      : {
          label: floorPlanTitle(storey),
          items: viewItems(
            open,
            `Der Grundriss gehört zum Geschoss „${storey.name}“ und wird nur mit ihm gelöscht`,
          ),
        };
  };
  // Without a View of the entry chosen, e.g. of a Saved View deleted meanwhile, that of the tab shown.
  const chosenOverrides = overridesOf(project, chosen);
  const shownMenu = menu === null ? null : menuOf(menu.tabId);
  const impossible = locked ?? ("impossible" in capture ? capture.impossible : null);
  return (
    <div className="navigator">
      <NavigatorSection title="Views">
        <ul className="navigator-list" aria-label="Views">
          {highestFirst.map((storey) => {
            const viewId = floorPlanViewId(project.views, storey.id);
            const tabId = floorPlanId(viewId);
            const name = project.views?.find(({ id }) => id === viewId)?.name || storey.name;
            return (
              <Entry
                key={tabId}
                {...entryOf(tabId)}
                name={name}
                title={floorPlanTitle(storey)}
                onOpen={() => contract.openTab(tabId)}
              />
            );
          })}
          <Entry
            {...entryOf(THREE_D_VIEW)}
            name={THREE_D_TITLE}
            title="3D-Ansicht"
            onOpen={() => contract.openTab(THREE_D_VIEW)}
          />
        </ul>
      </NavigatorSection>
      <NavigatorSection
        title="Saved Views"
        action={
          <SymbolButton
            icon="new-saved-view"
            name="Saved View anlegen…"
            size={16}
            className="navigator-action"
            impossible={impossible}
            onClick={() => {
              if (!("impossible" in capture)) {
                askForSavedView(capture);
              }
            }}
          />
        }
      >
        {savedViews.length === 0 ? (
          <p className="navigator-empty">Keine Saved Views.</p>
        ) : (
          <ul className="navigator-list" aria-label="Saved Views">
            {savedViews.map((savedView) => {
              const storey = savedViewStorey(project, savedView);
              const scale = paperScaleText(savedView.saved.scale);
              return (
                <Entry
                  key={savedView.id}
                  {...entryOf(savedViewTabId(savedView.id))}
                  name={savedView.name || savedView.id}
                  scale={scale}
                  unsaved={savedView.unsaved}
                  title={storey === undefined ? null : `${floorPlanTitle(storey)} ${scale}`}
                  onOpen={() => openSavedView(savedView.id)}
                />
              );
            })}
          </ul>
        )}
      </NavigatorSection>
      {selectedSavedView === undefined ? null : (
        <NavigatorSection
          title="Einstellungen"
          action={<SavedViewHead savedView={selectedSavedView} narrow {...answers} />}
        >
          <SavedViewFields
            project={project}
            savedView={selectedSavedView}
            shownRegion={selected === shownTabId ? shownRegion : null}
            onSet={(setting) => onSetSavedView(selectedSavedView.id, setting)}
            answers={answers}
          />
        </NavigatorSection>
      )}
      <NavigatorViewOverrides
        of={chosenOverrides ?? overridesOf(project, shownTabId) ?? NO_VIEW}
        readOnly={chosenOverrides === null || chosen === shownTabId ? shownBranch : null}
        handleChange={answers.handleChange}
      />
      {menu === null || shownMenu === null ? null : (
        <ContextMenu x={menu.x} y={menu.y} {...shownMenu} onClose={() => setMenu(null)} />
      )}
    </div>
  );
});

/** Without a view shown and an entry selected. */
const NO_VIEW: OverridesOf = { none: "Keine View gewählt." };

/**
 * The View the tab `tabId` shows, its own or that of a Saved View, on whichever branch (#592);
 * `null` for a tab that shows none, e.g. of a Saved View deleted meanwhile.
 */
function overridesOf(project: ProjectViews, tabId: string | null): OverridesOf | null {
  if (tabId === null) {
    return null;
  }
  if (tabId === THREE_D_VIEW || tabId.startsWith(`${THREE_D_VIEW}:`)) {
    return { none: "3D hat keine View Overrides." };
  }
  const viewId = savedViewOfTab(project, tabId)?.viewId;
  const view = project.views?.find(({ id }) =>
    viewId === undefined
      ? tabId === floorPlanId(id) || tabId.startsWith(`${floorPlanId(id)}:`)
      : id === viewId,
  );
  return view === undefined ? null : { view };
}

/**
 * An entry: its name, and behind it the scale of a Saved View and its mark while `unsaved`. The tooltip says what it shows,
 * `title`, and how it opens; `null` for a Saved View whose View is missing, which does not open.
 * A right click asks for its context menu there with `onMenu`.
 */
function Entry({
  name,
  scale,
  unsaved = false,
  title,
  selected,
  shown,
  onSelect,
  onOpen,
  onMenu,
}: {
  name: string;
  scale?: string;
  unsaved?: boolean;
  title: string | null;
  selected: boolean;
  shown: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onMenu: (x: number, y: number) => void;
}) {
  const open = title === null ? undefined : onOpen;
  return (
    <li>
      <button
        type="button"
        className={title === null ? "navigator-entry navigator-entry--broken" : "navigator-entry"}
        title={
          title === null
            ? `${name}: ${VIEW_MISSING}.`
            : `${title} (Doppelklick oder Enter öffnet)`
        }
        aria-pressed={selected}
        aria-current={shown ? "true" : undefined}
        onClick={onSelect}
        onDoubleClick={open}
        onContextMenu={(event) => {
          event.preventDefault();
          onMenu(event.clientX, event.clientY);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            // Enter opens instead of the click of a button, which only selects.
            event.preventDefault();
            onSelect();
            open?.();
          }
        }}
      >
        <span className="navigator-entry-name">{name}</span>
        {scale === undefined ? null : (
          <>
            {" "}
            <span className="navigator-entry-scale">{scale}</span>
          </>
        )}
        {unsaved ? (
          <>
            {" "}
            <UnsavedMark />
          </>
        ) : null}
      </button>
    </li>
  );
}
