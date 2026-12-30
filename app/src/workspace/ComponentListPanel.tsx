import { useEffect, useMemo, useState, type MouseEvent } from "react";

import type { ComponentEntry, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { AI_CHAT_PANEL } from "./AiChatPanel";
import { useBlockMoveMenu } from "./BlockMoveActions";
import { useComponentListLoader, useNestableComponents } from "./ComponentListSource";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useHostPick } from "./HostPick";
import { componentLabel, groupComponents, type ComponentRow } from "./ComponentOrder";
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
 * parameters. Without a selection they stand by Storey, each Subblock (window, door)
 * indented under its host; with one, the components selected in the view shown (read from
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
  const hostPick = useHostPick();
  const select = (entityId: string) =>
    hostPick.on ? hostPick.pick(entityId) : target?.select([entityId], "replace");
  const menuOf = useBlockMoveMenu(useNestableComponents(), handleChange);
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const openMenu = (entityId: string, event: MouseEvent) => {
    const inSelection = selected?.has(entityId) === true;
    if (hostPick.on || menuOf(new Set([entityId])).length === 0) {
      return;
    }
    event.preventDefault();
    if (!inSelection) {
      target?.select([entityId], "replace");
    }
    const items = menuOf(inSelection ? selected : new Set([entityId]));
    setMenu({ x: event.clientX, y: event.clientY, items });
  };
  const lock = (entry: ComponentEntry) =>
    void backend
      .changeAiAccess([entry.id], entry.aiAccess === "locked" ? "free" : "locked")
      .then(handleChange);
  const actions = {
    selected: selected ?? NOTHING,
    select,
    openMenu,
    lock,
    aliases: project.idAliases,
  };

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
              <ComponentItem key={row.entry.id} row={row} actions={actions} />
            ))}
          </ul>
        </section>
      ))}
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

/**
 * What every row needs: the selected IDs, selecting a component, the menu of one, its Schloss
 * and the `idAliases` of the project state, by which a row shows the Main ID (#461).
 */
interface RowActions {
  readonly selected: ReadonlySet<string>;
  readonly select: (entityId: string) => void;
  readonly openMenu: (entityId: string, event: MouseEvent) => void;
  readonly lock: (entry: ComponentEntry) => void;
  readonly aliases: ProjectState["idAliases"];
}

/** A component with the list of its Subblocks, indented under it. */
function ComponentItem({ row, actions }: { row: ComponentRow; actions: RowActions }) {
  return (
    <li className="component-list-item">
      <ComponentButton entry={row.entry} actions={actions} />
      {row.subblocks.length > 0 && (
        <ul className="component-list-rows component-list-subblocks">
          {row.subblocks.map((subblock) => (
            <li key={subblock.id} className="component-list-item">
              <ComponentButton entry={subblock} actions={actions} />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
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
      <ComponentQuantities entry={entry} />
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
function ComponentQuantities({ entry }: { entry: ComponentEntry }) {
  const [open, setOpen] = useState(false);
  const quantities = entry.quantities;
  if (quantities !== undefined && quantities !== null && quantities.roughArea !== undefined) {
    return <OpeningQuantities entry={entry} quantities={quantities} open={open} setOpen={setOpen} />;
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
        onClick={() => setOpen((shown) => !shown)}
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
  setOpen,
}: {
  entry: ComponentEntry;
  quantities: Partial<Record<string, number>>;
  open: boolean;
  setOpen: (open: (shown: boolean) => boolean) => void;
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
        onClick={() => setOpen((shown) => !shown)}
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
