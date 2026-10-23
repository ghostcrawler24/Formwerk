import type {
  CadAttributeEdit,
  CadAttributeList,
  ObjectParameter,
  ParameterValue,
} from "../backend/BackendClient";

/**
 * A Layer as the panel „Ebenen“ shows it (#174), read from its entry of `cadAttributes`,
 * with the standard values of the core where the entry has none.
 */
export interface PanelLayer {
  readonly id: string;
  readonly name: string;
  /** The path of its folder, e.g. „Tragwerk/Wände“; `""` at the top. */
  readonly folder: string;
  readonly visible: boolean;
  readonly locked: boolean;
  readonly wireframe: boolean;
  readonly intersectionGroup: number;
}

/** The switches of a Layer, by the key of its field. */
export type LayerSwitch = "visible" | "locked" | "wireframe";

/**
 * A folder of the tree: its name, its path from the top (e.g. „Tragwerk/Wände“, `""` for
 * the top itself), then its subfolders and its Layers, each by name.
 */
export interface LayerFolder {
  readonly name: string;
  readonly path: string;
  readonly folders: readonly LayerFolder[];
  readonly layers: readonly PanelLayer[];
}

/** On, off, or for a folder whose Layers differ, `mixed`. */
export type SwitchState = boolean | "mixed";

/** The Layers of `list` (the Layers of `cadAttributes`), in the order of their file. */
export function panelLayers(list: CadAttributeList | undefined): PanelLayer[] {
  return (list?.entries ?? []).map((entry) => {
    const value = (key: string): ParameterValue | null =>
      entry.values.find((parameter: ObjectParameter) => parameter.key === key)?.value ?? null;
    const switched = (key: string, standard: boolean) => {
      const switch_ = value(key);
      return typeof switch_ === "boolean" ? switch_ : standard;
    };
    const folder = value("folder");
    const group = value("intersectionGroup");
    return {
      id: entry.id,
      name: entry.name,
      folder: typeof folder === "string" ? folder : "",
      visible: switched("visible", true),
      locked: switched("locked", false),
      wireframe: switched("wireframe", false),
      intersectionGroup: typeof group === "number" ? group : 1,
    };
  });
}

/**
 * The tree of `layers` by their folders: the top with its folders and Layers. A folder
 * exists while a Layer is in it or below it; the parts of a path are taken without the
 * spaces around them, and empty parts do not count.
 */
export function layerTree(layers: readonly PanelLayer[]): LayerFolder {
  const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name, "de");
  const build = (name: string, path: string, depth: number, members: readonly PanelLayer[]) => {
    const below = new Map<string, PanelLayer[]>();
    const here: PanelLayer[] = [];
    for (const layer of members) {
      const part = partsOf(layer.folder)[depth];
      if (part === undefined) {
        here.push(layer);
      } else {
        below.set(part, [...(below.get(part) ?? []), layer]);
      }
    }
    const folders: LayerFolder[] = [...below].map(([child, inside]) =>
      build(child, path === "" ? child : `${path}/${child}`, depth + 1, inside),
    );
    return { name, path, folders: folders.sort(byName), layers: here.sort(byName) };
  };
  return build("", "", 0, layers);
}

/**
 * The Layers of `layers` in the folder `path` of {@link layerTree} or below it, in their
 * order.
 */
export function layersIn(layers: readonly PanelLayer[], path: string): PanelLayer[] {
  const folder = partsOf(path);
  return layers.filter((layer) => {
    const parts = partsOf(layer.folder);
    return folder.every((part, index) => parts[index] === part);
  });
}

/** Whether `switch_` is on for all of `layers`, for none of them, or `mixed`. */
export function switchState(layers: readonly PanelLayer[], switch_: LayerSwitch): SwitchState {
  const on = layers.filter((layer) => layer[switch_]).length;
  return on === layers.length ? true : on === 0 ? false : "mixed";
}

/**
 * What a click on the switch of a folder does: if it is on for all of `layers`, switches
 * it off for all, otherwise on; as the edits of „Attribute ändern“ (see {@link switchEdits}).
 */
export function folderSwitchEdits(
  layers: readonly PanelLayer[],
  switch_: LayerSwitch,
): CadAttributeEdit[] {
  return switchEdits(layers, switch_, switchState(layers, switch_) !== true);
}

/**
 * The edits that give `switch_` the value `on` for each of `layers` that has another, one
 * per Layer: the core gives a Change Entry for each.
 */
export function switchEdits(
  layers: readonly PanelLayer[],
  switch_: LayerSwitch,
  on: boolean,
): CadAttributeEdit[] {
  return layers
    .filter((layer) => layer[switch_] !== on)
    .map((layer) => ({ action: "change", id: layer.id, settings: [{ key: switch_, value: on }] }));
}

/** The folders of `path` from the top, e.g. „Tragwerk“, „Wände“. */
function partsOf(path: string): string[] {
  return path
    .split("/")
    .map((part) => part.trim())
    .filter((part) => part !== "");
}
