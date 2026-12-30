import { useEffect, useState, type ReactNode } from "react";

import { useLockReason } from "../backend/BackendContext";
import type { ProjectState, SavedViewSetting } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { UnsavedMark } from "../layout/UnsavedMark";
import { floorPlanTitle } from "./FloorPlan";
import { useNewSavedViewDialog, type CapturedView } from "./NewSavedViewDialog";
import { paperScaleText } from "./PaperScales";
import { SavedViewFields } from "./SavedViewFields";
import { savedViewOfTab, savedViewStorey, savedViewTabId } from "./SavedViews";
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
 * the Saved Views of `project` by ID, each with its saved scale and a mark while something
 * set in its tab is unsaved (#581). A click selects an entry, a
 * double click or Enter opens its tab in the middle and makes it active; the one shown now
 * (`shownTabId`) is marked. „Saved View anlegen…“ asks for a name and a scale and keeps
 * `capture`, the floor plan shown; the new Saved View is selected, not opened. Below them stand
 * the settings of the Saved View selected (#583), open or not: `onSetSavedView` shows it with
 * another one, unsaved until „Speichern“ beside them, whose answers go to `answers`.
 *
 * The tab of a Saved View is there only while it is open: `onOpenSavedView` opens it and
 * answers with the ID of its tab, `null` if the core refuses; it is shown once it is there.
 */
export function NavigatorPanel({
  project,
  shownTabId,
  capture,
  onOpenSavedView,
  onSetSavedView,
  answers,
}: {
  project: ProjectState;
  shownTabId: string | null;
  capture: Capture;
  onOpenSavedView: (savedViewId: string) => Promise<string | null>;
  onSetSavedView: (savedViewId: string, setting: SavedViewSetting) => void;
  answers: SavedViewAnswers;
}) {
  const contract = useLayoutContract();
  const locked = useLockReason();
  // The entry selected, by the ID of its tab.
  const [selected, setSelected] = useState<string | null>(null);
  const askForSavedView = useNewSavedViewDialog(answers.handleChange, (id) =>
    setSelected(savedViewTabId(id)),
  );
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
    onSelect: () => setSelected(tabId),
  });
  const highestFirst = [...project.storeys].sort((a, b) => b.elevation - a.elevation);
  const savedViews = project.savedViews ?? [];
  const selectedSavedView = selected === null ? undefined : savedViewOfTab(project, selected);
  const impossible = locked ?? ("impossible" in capture ? capture.impossible : null);
  return (
    <div className="navigator">
      <Section title="Views">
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
      </Section>
      <Section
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
                  onOpen={() => void onOpenSavedView(savedView.id).then(setOpened)}
                />
              );
            })}
          </ul>
        )}
      </Section>
      {selectedSavedView === undefined ? null : (
        <Section
          title="Einstellungen"
          action={<SavedViewHead savedView={selectedSavedView} {...answers} />}
        >
          <SavedViewFields
            project={project}
            savedView={selectedSavedView}
            onSet={(setting) => onSetSavedView(selectedSavedView.id, setting)}
          />
        </Section>
      )}
    </div>
  );
}

/** A section of the Navigator: its title with `action` beside it, and below it its entries. */
function Section({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="navigator-section" aria-label={title}>
      <div className="navigator-head">
        <h4 className="navigator-title">{title}</h4>
        {action}
      </div>
      {children}
    </section>
  );
}

/**
 * An entry: its name, and behind it the scale of a Saved View and its mark while `unsaved`. The tooltip says what it shows,
 * `title`, and how it opens; `null` for a Saved View whose View is missing, which does not open.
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
}: {
  name: string;
  scale?: string;
  unsaved?: boolean;
  title: string | null;
  selected: boolean;
  shown: boolean;
  onSelect: () => void;
  onOpen: () => void;
}) {
  const open = title === null ? undefined : onOpen;
  return (
    <li>
      <button
        type="button"
        className={title === null ? "navigator-entry navigator-entry--broken" : "navigator-entry"}
        title={
          title === null
            ? `${name}: Die View, die sie zeigt, fehlt im Projekt.`
            : `${title} (Doppelklick oder Enter öffnet)`
        }
        aria-pressed={selected}
        aria-current={shown ? "true" : undefined}
        onClick={onSelect}
        onDoubleClick={open}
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
