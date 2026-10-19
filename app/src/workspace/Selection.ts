import { useMemo, useState } from "react";

import type { PreviewShape, ViewportDrag } from "../viewport";

/** What the selection needs of a scene: the IDs of the components it shows. */
export interface SelectableScene {
  readonly meshes: readonly { readonly entityId: string }[];
}

/** The selection of one view, as {@link useSelection} keeps it. */
export interface Selection {
  /** The selected IDs; the same set as long as the selection does not change. */
  readonly ids: ReadonlySet<string>;
  /**
   * What the hint text says about the selection: the ID of the one selected component,
   * with several „n Bauteile ausgewählt“; `null` without a selection.
   */
  readonly hint: string | null;
  /**
   * A click with the tool „Auswahl“ on the component `entityId`, or with `null` beside
   * every component. Without `shift` it selects exactly this component, or beside every
   * one nothing; with `shift` it adds the component or takes it out again, and beside
   * every one it changes nothing.
   */
  readonly click: (entityId: string | null, shift: boolean) => void;
  /**
   * A drag with the tool „Auswahl“, as the viewport reports it. While it lasts, its
   * rectangle is the preview; released, it selects the components the rectangle touches
   * instead of the selection, with Shift in addition to it.
   */
  readonly drag: (drag: ViewportDrag) => void;
  /** The preview: the rectangle being dragged. */
  readonly preview: readonly PreviewShape[];
  /** Selects nothing and drops a rectangle being dragged. Whether something was selected. */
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
  // The corners of the rectangle being dragged.
  const [rectangle, setRectangle] = useState<ViewportDrag["corners"] | null>(null);
  const preview = useMemo(
    (): readonly PreviewShape[] =>
      rectangle === null ? [] : [{ kind: "rectangle", corners: rectangle }],
    [rectangle],
  );
  // The scene `ids` belongs to. A new one drops the IDs it lacks before anything shows them.
  const [idsScene, setIdsScene] = useState(scene);
  if (idsScene !== scene) {
    setIdsScene(scene);
    setIds(shownIn(ids, scene));
  }

  return {
    ids,
    hint:
      ids.size === 0 ? null : ids.size === 1 ? [...ids][0] : `${ids.size} Bauteile ausgewählt`,
    click: (entityId, shift) => {
      if (!shift) {
        setIds(entityId === null ? NOTHING : new Set([entityId]));
      } else if (entityId !== null) {
        setIds((current) => toggled(current, entityId));
      }
    },
    drag: (drag) => {
      setRectangle(drag.kind === "move" ? drag.corners : null);
      if (drag.kind === "end") {
        setIds((current) =>
          drag.shift ? added(current, drag.entityIds) : added(NOTHING, drag.entityIds),
        );
      }
    },
    preview,
    clear: () => {
      setIds(NOTHING);
      setRectangle(null);
      return ids.size > 0;
    },
  };
}

/** `ids` with `more` added; `ids` itself if it has all of them. */
function added(ids: ReadonlySet<string>, more: readonly string[]): ReadonlySet<string> {
  return more.every((id) => ids.has(id)) ? ids : new Set([...ids, ...more]);
}

/** `ids` with `id` added, or taken out if it is in. */
function toggled(ids: ReadonlySet<string>, id: string): ReadonlySet<string> {
  const next = new Set(ids);
  if (!next.delete(id)) {
    next.add(id);
  }
  return next;
}

/** Those of `ids` that `scene` shows; `ids` itself if it shows all of them. */
function shownIn(ids: ReadonlySet<string>, scene: SelectableScene): ReadonlySet<string> {
  const shown = new Set(scene.meshes.map((mesh) => mesh.entityId));
  const kept = [...ids].filter((id) => shown.has(id));
  return kept.length === ids.size ? ids : new Set(kept);
}
