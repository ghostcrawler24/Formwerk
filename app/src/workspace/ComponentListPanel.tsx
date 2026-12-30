import { defaultRangeExtractor, useVirtualizer, type Range } from "@tanstack/react-virtual";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type FocusEvent,
  type MouseEvent,
  type ReactNode,
} from "react";

import type { ComponentEntry, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { AI_CHAT_PANEL } from "./AiChatPanel";
import { useBlockMoveMenu } from "./BlockMoveActions";
import {
  listRows,
  nestRows,
  withHosts,
  type ComponentLine,
  type Nested,
} from "./ComponentListRows";
import {
  useComponentListLoader,
  useDetailComponents,
  useNestableComponents,
} from "./ComponentListSource";
import { useDetailMenu } from "./DetailActions";
import { componentLabel, groupComponents, type ComponentGroup } from "./ComponentOrder";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useHostPick } from "./HostPick";
import type { ChangeHandler } from "./Changes";
import { shownId } from "./IdAliases";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import "./ComponentListPanel.css";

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
 * the orchestrator lists them (`componentList`, loaded anew for every new state of the project), no
 * parameters. Without a selection they stand by Storey, each Subblock indented under its host, at
 * every depth (#641); with one, the components selected in the view shown (read from
 * `targets`) stand at the top with their Subblocks, under „Auswahl“. A click on a row selects
 * that component in the view shown instead of its selection; while a host is being chosen for
 * „In Block aufnehmen“ (#642), it names that host. A right click on a Freiform or an Objekt,
 * which no view draws, opens a menu with „In Block aufnehmen“ and „Aus Block lösen“ for the
 * whole selection if the row is in it, else for this one, which it selects.
 *
 * The Schloss of each row („Für KI gesperrt: <Name> (<ID>)“, or „Für KI gesperrt: <ID>“
 * without a name; pressed while locked) switches the AI
 * Access of its component (#225), as the Undo Step „Für KI sperren“ or „Für KI freigeben“,
 * whose answer goes to `handleChange`, like that of the menu.
 *
 * Only the visible rows are in the DOM (#626), with the row that has the focus and the rows
 * beside it, and for each row the heading of its group and all its hosts; each
 * row says its level and its position in its list. A selection that does not come from a click
 * in the list scrolls its first component into view, with the head of the group „Auswahl“ where
 * both fit.
 *
 * The button „Unter dem Chat“ puts the list below the KI-Chat instead of above it, for the
 * session (`placement`).
 *
 * Its switch „Bauteile“ stands in the title bar with those of the other panels (#235), without
 * a key.
 */
export function ComponentListPanel({
  project,
  targets,
  placement,
  handleChange,
}: {
  project: ProjectState;
  targets: SelectionTargets;
  placement: ComponentListPlacement;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const target = useCurrentSelectionTarget(targets);
  const entries = useComponentList();
  const selected = target?.ids;
  const groups = useMemo(
    () => groupComponents(entries, project.storeys, selected ?? NOTHING),
    [entries, project.storeys, selected],
  );
  const rows = useMemo(() => listRows(groups), [groups]);

  // The row with the focus, by its key.
  const [focused, setFocused] = useState<string | null>(null);
  // The components whose quantities are open: kept here, a row scrolled away is gone.
  const [open, setOpen] = useState<ReadonlySet<string>>(NOTHING);
  const scroller = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  // Where the list begins below the button: the virtualizer counts from the top of the scroller.
  const [listTop, setListTop] = useState(0);
  useLayoutEffect(() => {
    // jsdom lays nothing out.
    setListTop(list.current?.offsetTop ?? 0);
  });

  const withContext = useCallback(
    (range: Range) => {
      const shown = new Set(defaultRangeExtractor(range));
      const at = focused === null ? -1 : rows.findIndex((row) => row.key === focused);
      if (at >= 0) {
        for (const index of [at - 1, at, at + 1]) {
          if (index >= 0 && index < rows.length) {
            shown.add(index);
          }
        }
      }
      return withHosts(shown, rows);
    },
    [rows, focused],
  );
  const estimate = (index: number) =>
    rows[index]?.kind === "heading" ? HEADING_HEIGHT : ROW_HEIGHT;
  const virtualizer = useVirtualizer<HTMLDivElement, HTMLDivElement>({
    count: rows.length,
    getScrollElement: () => scroller.current,
    getItemKey: (index) => rows[index].key,
    estimateSize: estimate,
    // Where nothing is laid out (jsdom, a hidden panel), a row keeps its estimated height.
    measureElement: (element, entry, instance) =>
      Math.round(entry?.borderBoxSize?.[0]?.blockSize ?? element.offsetHeight) ||
      estimate(instance.indexFromElement(element)),
    overscan: 5,
    scrollMargin: listTop,
    rangeExtractor: withContext,
    useFlushSync: false,
  });

  // A selection made in the model brings its rows, at the top of the list, into view.
  const fromList = useRef<string | null>(null);
  const followed = useRef("");
  const visible = (virtualizer.scrollRect?.height ?? 0) > 0;
  const selection = [...(selected ?? NOTHING)].sort().join(" ");
  useEffect(() => {
    if (selection === followed.current) {
      return;
    }
    // Hidden, e.g. behind another tab, nothing scrolls: once it is shown again.
    if (!visible) {
      return;
    }
    // The list may not have the selected components yet.
    if (selection !== "" && groups[0]?.key !== "selection") {
      return;
    }
    followed.current = selection;
    if (selection !== "" && selection !== fromList.current) {
      const first = rows.findIndex((row) => row.kind === "component" && selected?.has(row.entry.id));
      // How far the list must scroll at least to show the end of that row.
      const [least] = virtualizer.getOffsetForIndex(first, "end") ?? [0];
      if (least > 0) {
        virtualizer.scrollToIndex(first, { align: "center" });
      } else {
        virtualizer.scrollToIndex(0);
      }
    }
    fromList.current = null;
  }, [selection, selected, visible, groups, rows, virtualizer]);

  const selectRow = (entityId: string) => {
    fromList.current = entityId;
    target?.select([entityId], "replace");
  };
  const hostPick = useHostPick();
  const select = (entityId: string) =>
    hostPick.on ? hostPick.pick(entityId) : selectRow(entityId);
  const menuOf = useBlockMoveMenu(useNestableComponents(), handleChange);
  // „Detail fördern“ and „Detail zurücknehmen“ (#647) at a window, a door or a promoted detail.
  const detailMenuOf = useDetailMenu(useDetailComponents(), handleChange, (entityIds) =>
    target?.selectNew?.(entityIds),
  );
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const openMenu = (entityId: string, event: MouseEvent) => {
    const inSelection = selected?.has(entityId) === true;
    if (hostPick.on) {
      return;
    }
    const ids = inSelection ? selected : new Set([entityId]);
    const own = menuOf(new Set([entityId])).length === 0 ? null : menuOf(ids);
    const details = detailMenuOf(new Set([entityId])) === null ? null : detailMenuOf(ids);
    if (own === null && details === null) {
      return;
    }
    event.preventDefault();
    if (!inSelection) {
      selectRow(entityId);
    }
    const at = { x: event.clientX, y: event.clientY };
    if (details === null) {
      setMenu({ ...at, items: own ?? [] });
    } else {
      void details.then((items) => {
        const all = [...items, ...(own ?? [])];
        setMenu(all.length === 0 ? null : { ...at, items: all });
      });
    }
  };
  const lock = (entry: ComponentEntry) =>
    void backend
      .changeAiAccess([entry.id], entry.aiAccess === "locked" ? "free" : "locked")
      .then(handleChange);
  const toggle = (entityId: string) =>
    setOpen((current) => {
      const next = new Set(current);
      if (!next.delete(entityId)) {
        next.add(entityId);
      }
      return next;
    });
  const actions: RowActions = {
    selected: selected ?? NOTHING,
    select,
    openMenu,
    lock,
    aliases: project.idAliases,
    open,
    toggle,
  };

  const onFocus = (event: FocusEvent) => {
    const index = (event.target as HTMLElement).closest("[data-index]")?.getAttribute("data-index");
    setFocused(index == null ? null : (rows[Number(index)]?.key ?? null));
  };
  const onBlur = (event: FocusEvent) => {
    if (!event.currentTarget.contains(event.relatedTarget)) {
      setFocused(null);
    }
  };

  // The rows that are in the DOM, again in their groups and under their hosts. Each stands as
  // far below the one before it as the rows left out between them are high.
  const sections: { group: ComponentGroup; above: number; lines: ShownLine[] }[] = [];
  let end = listTop;
  for (const { index, start, end: itemEnd } of virtualizer.getVirtualItems()) {
    const row = rows[index];
    const above = Math.max(start - end, 0);
    end = itemEnd;
    if (row.kind === "heading") {
      sections.push({ group: row.group, above, lines: [] });
    } else {
      sections.at(-1)?.lines.push({ row, index, above, depth: row.depth });
    }
  }
  const below = Math.max(listTop + virtualizer.getTotalSize() - end, 0);

  const measured = (index: number, content: ReactNode) => (
    <div ref={virtualizer.measureElement} data-index={index} className="component-list-measured">
      {content}
    </div>
  );
  const renderItem = ({ row, index, above, subblocks }: Nested<ShownLine>): ReactNode => (
    <li
      key={row.entry.id}
      className="component-list-item"
      style={{ paddingTop: above }}
      aria-level={row.depth + 1}
      aria-posinset={row.position}
      aria-setsize={row.count}
    >
      {measured(
        index,
        <ComponentButton entry={row.entry} actions={actions} />,
      )}
      {subblocks.length > 0 && (
        <ul className="component-list-rows component-list-subblocks">
          {subblocks.map(renderItem)}
        </ul>
      )}
    </li>
  );

  return (
    <div ref={scroller} className="component-list" onFocus={onFocus} onBlur={onBlur}>
      <button
        type="button"
        className="btn component-list-placement"
        aria-pressed={placement.belowChat}
        onClick={() => placement.setBelowChat(!placement.belowChat)}
      >
        Unter dem Chat
      </button>
      <div ref={list} style={{ paddingBottom: below }}>
        {sections.map(({ group, above, lines }) => (
          <section key={group.key} className="component-list-group" style={{ paddingTop: above }}>
            {measured(
              rows.findIndex((row) => row.kind === "heading" && row.group === group),
              <h3 className="component-list-heading">{group.title}</h3>,
            )}
            <ul className="component-list-rows">{nestRows(lines).map(renderItem)}</ul>
          </section>
        ))}
      </div>
      {menu !== null && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
    </div>
  );
}

/** The context menu of a row, at the pointer. */
interface OpenMenu {
  readonly x: number;
  readonly y: number;
  readonly items: readonly ContextMenuItem[];
}

const NOTHING: ReadonlySet<string> = new Set();

/** The estimated heights of a row and of the heading of a group, in px, until measured. */
const ROW_HEIGHT = 26;
const HEADING_HEIGHT = 24;

/** A component in the DOM. */
interface ShownLine {
  readonly row: ComponentLine;
  readonly index: number;
  /** The height of the rows left out above it, in px. */
  readonly above: number;
  readonly depth: number;
}

/**
 * What every row needs: the selected IDs, selecting a component, the menu of one, its Schloss,
 * the `idAliases` of the project state, by which a row shows the Main ID (#461), and which
 * quantities are open.
 */
interface RowActions {
  readonly selected: ReadonlySet<string>;
  readonly select: (entityId: string) => void;
  readonly openMenu: (entityId: string, event: MouseEvent) => void;
  readonly lock: (entry: ComponentEntry) => void;
  readonly aliases: ProjectState["idAliases"];
  readonly open: ReadonlySet<string>;
  readonly toggle: (entityId: string) => void;
}

/**
 * The row of one component: its name, else its ID, with its ID and type as the tooltip; then
 * its Schloss, pressed while the component is locked for the AI. The ID is the Main ID once the
 * component has one, also in a branch not updated yet, whose records still have the Branch ID:
 * the tooltip says „im Branch noch …“ (#461), and a click selects the component of the branch.
 */
function ComponentButton({ entry, actions }: { entry: ComponentEntry; actions: RowActions }) {
  const id = shownId(actions.aliases, entry.id);
  const name = componentLabel({ ...entry, id: id.shown });
  // Names repeat (a new wall is „Wand“): with its ID the Schloss is unique.
  const label = `Für KI gesperrt: ${name === id.shown ? name : `${name} (${id.shown})`}`;
  const title = `${id.shown} (${entry.objectType})`;
  return (
    <>
      <div className="component-list-line">
        <button
          type="button"
          className="component-list-row"
          aria-pressed={actions.selected.has(entry.id)}
          title={id.tooltip === null ? title : `${title} · ${id.tooltip}`}
          onClick={() => actions.select(entry.id)}
          onContextMenu={(event) => actions.openMenu(entry.id, event)}
        >
          {name}
        </button>
        <button
          type="button"
          className="component-list-lock"
          aria-label={label}
          title={label}
          aria-pressed={entry.aiAccess === "locked"}
          onClick={() => actions.lock(entry)}
        >
          <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
            <rect x="2.5" y="6" width="9" height="6.5" rx="1" fill="none" stroke="currentColor" />
            <path d="M4.5 6V4.2a2.5 2.5 0 0 1 5 0V6" fill="none" stroke="currentColor" />
          </svg>
        </button>
      </div>
      <ComponentQuantities
        entry={entry}
        open={actions.open.has(entry.id)}
        toggle={() => actions.toggle(entry.id)}
      />
    </>
  );
}

/** The quantities of a slab in the list, in their order, with the unit of each (#318). */
const SLAB_QUANTITIES: readonly (readonly [key: string, label: string, unit: string])[] = [
  ["areaGross", "Fläche brutto", "m²"],
  ["areaNet", "Fläche netto", "m²"],
  ["perimeter", "Umfang", "m"],
  ["edgeArea", "Kantenfläche", "m²"],
  ["volumeNet", "Volumen netto", "m³"],
];

/**
 * The quantities of a component under its row (#318): of a slab its net area and its net
 * volume, as the core derives them (`areaNet`, `volumeNet`), as a button that opens all of
 * them (US 68/69): the areas, the perimeter, the edge area, the net volume and the area and
 * volume of each layer (`layer<n>Area`, `layer<n>Volume`, from the top). Nothing for a
 * component without.
 */
function ComponentQuantities({
  entry,
  open,
  toggle,
}: {
  entry: ComponentEntry;
  open: boolean;
  toggle: () => void;
}) {
  const quantities = entry.quantities;
  if (quantities !== undefined && quantities !== null && quantities.roughArea !== undefined) {
    return <OpeningQuantities entry={entry} quantities={quantities} open={open} toggle={toggle} />;
  }
  const area = quantities?.areaNet;
  const volume = quantities?.volumeNet;
  if (quantities === undefined || quantities === null || area === undefined || volume === undefined) {
    return null;
  }
  const layers: [string, string][] = [];
  for (let n = 1; quantities[`layer${n}Area`] !== undefined; n += 1) {
    const layerVolume = quantities[`layer${n}Volume`];
    layers.push([
      `Schicht ${n}`,
      `Fläche ${formatQuantity(quantities[`layer${n}Area`] ?? 0)} m²` +
        (layerVolume === undefined ? "" : ` · Volumen ${formatQuantity(layerVolume)} m³`),
    ]);
  }
  const lines: [string, string][] = [
    ...SLAB_QUANTITIES.flatMap(([key, label, unit]): [string, string][] => {
      const value = quantities[key];
      return value === undefined ? [] : [[label, `${formatQuantity(value)} ${unit}`]];
    }),
    ...layers,
  ];
  return (
    <>
      <button
        type="button"
        className="component-list-quantities"
        title={`${entry.id}: Fläche netto, Volumen`}
        aria-expanded={open}
        onClick={toggle}
      >
        Fläche netto {formatQuantity(area)} m² · Volumen {formatQuantity(volume)} m³
      </button>
      {open ? (
        <dl className="component-list-quantity-list">
          {lines.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      ) : null}
    </>
  );
}

/**
 * The quantities of a window or a door (#349), as the core derives them: the rough size and
 * area, the frame size, the glass area and frame share, the clear size (of a door) and the
 * areas of the reveal. The line under the row names the rough area and the glass area; the
 * button opens all of them.
 */
function OpeningQuantities({
  entry,
  quantities,
  open,
  toggle,
}: {
  entry: ComponentEntry;
  quantities: Partial<Record<string, number>>;
  open: boolean;
  toggle: () => void;
}) {
  const size = (width: string, height: string): string | undefined => {
    const [w, h] = [quantities[width], quantities[height]];
    return w === undefined || h === undefined
      ? undefined
      : `${formatQuantity(w)} × ${formatQuantity(h)} m`;
  };
  const area = (key: string): string | undefined => {
    const value = quantities[key];
    return value === undefined ? undefined : `${formatQuantity(value)} m²`;
  };
  const share = quantities.frameShare;
  const lines: [string, string | undefined][] = [
    ["Rohbaumaß", size("roughWidth", "roughHeight")],
    ["Rohbaufläche", area("roughArea")],
    ["Rahmenmaß", size("frameWidth", "frameHeight")],
    ["Lichtes Maß", size("clearWidth", "clearHeight")],
    ["Glasfläche", area("glassArea")],
    [
      "Rahmenanteil",
      share === undefined
        ? undefined
        : `${(share * 100).toLocaleString("de-DE", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} %`,
    ],
    ["Laibung innen", area("revealAreaInterior")],
    ["Laibung außen", area("revealAreaExterior")],
  ];
  return (
    <>
      <button
        type="button"
        className="component-list-quantities"
        title={`${entry.id}: Rohbaufläche, Glasfläche`}
        aria-expanded={open}
        onClick={toggle}
      >
        Rohbaufläche {area("roughArea")} · Glasfläche {area("glassArea") ?? "–"}
      </button>
      {open ? (
        <dl className="component-list-quantity-list">
          {lines.flatMap(([label, value]) =>
            value === undefined
              ? []
              : [
                  <div key={label}>
                    <dt>{label}</dt>
                    <dd>{value}</dd>
                  </div>,
                ],
          )}
        </dl>
      ) : null}
    </>
  );
}

/** A quantity with two decimals, in German notation. */
function formatQuantity(value: number): string {
  return value.toLocaleString("de-DE", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

/**
 * The components of the open project, loaded anew whenever it has a new state: after every
 * change, which can add, delete or rename components.
 */
export function useComponentList(): readonly ComponentEntry[] {
  const loadComponents = useComponentListLoader();
  const [entries, setEntries] = useState<readonly ComponentEntry[]>([]);
  useEffect(() => {
    let current = true;
    void loadComponents().then((loaded) => {
      if (current) {
        setEntries(loaded.status === "ok" ? loaded.data : []);
      }
    });
    return () => {
      current = false;
    };
  }, [loadComponents]);
  return entries;
}
