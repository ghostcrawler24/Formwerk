import { useRef } from "react";

import type { BackendClient, CadAttributeEdit, SceneWall } from "../backend/BackendClient";
import { useBackendActivity } from "../backend/BackendContext";
import type { ChangeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { panelLayers, switchEdits, type PanelLayer } from "./LayerTree";

/**
 * A Layer entry of the context menu: its label, which is also the name of its Undo Step,
 * and its edits of „Attribute ändern“ for the Layer `own` of the component among all
 * `layers` of the project.
 */
interface LayerEntry {
  readonly id: string;
  readonly label: string;
  readonly edits: (own: PanelLayer, layers: readonly PanelLayer[]) => CadAttributeEdit[];
}

const HIDE_LAYER: LayerEntry = {
  id: "hide-layer",
  label: "Layer ausblenden",
  edits: (own) => switchEdits([own], "visible", false),
};

const LOCK_LAYER: LayerEntry = {
  id: "lock-layer",
  label: "Layer sperren",
  edits: (own) => switchEdits([own], "locked", true),
};

const UNLOCK_LAYER: LayerEntry = {
  id: "unlock-layer",
  label: "Layer entsperren",
  edits: (own) => switchEdits([own], "locked", false),
};

const HIDE_OTHER_LAYERS: LayerEntry = {
  id: "hide-other-layers",
  label: "Alle anderen Layer ausblenden",
  edits: (own, layers) =>
    switchEdits(layers.filter((layer) => layer.id !== own.id), "visible", false),
};

/** The Layer entries of the context menu (see {@link useLayerEntries}). */
export interface LayerEntries {
  /** Whether the component `entityId` lies on a locked Layer (#171). */
  readonly locked: (entityId: string) => boolean;
  /**
   * The Layer entries for the component `entityId` right-clicked: „Layer ausblenden“,
   * „Layer sperren“ (on a locked Layer „Layer entsperren“) and „Alle anderen Layer
   * ausblenden“; greyed out without a wall.
   */
  readonly entries: (entityId: string | null) => ContextMenuItem[];
}

/**
 * The Layer entries of the context menu of the floor plan (#175), for the walls `walls`:
 * each changes the Layer of the component right-clicked (its `layerRef` from
 * `objectParameters`) among the Layers of the project (from `cadAttributes`) as one change
 * „Attribute ändern“, under the Undo Step of its label. „Layer ausblenden“ hides that Layer,
 * „Layer sperren“ locks it, „Layer entsperren“ unlocks it, „Alle anderen Layer ausblenden“
 * hides every other Layer shown, with an edit per Layer. Whether a wall is on a locked
 * Layer comes from the scene (`SceneWall.locked`). An entry that changes nothing sends
 * nothing; an error of the backend and the answer of the change go to `handleChange`. While
 * the backend works on one entry, another sends nothing.
 */
export function useLayerEntries({
  walls,
  handleChange,
}: {
  walls: readonly SceneWall[];
  handleChange: ChangeHandler;
}): LayerEntries {
  const activity = useBackendActivity();
  // While the backend works on an entry.
  const changing = useRef(false);
  const wallOf = (entityId: string | null) =>
    walls.find((wall) => wall.entityId === entityId) ?? null;

  async function change(
    backend: BackendClient,
    entityId: string,
    entry: LayerEntry,
  ): Promise<void> {
    changing.current = true;
    try {
      const parameters = await backend.objectParameters([entityId]);
      if (parameters.status === "error") {
        handleChange(parameters);
        return;
      }
      const layerRef = parameters.data.find((parameter) => parameter.key === "layerRef")?.value;
      const attributes = await backend.cadAttributes();
      if (attributes.status === "error") {
        handleChange(attributes);
        return;
      }
      const layers = panelLayers(attributes.data.find((list) => list.kind === "layer"));
      const own = layers.find((layer) => layer.id === layerRef);
      const edits = own === undefined ? [] : entry.edits(own, layers);
      if (edits.length > 0) {
        handleChange(await backend.changeCadAttributes(edits, entry.label));
      }
    } finally {
      changing.current = false;
    }
  }

  return {
    locked: (entityId) => wallOf(entityId)?.locked === true,
    entries: (entityId) => {
      const wall = wallOf(entityId);
      const lock = wall?.locked === true ? UNLOCK_LAYER : LOCK_LAYER;
      return [HIDE_LAYER, lock, HIDE_OTHER_LAYERS].map((entry) => ({
        id: entry.id,
        label: entry.label,
        disabled: wall === null,
        run: () => {
          if (wall !== null && !changing.current) {
            // It reads the Layers first: what is sent meanwhile comes after its change.
            void activity.inOrder((inTurn) => change(inTurn, wall.entityId, entry));
          }
        },
      }));
    },
  };
}
