import { useState } from "react";

/** What the selection needs of a scene: the IDs of the components it shows. */
export interface SelectableScene {
  readonly meshes: readonly { readonly entityId: string }[];
}

/** The selection of one view, as {@link useSelection} keeps it. */
export interface Selection {
  /** The selected IDs; the same set as long as the selection does not change. */
  readonly ids: ReadonlySet<string>;
  /**
   * What the hint text says about the selection: the ID of the one selected component;
   * `null` without a selection.
   */
  readonly hint: string | null;
  /**
   * A click with the tool „Auswahl“: selects exactly the component `entityId`, or with
   * `null`, a click beside every component, nothing.
   */
  readonly click: (entityId: string | null) => void;
  /** Selects nothing. Whether something was selected before. */
  readonly clear: () => boolean;
}

const NOTHING: ReadonlySet<string> = new Set();

/**
 * The selection of a view that shows `scene`, outside the viewport: which components the
 * next action applies to. It is no part of the project; selecting calls no backend and is
 * no Undo Step. It lives as long as the calling component; when `scene` changes, only the
 * IDs it still shows stay selected.
 */
export function useSelection(scene: SelectableScene): Selection {
  const [ids, setIds] = useState(NOTHING);
  // The scene `ids` belongs to. A new one drops the IDs it lacks before anything shows them.
  const [idsScene, setIdsScene] = useState(scene);
  if (idsScene !== scene) {
    setIdsScene(scene);
    setIds(shownIn(ids, scene));
  }

  return {
    ids,
    hint: ids.size === 1 ? [...ids][0] : null,
    click: (entityId) => setIds(entityId === null ? NOTHING : new Set([entityId])),
    clear: () => {
      setIds(NOTHING);
      return ids.size > 0;
    },
  };
}

/** Those of `ids` that `scene` shows; `ids` itself if it shows all of them. */
function shownIn(ids: ReadonlySet<string>, scene: SelectableScene): ReadonlySet<string> {
  const shown = new Set(scene.meshes.map((mesh) => mesh.entityId));
  const kept = [...ids].filter((id) => shown.has(id));
  return kept.length === ids.size ? ids : new Set(kept);
}
