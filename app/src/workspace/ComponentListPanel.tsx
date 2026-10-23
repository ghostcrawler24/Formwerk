import { useEffect, useMemo, useState } from "react";

import type { ComponentEntry, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { useAction, useLayoutContract } from "../layout/contract";
import { AI_CHAT_PANEL } from "./AiChatPanel";
import { componentLabel, groupComponents, type ComponentRow } from "./ComponentOrder";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";

/** The id of the panel „Bauteile“ in the layout contract. */
export const COMPONENT_LIST_PANEL = "component-list";

/** Title of the panel „Bauteile“. */
export const COMPONENT_LIST_TITLE = "Bauteile";

/**
 * The id of the panel of the KI-Chat (#217) in the layout contract: the Bauteil-Liste stands
 * above or below it. Without a registration under this id the list keeps its place.
 */
export { AI_CHAT_PANEL };

/**
 * Whether the Bauteil-Liste stands below the KI-Chat instead of above it: a setting of the
 * session, kept by the workspace and changed by the panel.
 */
export interface ComponentListPlacement {
  readonly belowChat: boolean;
  readonly setBelowChat: (belowChat: boolean) => void;
}

/**
 * `registrations` with the panel „Bauteile“ moved directly above the panel of the KI-Chat,
 * or directly below it with `belowChat`; unchanged without either of the two.
 */
export function placedNextToChat(
  registrations: readonly Registration[],
  belowChat: boolean,
): Registration[] {
  const list = registrations.find(({ id }) => id === COMPONENT_LIST_PANEL);
  const others = registrations.filter((registration) => registration !== list);
  const chat = others.findIndex(({ id }) => id === AI_CHAT_PANEL);
  if (list === undefined || chat < 0) {
    return [...registrations];
  }
  others.splice(belowChat ? chat + 1 : chat, 0, list);
  return others;
}

/**
 * The panel „Bauteile“ (#224): the components of the open project by name, else by ID, as
 * the orchestrator lists them (`componentList`, loaded anew for every new `project`), no
 * parameters. Without a selection they stand by Storey, each Subblock (window, door)
 * indented under its host; with one, the components selected in the view shown (read from
 * `targets`) stand at the top with their Subblocks, under „Auswahl“. A click on a row selects
 * that component in the view shown instead of its selection. It changes nothing in the
 * project.
 *
 * The button „Unter dem Chat“ puts the list below the KI-Chat instead of above it, for the
 * session (`placement`).
 *
 * It offers the switch „Bauteile“ among the panel switches of the topbar, which shows and
 * hides it; it has no key.
 */
export function ComponentListPanel({
  project,
  targets,
  placement,
}: {
  project: ProjectState;
  targets: SelectionTargets;
  placement: ComponentListPlacement;
}) {
  const contract = useLayoutContract();
  useAction({
    id: COMPONENT_LIST_PANEL,
    icon: "component-list",
    label: COMPONENT_LIST_TITLE,
    title: "Bauteile: Liste der Bauteile ein- und ausblenden",
    group: "command",
    panel: COMPONENT_LIST_PANEL,
    run: () => contract.showPanel(COMPONENT_LIST_PANEL),
  });
  const target = useCurrentSelectionTarget(targets);
  const entries = useComponentList(project);
  const selected = target?.ids;
  const groups = useMemo(
    () => groupComponents(entries, project.storeys, selected ?? NOTHING),
    [entries, project.storeys, selected],
  );
  const select = (entityId: string) => target?.select([entityId], "replace");

  return (
    <div className="component-list">
      <button
        type="button"
        className="btn component-list-placement"
        aria-pressed={placement.belowChat}
        onClick={() => placement.setBelowChat(!placement.belowChat)}
      >
        Unter dem Chat
      </button>
      {groups.map((group) => (
        <section key={group.key} className="component-list-group">
          <h3 className="component-list-heading">{group.title}</h3>
          <ul className="component-list-rows">
            {group.rows.map((row) => (
              <ComponentItem
                key={row.entry.id}
                row={row}
                selected={selected ?? NOTHING}
                select={select}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

const NOTHING: ReadonlySet<string> = new Set();

/** A component with the list of its Subblocks, indented under it. */
function ComponentItem({
  row,
  selected,
  select,
}: {
  row: ComponentRow;
  selected: ReadonlySet<string>;
  select: (entityId: string) => void;
}) {
  return (
    <li className="component-list-item">
      <ComponentButton entry={row.entry} selected={selected} select={select} />
      {row.subblocks.length > 0 && (
        <ul className="component-list-rows component-list-subblocks">
          {row.subblocks.map((subblock) => (
            <li key={subblock.id} className="component-list-item">
              <ComponentButton entry={subblock} selected={selected} select={select} />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** The row of one component: its name, else its ID; its ID and type as the tooltip. */
function ComponentButton({
  entry,
  selected,
  select,
}: {
  entry: ComponentEntry;
  selected: ReadonlySet<string>;
  select: (entityId: string) => void;
}) {
  return (
    <button
      type="button"
      className="component-list-row"
      aria-pressed={selected.has(entry.id)}
      title={`${entry.id} (${entry.objectType})`}
      onClick={() => select(entry.id)}
    >
      {componentLabel(entry)}
    </button>
  );
}

/**
 * The components of the open project, loaded anew whenever `project` is a new state: after
 * every change, which can add, delete or rename components.
 */
export function useComponentList(project: ProjectState): readonly ComponentEntry[] {
  const backend = useBackend();
  const [entries, setEntries] = useState<readonly ComponentEntry[]>([]);
  useEffect(() => {
    let current = true;
    void backend.componentList().then((loaded) => {
      if (current) {
        setEntries(loaded.status === "ok" ? loaded.data : []);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project]);
  return entries;
}
