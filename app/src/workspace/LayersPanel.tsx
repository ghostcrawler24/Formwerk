import { useEffect, useRef, useState, type CSSProperties } from "react";

import type { CadAttributeEdit, ChangeStatus, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useLayoutContract } from "../layout/contract";
import { activeLayerOf, type ActiveLayerMarking } from "./ActiveLayer";
import { ATTRIBUTE_EDITORS } from "./AttributeEditor";
import type { ChangeHandler } from "./Changes";
import { useCadAttributes } from "./FindSelectPanel";
import { LayerCombinations } from "./LayerCombinations";
import {
  folderSwitchEdits,
  layersIn,
  layerTree,
  panelLayers,
  switchEdits,
  switchState,
  type LayerFolder,
  type LayerSwitch,
  type PanelLayer,
  type SwitchState,
} from "./LayerTree";
import "./LayersPanel.css";

/** The id of the panel „Ebenen“ in the layout contract. */
export const LAYERS_PANEL = "layers";

/** Title of the panel „Ebenen“. */
export const LAYERS_TITLE = "Ebenen";

/** The Undo Step of a switch or a Verschneidungsgruppe changed in the panel. */
const CHANGE_LAYER = "Layer ändern";

/** The Undo Step of „Alle Layer einblenden“. */
const SHOW_ALL_LAYERS = "Alle Layer einblenden";

/** The dialog of the Layer editor, which a double click opens. */
const LAYER_EDITOR = ATTRIBUTE_EDITORS.find((editor) => editor.kind === "layer")?.id ?? "";

/**
 * The panel „Ebenen“ (#174), like the Ebenen palette of Archicad: the Layers of the project
 * in their folders as a tree (folders first, each by name; a folder folds in and out), each
 * with the switches Auge (sichtbar), Schloss (gesperrt) and Drahtmodell and its
 * Verschneidungsgruppe as a number. A click on a switch, or Enter in the number (also
 * leaving it), changes its Layer at once as „Attribute ändern“ under the Undo Step „Layer
 * ändern“; a number that is no whole number of at least 0 marks the field and sends nothing,
 * Escape gives it its value back. The switches Auge and Schloss of a folder show whether its
 * Layers, those of its subfolders too, are all on, all off or `mixed`; a click switches all
 * of them off if all are on, otherwise on, in one change with an edit per Layer that changes.
 * „Alle Layer einblenden“ shows every hidden Layer as the Undo Step of that name, greyed out
 * while all are shown. A double click on a Layer opens the Layer editor on it, after telling
 * `onEditLayer` which.
 *
 * The Layers come from `cadAttributes`, loaded anew with every new `project`, so the panel
 * follows every change, Rückgängig and Wiederholen; each answer of the core goes to
 * `handleChange`. While the core works on one change, another click sends nothing.
 *
 * It offers the command „Ebenen“ in the menu „Attribute“, which shows the panel (and its
 * side, if hidden) and goes to its first button. The Layer Combinations (#176) come as a
 * part of their own below the tree.
 *
 * While the switch „Neue Bauteile auf die aktive Ebene“ of the Arbeitsumgebung is on
 * (`activeLayer`, #177), each Layer has a marking before its name, pressed at the active
 * Layer: the one chosen, or without one the first Layer of the project. A click on the
 * marking of another Layer makes it active, for the session; it goes neither to the backend
 * nor into the history. With the switch off, no Layer is marked.
 */
export function LayersPanel({
  project,
  handleChange,
  onEditLayer,
  activeLayer,
}: {
  project: ProjectState;
  handleChange: ChangeHandler;
  onEditLayer: (layerId: string) => void;
  /**
   * The marking of the active Layer (#177) while the switch „Neue Bauteile auf die aktive
   * Ebene“ is on; `null` with it off, then no Layer is marked.
   */
  activeLayer: ActiveLayerMarking | null;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  useAction({
    id: LAYERS_PANEL,
    label: LAYERS_TITLE,
    menu: "attributes",
    title: "Ebenen: Layer in Ordnern ein- und ausblenden, sperren, als Drahtmodell",
    run: () => contract.showPanel(LAYERS_PANEL),
  });
  const attributes = useCadAttributes(project);
  const layers = panelLayers(attributes.find((list) => list.kind === "layer"));
  const active: ActiveRow | null =
    activeLayer === null
      ? null
      : {
          id: activeLayerOf(
            activeLayer.chosen,
            layers.map((layer) => layer.id),
          ),
          choose: activeLayer.choose,
        };
  const sending = useRef(false);

  /** Sends `edits` as „Attribute ändern“ named `stepName`; gives the status of the change. */
  async function send(edits: CadAttributeEdit[], stepName: string): Promise<ChangeStatus | null> {
    if (sending.current || edits.length === 0) {
      return null;
    }
    sending.current = true;
    try {
      return handleChange(await backend.changeCadAttributes(edits, stepName));
    } finally {
      sending.current = false;
    }
  }

  return (
    <div className="layers-panel">
      <ul className="layer-tree" role="tree" aria-label="Layer">
        <FolderContents
          folder={layerTree(layers)}
          layers={layers}
          depth={0}
          send={(edits) => send(edits, CHANGE_LAYER)}
          onEdit={(layerId) => {
            onEditLayer(layerId);
            contract.openDialog(LAYER_EDITOR);
          }}
          active={active}
        />
      </ul>
      <div className="layers-buttons">
        <button
          type="button"
          className="btn"
          disabled={layers.every((layer) => layer.visible)}
          onClick={() => void send(switchEdits(layers, "visible", true), SHOW_ALL_LAYERS)}
        >
          Alle Layer einblenden
        </button>
      </div>
      <LayerCombinations
        list={attributes.find((list) => list.kind === "layerCombination")}
        layers={layers}
        send={send}
      />
    </div>
  );
}

/**
 * What the rows of the tree get: all Layers, how to send a change and to edit a Layer, and
 * the active Layer to mark (`null` while the option is off).
 */
interface RowProps {
  readonly layers: readonly PanelLayer[];
  readonly depth: number;
  readonly send: (edits: CadAttributeEdit[]) => Promise<ChangeStatus | null>;
  readonly onEdit: (layerId: string) => void;
  readonly active: ActiveRow | null;
}

/** The active Layer (#177) as the rows mark it, and how a click makes another one active. */
interface ActiveRow {
  readonly id: string | null;
  readonly choose: (layerId: string) => void;
}

/** The subfolders of `folder`, then its Layers, as items of the tree. */
function FolderContents({ folder, ...props }: RowProps & { readonly folder: LayerFolder }) {
  return (
    <>
      {folder.folders.map((child) => (
        <FolderItem key={child.path} folder={child} {...props} />
      ))}
      {folder.layers.map((layer) => (
        <LayerItem key={layer.id} layer={layer} {...props} />
      ))}
    </>
  );
}

/** A folder: its name to fold it in and out, Auge and Schloss for all its Layers. */
function FolderItem({
  folder,
  layers,
  depth,
  send,
  onEdit,
  active,
}: RowProps & { folder: LayerFolder }) {
  const [expanded, setExpanded] = useState(true);
  const members = layersIn(layers, folder.path);
  const label = `Ordner ${folder.name}`;
  return (
    <li role="treeitem" aria-label={folder.name} aria-expanded={expanded}>
      <div className="layer-row" style={depthStyle(depth)}>
        <button
          type="button"
          className="layer-folder"
          aria-label={label}
          aria-expanded={expanded}
          onClick={() => setExpanded((open) => !open)}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d={expanded ? "M1 3l4 4 4-4" : "M3 1l4 4-4 4"} fill="none" stroke="currentColor" />
          </svg>
          <span className="layer-name">{folder.name}</span>
        </button>
        {(["visible", "locked"] as const).map((switch_) => (
          <SwitchButton
            key={switch_}
            switch_={switch_}
            owner={label}
            state={switchState(members, switch_)}
            onClick={() => void send(folderSwitchEdits(members, switch_))}
          />
        ))}
      </div>
      {expanded ? (
        <ul role="group">
          <FolderContents
            folder={folder}
            layers={layers}
            depth={depth + 1}
            send={send}
            onEdit={onEdit}
            active={active}
          />
        </ul>
      ) : null}
    </li>
  );
}

/**
 * A Layer: its name, the three switches and the Verschneidungsgruppe; while the option is on,
 * before the name the marking of the active Layer (#177).
 */
function LayerItem({ layer, depth, send, onEdit, active }: RowProps & { layer: PanelLayer }) {
  const switches: readonly LayerSwitch[] = ["visible", "locked", "wireframe"];
  return (
    <li
      role="treeitem"
      aria-label={layer.name}
      onDoubleClick={(event) => {
        // A double click on a switch or in the number is two clicks there, no more.
        if (!(event.target as HTMLElement).closest("button, input")) {
          onEdit(layer.id);
        }
      }}
    >
      <div
        className={active === null ? "layer-row" : "layer-row layer-row--active-marking"}
        style={depthStyle(depth)}
      >
        {active === null ? null : (
          <ActiveMarking layer={layer} active={active.id === layer.id} choose={active.choose} />
        )}
        <span className="layer-name" title="Doppelklick: im Layer-Editor bearbeiten">
          {layer.name}
        </span>
        {switches.map((switch_) => (
          <SwitchButton
            key={switch_}
            switch_={switch_}
            owner={layer.name}
            state={layer[switch_]}
            onClick={() => void send(switchEdits([layer], switch_, !layer[switch_]))}
          />
        ))}
        <GroupField layer={layer} send={send} />
      </div>
    </li>
  );
}

/**
 * The marking of the active Layer at `layer` (#177), `aria-pressed` whether it is the active
 * one; a click on it makes it the active Layer, for the session and without the backend.
 */
function ActiveMarking({
  layer,
  active,
  choose,
}: {
  layer: PanelLayer;
  active: boolean;
  choose: (layerId: string) => void;
}) {
  return (
    <button
      type="button"
      className="layer-active"
      aria-label={`Aktive Ebene: ${layer.name}`}
      title={active ? "Aktive Ebene: neue Bauteile kommen hierher" : "Zur aktiven Ebene machen"}
      aria-pressed={active}
      onClick={() => choose(layer.id)}
    >
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <circle
          cx="5"
          cy="5"
          r="3.5"
          fill={active ? "currentColor" : "none"}
          stroke="currentColor"
          strokeWidth="1.2"
        />
      </svg>
    </button>
  );
}

/** What each switch is called, before the name of its Layer or folder. */
const SWITCH_LABELS: Readonly<Record<LayerSwitch, string>> = {
  visible: "Sichtbar",
  locked: "Gesperrt",
  wireframe: "Drahtmodell",
};

/** A switch of a Layer or folder `owner`, `aria-pressed` its state. */
function SwitchButton({
  switch_,
  owner,
  state,
  onClick,
}: {
  switch_: LayerSwitch;
  owner: string;
  state: SwitchState;
  onClick: () => void;
}) {
  const label = `${SWITCH_LABELS[switch_]}: ${owner}`;
  return (
    <button
      type="button"
      className={`layer-switch layer-switch--${switch_}`}
      aria-label={label}
      title={label}
      aria-pressed={state}
      onClick={onClick}
    >
      <SwitchIcon switch_={switch_} />
    </button>
  );
}

/** The symbol of a switch: an eye, a lock, a cube of edges. */
function SwitchIcon({ switch_ }: { switch_: LayerSwitch }) {
  const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 1.2 } as const;
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      {switch_ === "visible" ? (
        <>
          <path d="M1 7c1.6-2.8 3.6-4.2 6-4.2s4.4 1.4 6 4.2c-1.6 2.8-3.6 4.2-6 4.2S2.6 9.8 1 7z" {...stroke} />
          <circle cx="7" cy="7" r="1.9" {...stroke} />
        </>
      ) : switch_ === "locked" ? (
        <>
          <rect x="2.5" y="6" width="9" height="6.5" rx="1" {...stroke} />
          <path d="M4.5 6V4.2a2.5 2.5 0 0 1 5 0V6" {...stroke} />
        </>
      ) : (
        <>
          <path d="M2 4.5l5-2.5 5 2.5v5.5l-5 2.5-5-2.5z" {...stroke} />
          <path d="M2 4.5l5 2.5 5-2.5M7 7v5.5" {...stroke} />
        </>
      )}
    </svg>
  );
}

/**
 * The Verschneidungsgruppe of `layer`: Enter or leaving the field sends what was typed if it
 * is a whole number of at least 0 and another than the value; anything else marks the
 * field. Escape gives the field its value back. Until the project has the new value, the
 * field keeps what was typed.
 */
function GroupField({
  layer,
  send,
}: {
  layer: PanelLayer;
  send: (edits: CadAttributeEdit[]) => Promise<ChangeStatus | null>;
}) {
  // What was typed, `null` while the field shows the value of the project.
  const [typed, setTyped] = useState<string | null>(null);
  const [invalid, setInvalid] = useState(false);
  // The group sent and accepted, until the project has it: leaving the field after Enter
  // sends it no second time.
  const sent = useRef<number | null>(null);
  useEffect(() => {
    setTyped(null);
    setInvalid(false);
    sent.current = null;
  }, [layer.intersectionGroup]);

  async function commit(): Promise<void> {
    if (typed === null) {
      return;
    }
    const text = typed.trim();
    if (!/^\d+$/.test(text)) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    const group = Number(text);
    if (group === layer.intersectionGroup) {
      setTyped(null);
      return;
    }
    if (group === sent.current) {
      return;
    }
    const status = await send([
      { action: "change", id: layer.id, settings: [{ key: "intersectionGroup", value: group }] },
    ]);
    if (status === "accepted") {
      sent.current = group;
    } else {
      setTyped(null);
    }
  }

  return (
    <input
      className="field-input layer-group"
      type="text"
      inputMode="numeric"
      aria-label={`Verschneidungsgruppe: ${layer.name}`}
      title="Verschneidungsgruppe"
      aria-invalid={invalid}
      value={typed ?? String(layer.intersectionGroup)}
      onChange={(event) => setTyped(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          void commit();
        } else if (event.key === "Escape") {
          setTyped(null);
          setInvalid(false);
        }
      }}
      onBlur={() => void commit()}
    />
  );
}

/** The indent of a row `depth` folders below the top. */
function depthStyle(depth: number): CSSProperties {
  return { "--layer-depth": depth } as CSSProperties;
}
