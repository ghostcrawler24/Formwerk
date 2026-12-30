import { useMemo, useState } from "react";

import { useProjectEffect } from "../project/ProjectContext";
import type { PreviewShape, ViewportDrag } from "../viewport";
import { sessionSetting } from "./SessionSettings";

/** A component of a {@link SelectableScene}: its ID and whether its Layer is locked. */
interface SelectablePart {
  readonly entityId: string;
  readonly locked?: boolean;
}

/**
 * What the selection needs of a scene: the IDs of the components it shows, and whether each
 * is on a locked Layer (#171), which no selection takes. A window or door (#332) shows in
 * `openings`, also without a mesh of its own.
 */
export interface SelectableScene {
  readonly meshes: readonly (SelectablePart & {
    /** The promoted details in the mesh (#646), on the Layer of its component. */
    readonly parts?: readonly { readonly entityId: string }[] | null;
  })[];
  readonly openings?: readonly SelectablePart[] | null;
}

/**
 * How a rectangle of „Auswahl“ selects (Auswahlmethode, like the selection method of
 * ArchiCAD): the components it touches, also only in part (`"touched"`, „berührt“), or only
 * those it contains completely (`"contained"`, „vollständig enthalten“).
 */
export type SelectionMethod = "touched" | "contained";

/**
 * The Auswahlmethode for every floor plan and the session; not in the project. „berührt“ at
 * the start.
 */
export const SELECTION_METHOD = sessionSetting<SelectionMethod>("touched");

/** The selection methods in the order the button in the topbar switches through them, with their names. */
export const SELECTION_METHODS: readonly {
  readonly value: SelectionMethod;
  readonly label: string;
}[] = [
  { value: "touched", label: "berührt" },
  { value: "contained", label: "vollständig enthalten" },
];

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
   * rectangle is the preview, dashed with the method „berührt“ and solid with „vollständig
   * enthalten“; released, it selects the components the rectangle touches, or with
   * „vollständig enthalten“ those it contains, instead of the selection, with Shift in
   * addition to it.
   */
  readonly drag: (drag: ViewportDrag) => void;
  /** The preview: the rectangle being dragged, drawn as the method says. */
  readonly preview: readonly PreviewShape[];
  /** Selects nothing and drops a rectangle being dragged. Whether something was selected. */
  readonly clear: () => boolean;
  /**
   * Those of `entityIds` a selection may take: all but the components on a locked Layer
   * (#171), e.g. of those under the pointer that Tab steps through.
   */
  readonly selectable: (entityIds: readonly string[]) => string[];
  /**
   * Selects those of `entityIds` the scene shows or no view draws, e.g. the hits of „nach Kriterien
   * auswählen“: instead of the selection (`"replace"`, the default), in addition to it
   * (`"add"`) or takes them out of it (`"remove"`).
   */
  readonly select: (entityIds: readonly string[], how?: SelectionUpdate) => void;
  /**
   * Selects the components `entityIds` a change has just created instead of the selection,
   * e.g. the copies of „Kopie mit Strg“ (#147): the scene does not show them yet, so they
   * stay selected as far as the next scene shows them. With `notice`, the hint text says it
   * instead of the usual text until the selection changes (#426), e.g. that the pasted
   * components lie exactly on their originals.
   */
  readonly selectNew: (entityIds: readonly string[], notice?: string) => void;
}

/**
 * How {@link Selection.select} changes the selection: replaces it, adds to it or takes out
 * of it („Auswählen“, „Hinzufügen“, „Abziehen“ of *Suchen & Auswählen*).
 */
export type SelectionUpdate = "replace" | "add" | "remove";

const NOTHING: ReadonlySet<string> = new Set();

/** No component without a drawing, the same list on every render. */
const NO_UNDRAWN: readonly string[] = [];

/**
 * The selection of a view that shows `scene`, outside the viewport: which components the
 * next action applies to. It is no part of the project; selecting calls no backend and is
 * no Undo Step. It lives as long as the calling component; when `scene` changes, only the
 * IDs it still shows stay selected. A rectangle selects by `method`, by default „berührt“.
 * A component on a locked Layer (#171) is never selected: a click on it is a click beside
 * every component, a rectangle, {@link Selection.select} and the next scene leave it out.
 *
 * `undrawn` are the IDs of the components the project has there and no view draws, e.g. a Freiform
 * (#554, see `useUndrawnComponents`), without those on a locked or hidden Layer: no click and no
 * rectangle hits them, but {@link Selection.select} takes them like those of the scene, and they
 * stay selected as long as they are among them, whatever the next scene shows.
 */
export function useSelection(
  scene: SelectableScene,
  method: SelectionMethod = "touched",
  undrawn: readonly string[] = NO_UNDRAWN,
): Selection {
  const [ids, setIds] = useState(NOTHING);
  // What the hint text says about the selection `ids` instead of the usual text (#426); any
  // other selection is another set, so the notice ends with the next action.
  const [notice, setNotice] = useState<{
    readonly ids: ReadonlySet<string>;
    readonly text: string;
  } | null>(null);
  // The corners of the rectangle being dragged.
  const [rectangle, setRectangle] = useState<ViewportDrag["corners"] | null>(null);
  const preview = useMemo(
    (): readonly PreviewShape[] =>
      rectangle === null
        ? []
        : [{ kind: "rectangle", corners: rectangle, dashed: method === "touched" }],
    [rectangle, method],
  );
  // The scene and the undrawn components `ids` belongs to. New ones drop the IDs they lack before
  // anything shows them.
  const [idsScene, setIdsScene] = useState(scene);
  const [idsUndrawn, setIdsUndrawn] = useState(undrawn);
  if (idsScene !== scene || idsUndrawn !== undrawn) {
    setIdsScene(scene);
    setIdsUndrawn(undrawn);
    setIds(selectableIn(ids, scene, undrawn));
  }
  // The new components of a change ({@link Selection.selectNew}) may lie elsewhere or be hidden:
  // then its state leaves this scene the same object, and they go here.
  useProjectEffect(
    () => setIds((current) => selectableIn(current, scene, undrawn)),
    [scene, undrawn],
  );

  return {
    ids,
    hint:
      notice !== null && notice.ids === ids
        ? notice.text
        : ids.size === 0
          ? null
          : ids.size === 1
            ? [...ids][0]
            : `${ids.size} Bauteile ausgewählt`,
    click: (clicked, shift) => {
      const entityId = clicked !== null && lockedIn(scene).has(clicked) ? null : clicked;
      if (!shift) {
        setIds(entityId === null ? NOTHING : new Set([entityId]));
      } else if (entityId !== null) {
        setIds((current) => toggled(current, entityId));
      }
    },
    drag: (drag) => {
      setRectangle(drag.kind === "move" ? drag.corners : null);
      if (drag.kind === "end") {
        const hit = unlocked(
          method === "contained" ? drag.containedEntityIds : drag.entityIds,
          scene,
        );
        setIds((current) => (drag.shift ? added(current, hit) : added(NOTHING, hit)));
      }
    },
    preview,
    clear: () => {
      setIds(NOTHING);
      setRectangle(null);
      return ids.size > 0;
    },
    select: (entityIds, how = "replace") => {
      const hit = [...selectableIn(new Set(entityIds), scene, undrawn)];
      setIds((current) =>
        how === "remove" ? taken(current, hit) : added(how === "add" ? current : NOTHING, hit),
      );
    },
    selectNew: (entityIds, text) => {
      const next = new Set(entityIds);
      setIds(next);
      setNotice(text === undefined ? null : { ids: next, text });
    },
    selectable: (entityIds) => unlocked(entityIds, scene),
  };
}

/** `ids` with `more` added; `ids` itself if it has all of them. */
function added(ids: ReadonlySet<string>, more: readonly string[]): ReadonlySet<string> {
  return more.every((id) => ids.has(id)) ? ids : new Set([...ids, ...more]);
}

/** `ids` without `less`; `ids` itself if it has none of them. */
function taken(ids: ReadonlySet<string>, less: readonly string[]): ReadonlySet<string> {
  if (!less.some((id) => ids.has(id))) {
    return ids;
  }
  const next = new Set(ids);
  for (const id of less) {
    next.delete(id);
  }
  return next;
}

/** `ids` with `id` added, or taken out if it is in. */
function toggled(ids: ReadonlySet<string>, id: string): ReadonlySet<string> {
  const next = new Set(ids);
  if (!next.delete(id)) {
    next.add(id);
  }
  return next;
}

/**
 * Those of `ids` that `scene` shows or that are among `undrawn`, and that are not on a locked
 * Layer; `ids` itself if that is all of them.
 */
function selectableIn(
  ids: ReadonlySet<string>,
  scene: SelectableScene,
  undrawn: readonly string[],
): ReadonlySet<string> {
  if (ids.size === 0) {
    return ids;
  }
  const known = new Set([...partsOf(scene).map((part) => part.entityId), ...undrawn]);
  const kept = unlocked([...ids], scene).filter((id) => known.has(id));
  return kept.length === ids.size ? ids : new Set(kept);
}

/** The IDs of the components of `scene` on a locked Layer (#171). */
function lockedIn(scene: SelectableScene): ReadonlySet<string> {
  return new Set(
    partsOf(scene)
      .filter((part) => part.locked === true)
      .map((part) => part.entityId),
  );
}

/**
 * The IDs of the components `scene` shows, each once, e.g. for Strg+A; an opening stands for its
 * promoted details, which are selected with it.
 */
export function componentIds(scene: SelectableScene): string[] {
  return [
    ...new Set([...scene.meshes, ...(scene.openings ?? [])].map((part) => part.entityId)),
  ];
}

/** The meshes of `scene`, the promoted details in them (#646) and its openings. */
function partsOf(scene: SelectableScene): readonly SelectablePart[] {
  return [
    ...scene.meshes.flatMap((mesh) => [
      mesh,
      ...(mesh.parts ?? []).map(({ entityId }) => ({ entityId, locked: mesh.locked })),
    ]),
    ...(scene.openings ?? []),
  ];
}

/** Those of `ids` that are not on a locked Layer of `scene`. */
function unlocked(ids: readonly string[], scene: SelectableScene): string[] {
  const locked = lockedIn(scene);
  return ids.filter((id) => !locked.has(id));
}
